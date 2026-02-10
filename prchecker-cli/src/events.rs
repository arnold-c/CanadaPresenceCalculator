use std::collections::HashMap;

use chrono::{NaiveDate, NaiveDateTime};
use once_cell::sync::Lazy;
use regex::Regex;

use crate::calendar::{get_cal, split_events};
use crate::errors::{PrCheckerError, Result};
use crate::models::{Event, PRStatus};

/// Prefixes that signal estimated end dates in summaries.
const PREFIX_OPTIONS: &str = "est|estimate|estimated|temp|temporary|tmp";

/// Compiled regex for stripping estimated end-date prefixes.
static END_DATE_PREFIX_REGEX: Lazy<Regex> = Lazy::new(|| {
    let pattern = format!(
        r"(?i)^\s*(?:\[(?:{opts})\]|\((?:{opts})\)|(?:{opts})\s*-\s*)\s*",
        opts = PREFIX_OPTIONS
    );
    Regex::new(&pattern).expect("END_DATE_PREFIX_REGEX should compile")
});

/// Remove estimated end-date prefixes from a summary string.
pub fn strip_end_date_prefix(summary: &str) -> (String, bool) {
    if let Some(matched) = END_DATE_PREFIX_REGEX.find(summary) {
        let stripped = END_DATE_PREFIX_REGEX.replace(summary, "");
        return (stripped.trim().to_string(), !matched.as_str().is_empty());
    }

    (summary.to_string(), false)
}

/// Fetch calendar events and normalize them into Event records.
pub fn create_time_in_canada_events(
    url: &str,
    pr_status: PRStatus,
    acceptable_timezones: &[String],
    filter_to_present: bool,
    timezone_strict: bool,
) -> Result<Vec<Event>> {
    let body = get_cal(url)?;
    let events = split_events(&body)?;
    create_events(
        &events,
        pr_status,
        acceptable_timezones,
        filter_to_present,
        timezone_strict,
    )
}

/// Convert raw calendar maps into typed Event entries.
pub fn create_events(
    events: &[HashMap<String, String>],
    pr_status: PRStatus,
    acceptable_timezones: &[String],
    filter_to_present: bool,
    timezone_strict: bool,
) -> Result<Vec<Event>> {
    let mut event_list = Vec::new();
    for event in events {
        let evt = create_event(event, pr_status, acceptable_timezones, timezone_strict)?;
        event_list.push(evt);
    }

    if filter_to_present {
        let cutoff_date = find_current_or_most_recent_end_date(&event_list);
        let mut present_events = Vec::new();
        for event in &event_list {
            let start_date = event.start_datetime.date();
            if start_date <= cutoff_date {
                let end_date = event.end_datetime.date();
                let adjusted_end = std::cmp::min(end_date, cutoff_date);
                let adjusted_end_dt = NaiveDateTime::new(
                    adjusted_end,
                    chrono::NaiveTime::from_hms_opt(0, 0, 0).unwrap(),
                );
                let mut duration_days = (adjusted_end - start_date).num_days() as f64 + 1.0;
                if event.pr_status == PRStatus::PrePR {
                    duration_days *= 0.5;
                }
                present_events.push(Event {
                    start_datetime: event.start_datetime,
                    end_datetime: adjusted_end_dt,
                    entry_port: event.entry_port.clone(),
                    exit_port: event.exit_port.clone(),
                    duration_days,
                    pr_status: event.pr_status,
                    notes: event.notes.clone(),
                    end_date_estimated: event.end_date_estimated,
                });
            }
        }
        return Ok(present_events);
    }

    Ok(event_list)
}

/// Convert a raw calendar map into a single Event.
pub fn create_event(
    event: &HashMap<String, String>,
    pr_status: PRStatus,
    acceptable_timezones: &[String],
    timezone_strict: bool,
) -> Result<Event> {
    let summary_raw = event
        .get("SUMMARY")
        .ok_or_else(|| PrCheckerError::Parse("Missing SUMMARY".to_string()))?;
    let (summary, end_date_estimated) = strip_end_date_prefix(summary_raw);
    let (entry_port, exit_port) = ports(&summary);
    let start_dt = get_datetime(event, "start", acceptable_timezones, timezone_strict)?;
    let end_dt = get_datetime(event, "end", acceptable_timezones, timezone_strict)?;
    let mut duration_days = (end_dt.date() - start_dt.date()).num_days() as f64 + 1.0;
    if pr_status == PRStatus::PrePR {
        duration_days *= 0.5;
    }
    let notes = event_notes(event);

    Ok(Event {
        start_datetime: start_dt,
        end_datetime: end_dt,
        entry_port,
        exit_port,
        duration_days,
        pr_status,
        notes,
        end_date_estimated,
    })
}

/// Parse a DTSTART/DTEND datetime with timezone validation.
fn get_datetime(
    event: &HashMap<String, String>,
    kind: &str,
    acceptable_timezones: &[String],
    timezone_strict: bool,
) -> Result<NaiveDateTime> {
    let key_string = format!("DT{}", kind.to_uppercase());

    for (key, value) in event {
        if key.contains(&format!("{key_string};VALUE=DATE")) {
            return Err(PrCheckerError::Date(format!(
                "Event {kind} date is not a datetime\nCheck event: {key}: {value}"
            )));
        }
        if key.contains(&format!("{key_string};TZID")) {
            let tz = key.split('=').nth(1).unwrap_or("");
            if timezone_strict && !acceptable_timezones.iter().any(|t| t == tz) {
                return Err(PrCheckerError::Date(format!(
                    "Event {kind} date does not use an acceptable timezone: {tz}"
                )));
            }
            let parsed = NaiveDateTime::parse_from_str(value, "%Y%m%dT%H%M%S")
                .map_err(|err| PrCheckerError::Date(err.to_string()))?;
            return Ok(parsed);
        }
    }

    Err(PrCheckerError::Date(format!("Event {kind} date not found")))
}

/// Parse entry and exit ports from a summary field.
pub fn ports(summary: &str) -> (String, String) {
    let parts: Vec<&str> = summary.split("\\;").collect();
    if parts.len() == 1 {
        return (parts[0].to_string(), parts[0].to_string());
    }
    (parts[0].to_string(), parts[1].to_string())
}

/// Extract event notes from the DESCRIPTION field.
fn event_notes(event: &HashMap<String, String>) -> String {
    event
        .get("DESCRIPTION")
        .cloned()
        .unwrap_or_else(String::new)
}

/// Determine the effective end date for presence calculations.
///
/// The function prefers the end date of an event that spans today. If that
/// event's end is estimated, it returns today to avoid projecting beyond the
/// known range. If there is no current event, it returns the most recent past
/// event end date. If only future events exist, it returns the earliest future
/// end date. If the list is empty, it returns today.
pub fn find_current_or_most_recent_end_date(events: &[Event]) -> NaiveDate {
    let today = chrono::Local::now().date_naive();

    for event in events {
        let start_date = event.start_datetime.date();
        let end_date = event.end_datetime.date();

        if start_date <= today && today <= end_date {
            if event.end_date_estimated {
                return today;
            }
            return end_date;
        }
    }

    let mut past_events: Vec<&Event> = events
        .iter()
        .filter(|event| event.end_datetime.date() <= today)
        .collect();
    if !past_events.is_empty() {
        past_events.sort_by_key(|event| event.end_datetime.date());
        return past_events
            .last()
            .map(|event| event.end_datetime.date())
            .unwrap_or(today);
    }

    if !events.is_empty() {
        let mut future_events = events.to_vec();
        future_events.sort_by_key(|event| event.end_datetime.date());
        return future_events
            .first()
            .map(|event| event.end_datetime.date())
            .unwrap_or(today);
    }

    today
}
