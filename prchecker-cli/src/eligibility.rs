use chrono::{Duration, NaiveDate};
use serde::Serialize;

use crate::errors::{PrCheckerError, Result};
use crate::events::find_current_or_most_recent_end_date;
use crate::forecast::{forecast_eligible_date, ForecastResult};
use crate::models::{DailyPresence, Event, PRStatus};
use crate::presence::{
    calculate_start_date, create_presence_list, filter_presence_list_by_end_date,
    filter_presence_list_by_range,
};

#[derive(Clone, Debug, Serialize)]
pub struct PrCheckStats {
    pub days: i64,
    pub total_days: i64,
    pub pct: String,
    pub meets: bool,
    pub icon: String,
    pub start_date: NaiveDate,
    pub start_label: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct PrCheckOutput {
    pub min_required_days: i64,
    pub requirement_period_days: i64,
    pub min_required_time_pct: String,
    pub window_start_date: NaiveDate,
    pub today_stats: PrCheckStats,
    pub last_event_stats: Option<PrCheckStats>,
    pub last_event_end_date: NaiveDate,
    pub last_event_end_estimated: bool,
    pub planning_mode: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct DaysAtDateDetails {
    pub total_days: f64,
    pub pr_days: i64,
    pub temp_days: i64,
    pub temp_days_counted: f64,
    pub filtered_pr_list: Vec<DailyPresence>,
    pub filtered_temp_list: Vec<DailyPresence>,
}

#[derive(Clone, Debug, Serialize)]
pub struct CitizenshipStats {
    pub meets: bool,
    pub total_days: f64,
    pub pr_days: i64,
    pub temp_days: i64,
    pub temp_days_counted: f64,
    pub pr_total_days: i64,
    pub pr_days_pct: String,
    pub earliest_application_date: NaiveDate,
    pub min_required_time_pct: String,
    pub window_start_date: NaiveDate,
    pub window_start_label: String,
    pub temp_window_start_date: NaiveDate,
    pub temp_window_end_date: NaiveDate,
}

#[derive(Clone, Debug, Serialize)]
pub struct CitizenshipOutput {
    pub application_date: NaiveDate,
    pub stats: CitizenshipStats,
    pub forecast: Option<ForecastResult>,
}

pub fn check_pr_time_requirement(
    events: &[Event],
    min_required_time: i64,
    requirement_time_period: i64,
    planning_mode: bool,
    print_results: bool,
) -> Result<PrCheckOutput> {
    let min_required_time_pct = format!(
        "{:.1}",
        100.0 * min_required_time as f64 / requirement_time_period as f64
    );

    let presence_list = create_presence_list(events);
    let post_pr_events: Vec<&Event> = events
        .iter()
        .filter(|event| event.pr_status == PRStatus::PostPR)
        .collect();
    let pr_start_date = post_pr_events
        .iter()
        .map(|event| event.start_datetime.date())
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
        .map(|event| event.end_datetime.date())
        .max()
        .unwrap_or(today);
    let last_event_end_estimated = events
        .iter()
        .any(|event| event.end_datetime.date() == last_event_end_date && event.end_date_estimated);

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

    let output = PrCheckOutput {
        min_required_days: min_required_time,
        requirement_period_days: requirement_time_period,
        min_required_time_pct,
        window_start_date,
        today_stats,
        last_event_stats,
        last_event_end_date,
        last_event_end_estimated,
        planning_mode,
    };

    if print_results {
        print_pr_output(&output);
    }
    Ok(output)
}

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
}

pub fn check_citizenship_time_requirement(
    pr_events: &[Event],
    temp_events: &[Event],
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

    let stats = citizenship_stats_on_date(
        pr_events,
        temp_events,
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

fn print_citizenship_output(
    stats: &CitizenshipStats,
    application_date: NaiveDate,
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
        "\t- as a PR for {} out of {} days ({}%)",
        stats.pr_days, stats.pr_total_days, stats.pr_days_pct
    );
    println!(
        "\t  window: {} ({}) to {} (application date)",
        stats.window_start_date, stats.window_start_label, application_date
    );
    println!("\nThis totals {:.1} days in Canada", stats.total_days);
    println!(
        "Needed at least {} days out of {} days ({}%)",
        min_required_time, requirement_time_period, stats.min_required_time_pct
    );
}

pub fn citizenship_stats_on_date(
    pr_events: &[Event],
    temp_events: &[Event],
    check_date: NaiveDate,
    min_required_time: i64,
    requirement_time_period: i64,
    max_temp_contribution: i64,
    planning_mode: bool,
) -> Result<CitizenshipStats> {
    let pr_date = get_pr_date(pr_events)?;
    let min_pr_contribution = min_required_time - max_temp_contribution;
    let earliest_application_date = pr_date + Duration::days(min_pr_contribution);

    let effective_end_date = if planning_mode {
        check_date
    } else {
        let mut all_events = Vec::new();
        all_events.extend_from_slice(pr_events);
        all_events.extend_from_slice(temp_events);
        let current_or_recent_end = find_current_or_most_recent_end_date(&all_events);
        std::cmp::min(check_date, current_or_recent_end)
    };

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
        check_date,
        requirement_time_period,
        max_temp_contribution,
        planning_mode,
    )?;

    let pr_total_days = details.filtered_pr_list.len() as i64;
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
    })
}

pub fn is_eligible_on_date(
    pr_events: &[Event],
    temp_events: &[Event],
    check_date: NaiveDate,
    min_required_time: i64,
    requirement_time_period: i64,
    max_temp_contribution: i64,
    planning_mode: bool,
) -> Result<bool> {
    let stats = citizenship_stats_on_date(
        pr_events,
        temp_events,
        check_date,
        min_required_time,
        requirement_time_period,
        max_temp_contribution,
        planning_mode,
    )?;
    Ok(stats.meets)
}

pub fn calculate_days_at_date(
    pr_events: &[Event],
    temp_events: &[Event],
    check_date: NaiveDate,
    requirement_time_period: i64,
    max_temp_contribution: i64,
    planning_mode: bool,
) -> Result<DaysAtDateDetails> {
    let pr_date = get_pr_date(pr_events)?;
    let effective_end_date = if planning_mode {
        check_date
    } else {
        let mut all_events = Vec::new();
        all_events.extend_from_slice(pr_events);
        all_events.extend_from_slice(temp_events);
        let current_or_recent_end = find_current_or_most_recent_end_date(&all_events);
        std::cmp::min(check_date, current_or_recent_end)
    };

    let filtered_pr_list = filter_presence_list_by_end_date(
        &create_presence_list(pr_events),
        effective_end_date,
        requirement_time_period,
    );

    let (filtered_temp_list, temp_days_in_canada) = if !temp_events.is_empty() {
        let temp_list = create_presence_list(temp_events);
        let start = effective_end_date - Duration::days(requirement_time_period - 1);
        let end = pr_date - Duration::days(1);
        let filtered = filter_presence_list_by_range(&temp_list, start, end);
        let count = filtered.iter().filter(|presence| presence.presence).count() as i64;
        (filtered, count)
    } else {
        (Vec::new(), 0)
    };

    let pr_days_in_canada = filtered_pr_list
        .iter()
        .filter(|presence| presence.presence)
        .count() as i64;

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

pub fn get_pr_date(pr_events: &[Event]) -> Result<NaiveDate> {
    pr_events
        .iter()
        .map(|event| event.start_datetime.date())
        .min()
        .ok_or_else(|| PrCheckerError::Date("No PR events found".to_string()))
}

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
    Err(PrCheckerError::Date(format!(
        "Application date {} is before the earliest eligible application date of {}",
        application_date, earliest_application_date
    )))
}
