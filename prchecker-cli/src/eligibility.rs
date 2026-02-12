use chrono::{Duration, NaiveDate};
use serde::Serialize;

use crate::errors::{PrCheckerError, Result};
use crate::events::{find_current_or_most_recent_end_date, validate_absence_presence_alignment};
use crate::forecast::{forecast_eligible_date, ForecastResult};
use crate::intervals::{
    absence_full_day_intervals, clip_interval, merge_intervals, subtract_intervals, DateInterval,
};
use crate::models::{AbsenceEvent, DailyPresence, Event, PRStatus};
use crate::presence::{
    calculate_start_date, create_presence_list_with_absences, filter_presence_list_by_range,
};

/// Computed PR eligibility stats for a specific date.
#[derive(Clone, Debug, Serialize)]
pub struct PrCheckStats {
    /// Days in Canada during the window.
    pub days: i64,
    /// Total days in the window.
    pub total_days: i64,
    /// Percent of days present as a string.
    pub pct: String,
    /// Whether the requirement is met.
    pub meets: bool,
    /// Display icon for the status.
    pub icon: String,
    /// Window start date used for calculation.
    pub start_date: NaiveDate,
    /// Label describing the start date.
    pub start_label: String,
}

/// Output payload for the PR eligibility check.
#[derive(Clone, Debug, Serialize)]
pub struct PrCheckOutput {
    /// Minimum required PR days.
    pub min_required_days: i64,
    /// Rolling window length in days.
    pub requirement_period_days: i64,
    /// Minimum required percentage as a string.
    pub min_required_time_pct: String,
    /// Calculated start date for the window.
    pub window_start_date: NaiveDate,
    /// Stats for the current day.
    pub today_stats: PrCheckStats,
    /// Stats at the last event end date when planning.
    pub last_event_stats: Option<PrCheckStats>,
    /// Stats at the 5-year mark from PR entry when planning.
    pub requirement_period_stats: Option<PrCheckStats>,
    /// 5-year mark date from PR entry when planning.
    pub requirement_period_date: Option<NaiveDate>,
    /// End date of the last event.
    pub last_event_end_date: NaiveDate,
    /// Whether the last end date is estimated.
    pub last_event_end_estimated: bool,
    /// Whether planning mode was enabled.
    pub planning_mode: bool,
}

/// Detailed day counts for a specific date.
#[derive(Clone, Debug, Serialize)]
pub struct DaysAtDateDetails {
    /// Total counted days including temp weighting.
    pub total_days: f64,
    /// PR days present.
    pub pr_days: i64,
    /// Temporary resident days present.
    pub temp_days: i64,
    /// Temporary days counted after weighting.
    pub temp_days_counted: f64,
    /// Filtered PR presence list.
    pub filtered_pr_list: Vec<DailyPresence>,
    /// Filtered temporary presence list.
    pub filtered_temp_list: Vec<DailyPresence>,
}

/// Canonical counted citizenship intervals for a check date.
#[derive(Clone, Debug)]
pub struct CitizenshipCountedIntervals {
    /// PR window start date.
    pub pr_window_start: NaiveDate,
    /// PR window end date.
    pub pr_window_end: NaiveDate,
    /// Temporary window start date.
    pub temp_window_start: NaiveDate,
    /// Temporary window end date.
    pub temp_window_end: NaiveDate,
    /// PR counted intervals after absences.
    pub pr_present_intervals: Vec<DateInterval>,
    /// Temporary counted intervals after absences.
    pub temp_present_intervals: Vec<DateInterval>,
}

/// Computed citizenship eligibility statistics.
#[derive(Clone, Debug, Serialize)]
pub struct CitizenshipStats {
    /// Whether the requirements are met.
    pub meets: bool,
    /// Total counted days in Canada.
    pub total_days: f64,
    /// PR days present.
    pub pr_days: i64,
    /// PR days absent within the window.
    pub pr_absence_days: i64,
    /// Temporary resident days present.
    pub temp_days: i64,
    /// Temporary days counted after weighting.
    pub temp_days_counted: f64,
    /// Total PR days in the window.
    pub pr_total_days: i64,
    /// PR days percentage as a string.
    pub pr_days_pct: String,
    /// Earliest eligible application date.
    pub earliest_application_date: NaiveDate,
    /// Minimum required percentage as a string.
    pub min_required_time_pct: String,
    /// Window start date for PR calculation.
    pub window_start_date: NaiveDate,
    /// Label describing the window start.
    pub window_start_label: String,
    /// Window start for temporary residency.
    pub temp_window_start_date: NaiveDate,
    /// Window end for temporary residency.
    pub temp_window_end_date: NaiveDate,
    /// Last day counted toward the application.
    pub effective_end_date: NaiveDate,
}

/// Output payload for the citizenship check.
#[derive(Clone, Debug, Serialize)]
pub struct CitizenshipOutput {
    /// Application date used for the check.
    pub application_date: NaiveDate,
    /// Computed eligibility stats.
    pub stats: CitizenshipStats,
    /// Optional forecast when requirements are unmet.
    pub forecast: Option<ForecastResult>,
}

/// Check PR time requirements and return structured output.
///
/// This expands events into daily presence records, constrains the rolling
/// window to the PR entry date, then counts days present. Pre-PR events are
/// excluded entirely from this check; only PostPR events contribute.
pub fn check_pr_time_requirement(
    events: &[Event],
    absences: &[AbsenceEvent],
    alignment_events: &[Event],
    min_required_time: i64,
    requirement_time_period: i64,
    planning_mode: bool,
    print_results: bool,
) -> Result<PrCheckOutput> {
    let min_required_time_pct = format!(
        "{:.1}",
        100.0 * min_required_time as f64 / requirement_time_period as f64
    );

    validate_absence_presence_alignment(absences, alignment_events)?;

    let presence_list = create_presence_list_with_absences(events, absences);
    let post_pr_events: Vec<&Event> = events
        .iter()
        .filter(|event| event.pr_status == PRStatus::PostPR)
        .collect();
    let pr_start_date = post_pr_events
        .iter()
        .map(|event| event.start_datetime.date_naive())
        .min()
        .ok_or_else(|| PrCheckerError::Date("No PostPR events found".to_string()))?;

    let end_date_for_mode = if planning_mode {
        presence_list
            .last()
            .map(|presence| presence.date)
            .unwrap_or_else(|| chrono::Local::now().date_naive())
    } else {
        let last_end = find_current_or_most_recent_end_date(events);
        std::cmp::min(chrono::Local::now().date_naive(), last_end)
    };

    let filtered_list_for_end_date = |end_date: NaiveDate| -> (Vec<DailyPresence>, NaiveDate) {
        let period_start = end_date - Duration::days(requirement_time_period - 1);
        let start_date = std::cmp::max(pr_start_date, period_start);
        if start_date > end_date {
            return (Vec::new(), start_date);
        }
        let filtered = filter_presence_list_by_range(&presence_list, start_date, end_date);
        (filtered, start_date)
    };

    let (_, window_start_date) = filtered_list_for_end_date(end_date_for_mode);
    let today = chrono::Local::now().date_naive();
    let last_event_end_date = events
        .iter()
        .map(|event| event.end_datetime.date_naive())
        .max()
        .unwrap_or(today);
    let last_event_end_estimated = events.iter().any(|event| {
        event.end_datetime.date_naive() == last_event_end_date && event.end_date_estimated
    });

    let stats_on_date = |check_date: NaiveDate| -> PrCheckStats {
        let (date_filtered_list, start_date) = filtered_list_for_end_date(check_date);
        let days_at_date = date_filtered_list
            .iter()
            .filter(|presence| presence.presence)
            .count() as i64;
        let total_days_at_date = date_filtered_list.len() as i64;
        let pct_at_date = if total_days_at_date > 0 {
            format!(
                "{:.1}",
                100.0 * days_at_date as f64 / total_days_at_date as f64
            )
        } else {
            "0.0".to_string()
        };
        let meets_criteria = days_at_date >= min_required_time;
        let icon = if meets_criteria { "✅" } else { "❌" }.to_string();
        let start_label = if start_date == pr_start_date {
            "PR entry date".to_string()
        } else {
            "rolling window start".to_string()
        };

        PrCheckStats {
            days: days_at_date,
            total_days: total_days_at_date,
            pct: pct_at_date,
            meets: meets_criteria,
            icon,
            start_date,
            start_label,
        }
    };

    let today_stats = stats_on_date(today);
    let last_event_stats = if planning_mode {
        Some(stats_on_date(last_event_end_date))
    } else {
        None
    };
    let requirement_period_date = pr_start_date + Duration::days(requirement_time_period - 1);
    let requirement_period_stats = if planning_mode && today < requirement_period_date {
        Some(stats_on_date(requirement_period_date))
    } else {
        None
    };
    let requirement_period_date = if requirement_period_stats.is_some() {
        Some(requirement_period_date)
    } else {
        None
    };

    let output = PrCheckOutput {
        min_required_days: min_required_time,
        requirement_period_days: requirement_time_period,
        min_required_time_pct,
        window_start_date,
        today_stats,
        last_event_stats,
        requirement_period_stats,
        requirement_period_date,
        last_event_end_date,
        last_event_end_estimated,
        planning_mode,
    };

    if print_results {
        print_pr_output(&output);
    }
    Ok(output)
}

/// Print human-friendly PR eligibility output.
///
/// The output includes the current-day stats and, when in planning mode, a
/// second check at the last event end date to show the maximum attainable
/// within the calendar entries.
fn print_pr_output(output: &PrCheckOutput) {
    println!("{}", "=".repeat(60));
    println!(
        "PR Requirements: Need at least {} days out of {} days ({}%)",
        output.min_required_days, output.requirement_period_days, output.min_required_time_pct
    );
    println!("Window start: {}", output.window_start_date);
    println!("\nEligibility checks:");
    println!(
        "\t- on {} (today): {} {} {}",
        chrono::Local::now().date_naive(),
        output.today_stats.icon,
        output.today_stats.meets,
        output.today_stats.icon
    );
    println!(
        "\t\t- {} of {} days ({}%)",
        output.today_stats.days, output.today_stats.total_days, output.today_stats.pct
    );
    println!(
        "\t\t- required {} days ({}%)",
        output.min_required_days, output.min_required_time_pct
    );
    println!(
        "\t\t- window start {} ({})",
        output.today_stats.start_date, output.today_stats.start_label
    );

    if let Some(stats) = &output.last_event_stats {
        let label = if output.last_event_end_estimated {
            " (estimated)"
        } else {
            ""
        };
        println!(
            "\t- on {}{}: {} {} {}",
            output.last_event_end_date, label, stats.icon, stats.meets, stats.icon
        );
        println!(
            "\t\t- {} of {} days ({}%)",
            stats.days, stats.total_days, stats.pct
        );
        println!(
            "\t\t- required {} days ({}%)",
            output.min_required_days, output.min_required_time_pct
        );
        println!(
            "\t\t- window start {} ({})",
            stats.start_date, stats.start_label
        );
    }

    if let (Some(stats), Some(check_date)) = (
        &output.requirement_period_stats,
        output.requirement_period_date,
    ) {
        println!(
            "\t- on {} ({}-day mark): {} {} {}",
            check_date, output.requirement_period_days, stats.icon, stats.meets, stats.icon
        );
        println!(
            "\t\t- {} of {} days ({}%)",
            stats.days, stats.total_days, stats.pct
        );
        println!(
            "\t\t- required {} days ({}%)",
            output.min_required_days, output.min_required_time_pct
        );
        println!(
            "\t\t- window start {} ({})",
            stats.start_date, stats.start_label
        );
    }
}

/// Check citizenship time requirements and return structured output.
///
/// This enforces the earliest possible application date based on PR entry, then
/// computes total counted days across PR and temporary residency. PR days count
/// fully, while temporary days count at 0.5 up to the configured maximum.
pub fn check_citizenship_time_requirement(
    pr_events: &[Event],
    temp_events: &[Event],
    absences: &[AbsenceEvent],
    application_date: NaiveDate,
    min_required_time: i64,
    requirement_time_period: i64,
    max_temp_contribution: i64,
    planning_mode: bool,
    print_results: bool,
) -> Result<CitizenshipOutput> {
    let pr_date = get_pr_date(pr_events)?;
    check_citizenship_application_date(
        application_date,
        pr_date,
        min_required_time,
        max_temp_contribution,
    )?;

    if !absences.is_empty() {
        let mut presence_events = Vec::new();
        presence_events.extend_from_slice(pr_events);
        presence_events.extend_from_slice(temp_events);
        validate_absence_presence_alignment(absences, &presence_events)?;
    }

    let stats = citizenship_stats_on_date(
        pr_events,
        temp_events,
        absences,
        application_date,
        min_required_time,
        requirement_time_period,
        max_temp_contribution,
        planning_mode,
    )?;

    let meets = stats.meets;
    if print_results {
        print_citizenship_output(
            &stats,
            application_date,
            min_required_time,
            requirement_time_period,
        );
    }

    let forecast = if !meets {
        Some(forecast_eligible_date(
            pr_events,
            temp_events,
            absences,
            min_required_time,
            requirement_time_period,
            max_temp_contribution,
            print_results,
            true,
            planning_mode,
        )?)
    } else {
        None
    };

    Ok(CitizenshipOutput {
        application_date,
        stats,
        forecast,
    })
}

/// Print human-friendly citizenship eligibility output.
///
/// The printed summary shows both the temporary-resident window and the PR
/// window, along with how temporary days are weighted toward the total.
fn print_citizenship_output(
    stats: &CitizenshipStats,
    _application_date: NaiveDate,
    min_required_time: i64,
    requirement_time_period: i64,
) {
    let icon = if stats.meets { "✅" } else { "❌" };
    println!("{}", "=".repeat(60));
    println!("Citizenship check");
    println!("{} Meet criteria: {} {}", icon, stats.meets, icon);
    println!("Been in Canada:");
    println!(
        "\t- as a temporary resident for {} days, which count for {} days",
        stats.temp_days, stats.temp_days_counted
    );
    println!(
        "\t  temp window: {} to {}",
        stats.temp_window_start_date, stats.temp_window_end_date
    );
    println!(
        "\t- as a PR for {} total days - {} absences = {} eligible days toward citizenship count",
        stats.pr_total_days, stats.pr_absence_days, stats.pr_days
    );
    println!(
        "\t  window: {} ({}) to {} (day before application date)",
        stats.window_start_date, stats.window_start_label, stats.effective_end_date
    );
    println!("\t  eligibility percent: {}%", stats.pr_days_pct);
    println!("\nThis totals {:.1} days in Canada", stats.total_days);
    println!(
        "Needed at least {} days out of {} days ({}%)",
        min_required_time, requirement_time_period, stats.min_required_time_pct
    );
}

/// Compute citizenship stats for a specific date.
///
/// The calculation uses a rolling window ending on the day before `check_date`
/// (or the
/// current/most-recent trip end date when not planning). PR days are counted
/// directly within that window. Temporary days are counted only before PR
/// entry and within the same rolling window, with a 0.5 multiplier capped by
/// `max_temp_contribution`. The earliest application date is derived from the
/// minimum PR-only contribution required.
pub fn citizenship_stats_on_date(
    pr_events: &[Event],
    temp_events: &[Event],
    absences: &[AbsenceEvent],
    check_date: NaiveDate,
    min_required_time: i64,
    requirement_time_period: i64,
    max_temp_contribution: i64,
    planning_mode: bool,
) -> Result<CitizenshipStats> {
    let pr_date = get_pr_date(pr_events)?;
    let min_pr_contribution = min_required_time - max_temp_contribution;
    let earliest_application_date = pr_date + Duration::days(min_pr_contribution);

    let effective_end_date =
        citizenship_effective_end_date(pr_events, temp_events, check_date, planning_mode);

    let window_start_date =
        calculate_start_date(pr_date, effective_end_date, requirement_time_period);
    let window_start_label = if window_start_date == pr_date {
        "PR entry date".to_string()
    } else {
        "rolling window start".to_string()
    };

    let temp_window_start_date = effective_end_date - Duration::days(requirement_time_period - 1);
    let temp_window_end_date = pr_date - Duration::days(1);

    let details = calculate_days_at_date(
        pr_events,
        temp_events,
        absences,
        check_date,
        requirement_time_period,
        max_temp_contribution,
        planning_mode,
    )?;

    let pr_total_days = details.filtered_pr_list.len() as i64;
    let pr_absence_days = pr_total_days - details.pr_days;
    let pr_days_pct = if pr_total_days > 0 {
        format!(
            "{:.1}",
            100.0 * details.pr_days as f64 / pr_total_days as f64
        )
    } else {
        "0.0".to_string()
    };
    let min_required_time_pct = format!(
        "{:.1}",
        100.0 * min_required_time as f64 / requirement_time_period as f64
    );

    let meets_criteria =
        check_date >= earliest_application_date && details.total_days >= min_required_time as f64;

    Ok(CitizenshipStats {
        meets: meets_criteria,
        total_days: details.total_days,
        pr_days: details.pr_days,
        pr_absence_days,
        temp_days: details.temp_days,
        temp_days_counted: details.temp_days_counted,
        pr_total_days,
        pr_days_pct,
        earliest_application_date,
        min_required_time_pct,
        window_start_date,
        window_start_label,
        temp_window_start_date,
        temp_window_end_date,
        effective_end_date,
    })
}

/// Determine if citizenship requirements are met on a date.
///
/// This is a convenience wrapper around `citizenship_stats_on_date` that
/// returns only the boolean eligibility result.
pub fn is_eligible_on_date(
    pr_events: &[Event],
    temp_events: &[Event],
    absences: &[AbsenceEvent],
    check_date: NaiveDate,
    min_required_time: i64,
    requirement_time_period: i64,
    max_temp_contribution: i64,
    planning_mode: bool,
) -> Result<bool> {
    let stats = citizenship_stats_on_date(
        pr_events,
        temp_events,
        absences,
        check_date,
        min_required_time,
        requirement_time_period,
        max_temp_contribution,
        planning_mode,
    )?;
    Ok(stats.meets)
}

/// Calculate day totals and lists for a specific date.
///
/// PR days are counted from the PR entry date forward within the rolling
/// window. Temporary days are counted only from the window start up to the day
/// before PR entry, then weighted at 0.5 and capped by
/// `max_temp_contribution`. The returned lists are the per-day presence data
/// used for totals and percentage calculations.
pub fn calculate_days_at_date(
    pr_events: &[Event],
    temp_events: &[Event],
    absences: &[AbsenceEvent],
    check_date: NaiveDate,
    requirement_time_period: i64,
    max_temp_contribution: i64,
    planning_mode: bool,
) -> Result<DaysAtDateDetails> {
    let counted = citizenship_counted_intervals(
        pr_events,
        temp_events,
        absences,
        check_date,
        requirement_time_period,
        planning_mode,
    )?;

    let pr_days_in_canada = interval_days(&counted.pr_present_intervals);
    let filtered_pr_list = dense_presence_list(
        counted.pr_window_start,
        counted.pr_window_end,
        &counted.pr_present_intervals,
        PRStatus::PostPR,
    );

    let temp_days_in_canada = interval_days(&counted.temp_present_intervals);
    let filtered_temp_list = dense_presence_list(
        counted.temp_window_start,
        counted.temp_window_end,
        &counted.temp_present_intervals,
        PRStatus::PrePR,
    );

    let temp_days_counted = if (temp_days_in_canada as f64) / 2.0 <= max_temp_contribution as f64 {
        (temp_days_in_canada as f64) / 2.0
    } else {
        max_temp_contribution as f64
    };

    let total_days = pr_days_in_canada as f64 + temp_days_counted;

    Ok(DaysAtDateDetails {
        total_days,
        pr_days: pr_days_in_canada,
        temp_days: temp_days_in_canada,
        temp_days_counted,
        filtered_pr_list,
        filtered_temp_list,
    })
}

/// Build canonical PR and temporary counted intervals for citizenship.
pub fn citizenship_counted_intervals(
    pr_events: &[Event],
    temp_events: &[Event],
    absences: &[AbsenceEvent],
    check_date: NaiveDate,
    requirement_time_period: i64,
    planning_mode: bool,
) -> Result<CitizenshipCountedIntervals> {
    let pr_date = get_pr_date(pr_events)?;
    let effective_end_date =
        citizenship_effective_end_date(pr_events, temp_events, check_date, planning_mode);
    let pr_window_start =
        calculate_start_date(pr_date, effective_end_date, requirement_time_period);
    let pr_window_end = effective_end_date;

    let absence_intervals = absence_full_day_intervals(absences);
    let pr_window_intervals = if pr_window_start <= pr_window_end {
        vec![DateInterval {
            start: pr_window_start,
            end: pr_window_end,
        }]
    } else {
        Vec::new()
    };
    let pr_present_intervals = subtract_intervals(&pr_window_intervals, &absence_intervals);

    let temp_window_start = effective_end_date - Duration::days(requirement_time_period - 1);
    let temp_window_end = pr_date - Duration::days(1);
    let temp_event_intervals =
        clipped_event_intervals(temp_events, temp_window_start, temp_window_end);
    let temp_present_intervals = subtract_intervals(&temp_event_intervals, &absence_intervals);

    Ok(CitizenshipCountedIntervals {
        pr_window_start,
        pr_window_end,
        temp_window_start,
        temp_window_end,
        pr_present_intervals,
        temp_present_intervals,
    })
}

fn clipped_event_intervals(
    events: &[Event],
    start: NaiveDate,
    end: NaiveDate,
) -> Vec<DateInterval> {
    if start > end {
        return Vec::new();
    }

    let intervals: Vec<DateInterval> = events
        .iter()
        .filter_map(|event| {
            let interval = DateInterval {
                start: event.start_datetime.date_naive(),
                end: event.end_datetime.date_naive(),
            };
            clip_interval(interval, start, end)
        })
        .collect();
    merge_intervals(&intervals)
}

fn interval_days(intervals: &[DateInterval]) -> i64 {
    intervals.iter().map(DateInterval::days_inclusive).sum()
}

fn dense_presence_list(
    start: NaiveDate,
    end: NaiveDate,
    present_intervals: &[DateInterval],
    pr_status: PRStatus,
) -> Vec<DailyPresence> {
    if start > end {
        return Vec::new();
    }

    let mut list = Vec::new();
    let mut current = start;
    while current <= end {
        let present = present_intervals
            .iter()
            .any(|interval| interval.start <= current && current <= interval.end);
        list.push(DailyPresence {
            date: current,
            presence: present,
            pr_status,
        });
        current += Duration::days(1);
    }
    list
}

fn citizenship_effective_end_date(
    pr_events: &[Event],
    temp_events: &[Event],
    check_date: NaiveDate,
    planning_mode: bool,
) -> NaiveDate {
    let application_cutoff = check_date - Duration::days(1);
    if planning_mode {
        return application_cutoff;
    }

    let mut all_events = Vec::new();
    all_events.extend_from_slice(pr_events);
    all_events.extend_from_slice(temp_events);
    let current_or_recent_end = find_current_or_most_recent_end_date(&all_events);
    std::cmp::min(application_cutoff, current_or_recent_end)
}

/// Get the earliest PR entry date from PR events.
///
/// This is used to anchor the rolling window and to prevent counting PR days
/// before the actual PR entry.
pub fn get_pr_date(pr_events: &[Event]) -> Result<NaiveDate> {
    pr_events
        .iter()
        .map(|event| event.start_datetime.date_naive())
        .min()
        .ok_or_else(|| PrCheckerError::Date("No PR events found".to_string()))
}

/// Validate the citizenship application date against PR date.
///
/// The earliest possible application date is calculated by requiring a minimum
/// PR-only contribution equal to `min_required_time - max_temp_contribution`.
pub fn check_citizenship_application_date(
    application_date: NaiveDate,
    pr_date: NaiveDate,
    min_required_time: i64,
    max_temp_contribution: i64,
) -> Result<()> {
    let min_pr_contribution = min_required_time - max_temp_contribution;
    let earliest_application_date = pr_date + Duration::days(min_pr_contribution);
    if application_date >= earliest_application_date {
        return Ok(());
    }
    eprint!(
        "Warning: Application date {} is before the earliest eligible application date of {}\n",
        application_date, earliest_application_date
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn make_event(start: NaiveDate, end: NaiveDate, status: PRStatus) -> Event {
        let offset = chrono::FixedOffset::east_opt(0).unwrap();
        let start = start.and_hms_opt(0, 0, 0).unwrap();
        let end = end.and_hms_opt(0, 0, 0).unwrap();
        Event {
            start_datetime: offset.from_local_datetime(&start).single().unwrap(),
            end_datetime: offset.from_local_datetime(&end).single().unwrap(),
            entry_port: "YYZ".to_string(),
            exit_port: "YYZ".to_string(),
            total_days: 1,
            eligible_days: 1.0,
            pr_status: status,
            notes: String::new(),
            end_date_estimated: false,
        }
    }

    fn make_absence(start: NaiveDate, end: NaiveDate) -> AbsenceEvent {
        let offset = chrono::FixedOffset::east_opt(0).unwrap();
        let start = start.and_hms_opt(0, 0, 0).unwrap();
        let end = end.and_hms_opt(0, 0, 0).unwrap();
        AbsenceEvent {
            start_datetime: offset.from_local_datetime(&start).single().unwrap(),
            end_datetime: offset.from_local_datetime(&end).single().unwrap(),
            destination: "United States".to_string(),
            reason: "work".to_string(),
        }
    }

    #[test]
    fn get_pr_date_returns_earliest_start() {
        let events = vec![
            make_event(
                NaiveDate::from_ymd_opt(2024, 2, 1).unwrap(),
                NaiveDate::from_ymd_opt(2024, 2, 2).unwrap(),
                PRStatus::PostPR,
            ),
            make_event(
                NaiveDate::from_ymd_opt(2024, 1, 5).unwrap(),
                NaiveDate::from_ymd_opt(2024, 1, 6).unwrap(),
                PRStatus::PostPR,
            ),
        ];
        let date = get_pr_date(&events).expect("pr date");
        assert_eq!(date, NaiveDate::from_ymd_opt(2024, 1, 5).unwrap());
    }

    #[test]
    fn get_pr_date_errors_on_empty() {
        let err = get_pr_date(&[]).expect_err("expected error");
        match err {
            PrCheckerError::Date(message) => assert!(message.contains("No PR events")),
            other => panic!("unexpected error: {other:?}"),
        }
    }

    #[test]
    fn check_citizenship_application_date_warns_when_too_early() {
        let pr_date = NaiveDate::from_ymd_opt(2024, 1, 1).unwrap();
        let application_date = NaiveDate::from_ymd_opt(2024, 1, 5).unwrap();
        let result = check_citizenship_application_date(application_date, pr_date, 10, 5);
        assert!(result.is_ok());
    }

    #[test]
    fn calculate_days_at_date_counts_pr_and_temp_days() {
        let pr_events = vec![make_event(
            NaiveDate::from_ymd_opt(2024, 1, 10).unwrap(),
            NaiveDate::from_ymd_opt(2024, 1, 12).unwrap(),
            PRStatus::PostPR,
        )];
        let temp_events = vec![make_event(
            NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
            NaiveDate::from_ymd_opt(2024, 1, 4).unwrap(),
            PRStatus::PrePR,
        )];
        let details = calculate_days_at_date(
            &pr_events,
            &temp_events,
            &[],
            NaiveDate::from_ymd_opt(2024, 1, 12).unwrap(),
            10,
            365,
            true,
        )
        .expect("details");
        assert_eq!(details.pr_days, 2);
        assert_eq!(details.temp_days, 3);
        assert_eq!(details.temp_days_counted, 1.5);
        assert_eq!(details.total_days, 3.5);
    }

    #[test]
    fn calculate_days_at_date_respects_rolling_window() {
        let pr_events = vec![make_event(
            NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
            NaiveDate::from_ymd_opt(2024, 1, 10).unwrap(),
            PRStatus::PostPR,
        )];
        let details = calculate_days_at_date(
            &pr_events,
            &[],
            &[],
            NaiveDate::from_ymd_opt(2024, 1, 10).unwrap(),
            5,
            365,
            true,
        )
        .expect("details");

        assert_eq!(details.pr_days, 5);
        assert_eq!(details.filtered_pr_list.len(), 5);
        assert_eq!(
            details.filtered_pr_list.first().expect("first").date,
            NaiveDate::from_ymd_opt(2024, 1, 5).unwrap()
        );
        assert_eq!(
            details.filtered_pr_list.last().expect("last").date,
            NaiveDate::from_ymd_opt(2024, 1, 9).unwrap()
        );
    }

    #[test]
    fn calculate_days_at_date_counts_pr_absences() {
        let pr_events = vec![make_event(
            NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
            NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
            PRStatus::PostPR,
        )];
        let absences = vec![make_absence(
            NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
            NaiveDate::from_ymd_opt(2024, 1, 4).unwrap(),
        )];
        let details = calculate_days_at_date(
            &pr_events,
            &[],
            &absences,
            NaiveDate::from_ymd_opt(2024, 1, 4).unwrap(),
            10,
            365,
            true,
        )
        .expect("details");
        assert_eq!(details.pr_days, 1);
        assert_eq!(details.filtered_pr_list.len(), 3);
    }

    #[test]
    fn citizenship_stats_on_date_sets_window_label() {
        let pr_events = vec![make_event(
            NaiveDate::from_ymd_opt(2024, 1, 10).unwrap(),
            NaiveDate::from_ymd_opt(2024, 1, 12).unwrap(),
            PRStatus::PostPR,
        )];
        let stats = citizenship_stats_on_date(
            &pr_events,
            &[],
            &[],
            NaiveDate::from_ymd_opt(2024, 1, 12).unwrap(),
            1,
            10,
            0,
            true,
        )
        .expect("stats");
        assert_eq!(stats.window_start_label, "PR entry date");
        assert_eq!(
            stats.earliest_application_date,
            NaiveDate::from_ymd_opt(2024, 1, 11).unwrap()
        );
    }

    #[test]
    fn citizenship_stats_excludes_application_date_from_counted_window() {
        let pr_events = vec![make_event(
            NaiveDate::from_ymd_opt(2024, 4, 5).unwrap(),
            NaiveDate::from_ymd_opt(2026, 2, 11).unwrap(),
            PRStatus::PostPR,
        )];
        let temp_events = vec![make_event(
            NaiveDate::from_ymd_opt(2021, 2, 12).unwrap(),
            NaiveDate::from_ymd_opt(2024, 4, 4).unwrap(),
            PRStatus::PrePR,
        )];

        let stats = citizenship_stats_on_date(
            &pr_events,
            &temp_events,
            &[],
            NaiveDate::from_ymd_opt(2026, 2, 11).unwrap(),
            1095,
            5 * 365,
            365,
            true,
        )
        .expect("stats");

        assert_eq!(
            stats.effective_end_date,
            NaiveDate::from_ymd_opt(2026, 2, 10).unwrap()
        );
        assert_eq!(
            stats.temp_window_start_date,
            NaiveDate::from_ymd_opt(2021, 2, 12).unwrap()
        );
        assert_eq!(stats.pr_total_days, 677);
    }

    #[test]
    fn citizenship_counted_intervals_use_application_day_cutoff() {
        let pr_events = vec![make_event(
            NaiveDate::from_ymd_opt(2024, 4, 5).unwrap(),
            NaiveDate::from_ymd_opt(2026, 2, 11).unwrap(),
            PRStatus::PostPR,
        )];
        let temp_events = vec![make_event(
            NaiveDate::from_ymd_opt(2021, 2, 12).unwrap(),
            NaiveDate::from_ymd_opt(2024, 4, 4).unwrap(),
            PRStatus::PrePR,
        )];
        let intervals = citizenship_counted_intervals(
            &pr_events,
            &temp_events,
            &[],
            NaiveDate::from_ymd_opt(2026, 2, 11).unwrap(),
            5 * 365,
            true,
        )
        .expect("intervals");

        assert_eq!(
            intervals.pr_window_end,
            NaiveDate::from_ymd_opt(2026, 2, 10).unwrap()
        );
        assert_eq!(
            intervals.temp_window_start,
            NaiveDate::from_ymd_opt(2021, 2, 12).unwrap()
        );
        let pr_days: i64 = intervals
            .pr_present_intervals
            .iter()
            .map(|interval| interval.days_inclusive())
            .sum();
        assert_eq!(pr_days, 677);
    }

    #[test]
    fn check_pr_time_requirement_with_today_event() {
        let today = chrono::Local::now().date_naive();
        let events = vec![make_event(today, today, PRStatus::PostPR)];
        let output =
            check_pr_time_requirement(&events, &[], &events, 1, 1, false, false).expect("output");
        assert!(output.today_stats.meets);
        assert_eq!(output.today_stats.days, 1);
        assert_eq!(output.today_stats.total_days, 1);
        assert_eq!(output.last_event_end_date, today);
        assert!(!output.last_event_end_estimated);
        assert!(output.last_event_stats.is_none());
    }

    #[test]
    fn check_pr_time_requirement_uses_alignment_events_for_absences() {
        let pr_events = vec![make_event(
            NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
            NaiveDate::from_ymd_opt(2024, 1, 2).unwrap(),
            PRStatus::PostPR,
        )];
        let temp_events = vec![
            make_event(
                NaiveDate::from_ymd_opt(2021, 2, 1).unwrap(),
                NaiveDate::from_ymd_opt(2021, 2, 16).unwrap(),
                PRStatus::PrePR,
            ),
            make_event(
                NaiveDate::from_ymd_opt(2021, 2, 20).unwrap(),
                NaiveDate::from_ymd_opt(2021, 3, 1).unwrap(),
                PRStatus::PrePR,
            ),
        ];
        let absences = vec![make_absence(
            NaiveDate::from_ymd_opt(2021, 2, 16).unwrap(),
            NaiveDate::from_ymd_opt(2021, 2, 20).unwrap(),
        )];
        let mut alignment_events = Vec::new();
        alignment_events.extend_from_slice(&pr_events);
        alignment_events.extend_from_slice(&temp_events);

        let _ = check_pr_time_requirement(
            &pr_events,
            &absences,
            &alignment_events,
            1,
            365,
            false,
            false,
        )
        .expect("output");
    }
}
