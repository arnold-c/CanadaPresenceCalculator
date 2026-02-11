use chrono::{Duration, NaiveDate};
use serde::Serialize;

use crate::eligibility::{citizenship_stats_on_date, is_eligible_on_date};
use crate::errors::Result;
use crate::events::find_current_or_most_recent_end_date;
use crate::models::{AbsenceEvent, Event};

/// Forecast details for citizenship eligibility.
#[derive(Clone, Debug, Serialize)]
pub struct ForecastResult {
    /// Forecasted eligible date.
    pub eligible_date: NaiveDate,
    /// Additional days needed if not eligible.
    pub days_needed: i64,
    /// Whether current events can satisfy requirements.
    pub can_meet_with_current_events: bool,
    /// Whether planning mode was enabled.
    pub planning_mode: bool,
    /// Force forecast messaging even if eligible.
    pub force_forecast_message: bool,
}

/// Forecast the earliest eligibility date based on events.
pub fn forecast_eligible_date(
    pr_events: &[Event],
    temp_events: &[Event],
    absences: &[AbsenceEvent],
    min_required_time: i64,
    requirement_time_period: i64,
    max_temp_contribution: i64,
    print_results: bool,
    force_forecast_message: bool,
    planning_mode: bool,
) -> Result<ForecastResult> {
    let mut all_events = Vec::new();
    all_events.extend_from_slice(pr_events);
    all_events.extend_from_slice(temp_events);

    let last_event_end = if planning_mode {
        let last_pr_end = pr_events
            .iter()
            .map(|event| event.end_datetime.date_naive())
            .max()
            .unwrap_or_else(|| NaiveDate::from_ymd_opt(1, 1, 1).unwrap());
        let last_temp_end = temp_events
            .iter()
            .map(|event| event.end_datetime.date_naive())
            .max()
            .unwrap_or_else(|| NaiveDate::from_ymd_opt(1, 1, 1).unwrap());
        std::cmp::max(last_pr_end, last_temp_end)
    } else {
        find_current_or_most_recent_end_date(&all_events)
    };

    let stats_at_last_event = citizenship_stats_on_date(
        pr_events,
        temp_events,
        absences,
        last_event_end,
        min_required_time,
        requirement_time_period,
        max_temp_contribution,
        planning_mode,
    )?;
    let earliest_possible_date = stats_at_last_event.earliest_application_date;

    let search_start = if planning_mode {
        earliest_possible_date
    } else {
        std::cmp::max(earliest_possible_date, chrono::Local::now().date_naive())
    };

    let mut candidate = search_start;
    while candidate <= last_event_end {
        if is_eligible_on_date(
            pr_events,
            temp_events,
            absences,
            candidate,
            min_required_time,
            requirement_time_period,
            max_temp_contribution,
            planning_mode,
        )? {
            let result = ForecastResult {
                eligible_date: candidate,
                days_needed: 0,
                can_meet_with_current_events: true,
                planning_mode,
                force_forecast_message,
            };
            if print_results {
                print_forecast_results(&result, min_required_time, requirement_time_period);
            }
            return Ok(result);
        }
        candidate += Duration::days(1);
    }

    let days_accumulated = stats_at_last_event.total_days;
    let days_still_needed = min_required_time as f64 - days_accumulated;
    let days_needed = if days_still_needed <= 0.0 {
        0
    } else {
        days_still_needed.ceil() as i64
    };

    if days_needed == 0 {
        let forecasted_eligible_date = std::cmp::max(last_event_end, earliest_possible_date);
        let result = ForecastResult {
            eligible_date: forecasted_eligible_date,
            days_needed: 0,
            can_meet_with_current_events: true,
            planning_mode,
            force_forecast_message,
        };
        if print_results {
            print_forecast_results(&result, min_required_time, requirement_time_period);
        }
        return Ok(result);
    }

    if print_results {
        let mode_description = if planning_mode {
            "all calendar entries"
        } else {
            "events up to current or most recent trip"
        };
        println!("⚠️  Cannot meet citizenship requirements with {mode_description}.");
        println!(
            "Forecasting eligibility assuming continuous presence in Canada from last entry..."
        );
    }

    let mut forecasted_eligible_date = last_event_end + Duration::days(days_needed);
    if forecasted_eligible_date < earliest_possible_date {
        forecasted_eligible_date = earliest_possible_date;
    }

    let result = ForecastResult {
        eligible_date: forecasted_eligible_date,
        days_needed,
        can_meet_with_current_events: false,
        planning_mode,
        force_forecast_message,
    };
    if print_results {
        print_forecast_results(&result, min_required_time, requirement_time_period);
    }

    Ok(result)
}

/// Print human-friendly forecast results.
pub fn print_forecast_results(
    result: &ForecastResult,
    min_required_time: i64,
    requirement_time_period: i64,
) {
    let min_required_time_pct = 100.0 * min_required_time as f64 / requirement_time_period as f64;
    let mode_description = if result.planning_mode {
        "all calendar entries"
    } else {
        "events up to current or most recent trip"
    };

    println!("{}", "=".repeat(60));

    if result.can_meet_with_current_events && !result.force_forecast_message {
        println!("✅ Eligible for citizenship application!");
        println!("Forecasted eligible date: {}", result.eligible_date);
        println!("\nBased on {mode_description},");
        println!("you can apply for citizenship on or after this date.");
    } else {
        println!("📅 Forecasted eligible date: {}", result.eligible_date);
        println!("\nBased on {mode_description},");
        println!("assuming continuous presence in Canada from the last calendar entry,");
        println!(
            "you will need {} more days to meet the requirement",
            result.days_needed
        );
        println!(
            "of {} days out of {} days ({:.1}%).",
            min_required_time, requirement_time_period, min_required_time_pct
        );
    }

    println!("{}", "=".repeat(60));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::PRStatus;
    use chrono::TimeZone;

    fn make_event(start: NaiveDate, end: NaiveDate) -> Event {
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
            pr_status: PRStatus::PostPR,
            notes: String::new(),
            end_date_estimated: false,
        }
    }

    #[test]
    fn forecast_eligible_date_returns_current_when_no_minimum() {
        let date = NaiveDate::from_ymd_opt(2024, 1, 10).unwrap();
        let pr_events = vec![make_event(date, date)];
        let result = forecast_eligible_date(&pr_events, &[], &[], 0, 1, 0, false, false, true)
            .expect("forecast");
        assert_eq!(result.eligible_date, date);
        assert!(result.can_meet_with_current_events);
        assert_eq!(result.days_needed, 0);
    }
}
