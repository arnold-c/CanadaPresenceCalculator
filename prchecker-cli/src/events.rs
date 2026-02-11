use std::collections::{HashMap, HashSet};

use chrono::{
    DateTime, FixedOffset, LocalResult, NaiveDate, NaiveDateTime, NaiveTime, Offset, TimeZone,
};
use once_cell::sync::Lazy;
use regex::Regex;

use crate::calendar::{get_cal, split_events};
use crate::errors::{PrCheckerError, Result};
use crate::models::{AbsenceEvent, Event, PRStatus};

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

/// Fetch calendar events and normalize them into AbsenceEvent records.
pub fn create_absence_events(
    url: &str,
    acceptable_timezones: &[String],
    timezone_strict: bool,
) -> Result<Vec<AbsenceEvent>> {
    let body = get_cal(url)?;
    let events = split_events(&body)?;
    create_absence_events_from_maps(&events, acceptable_timezones, timezone_strict)
}

/// Convert raw calendar maps into typed AbsenceEvent entries.
pub fn create_absence_events_from_maps(
    events: &[HashMap<String, String>],
    acceptable_timezones: &[String],
    timezone_strict: bool,
) -> Result<Vec<AbsenceEvent>> {
    let mut event_list = Vec::new();
    for event in events {
        let evt = create_absence_event(event, acceptable_timezones, timezone_strict)?;
        event_list.push(evt);
    }
    Ok(event_list)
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
            let start_date = event.start_datetime.date_naive();
            if start_date <= cutoff_date {
                let end_date = event.end_datetime.date_naive();
                let adjusted_end = std::cmp::min(end_date, cutoff_date);
                let adjusted_end_dt = if end_date == adjusted_end {
                    event.end_datetime
                } else {
                    datetime_at_end_of_day(adjusted_end, *event.end_datetime.offset())
                };
                let total_days = event_total_days(event);
                let eligible_days = event_eligible_days(total_days, pr_status);
                present_events.push(Event {
                    start_datetime: event.start_datetime,
                    end_datetime: adjusted_end_dt,
                    entry_port: event.entry_port.clone(),
                    exit_port: event.exit_port.clone(),
                    total_days,
                    eligible_days,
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

fn datetime_at_start_of_day(date: NaiveDate, offset: FixedOffset) -> DateTime<FixedOffset> {
    let naive = NaiveDateTime::new(date, NaiveTime::from_hms_opt(0, 0, 0).unwrap());
    offset.from_local_datetime(&naive).single().unwrap()
}

fn datetime_at_end_of_day(date: NaiveDate, offset: FixedOffset) -> DateTime<FixedOffset> {
    let naive = NaiveDateTime::new(date, NaiveTime::from_hms_opt(23, 59, 59).unwrap());
    offset.from_local_datetime(&naive).single().unwrap()
}

/// Clip events to a date range and adjust durations.
pub fn filter_events_by_range(
    events: &[Event],
    start_date: NaiveDate,
    end_date: NaiveDate,
) -> Vec<Event> {
    if start_date > end_date {
        return Vec::new();
    }

    let mut filtered = Vec::new();
    for event in events {
        let event_start = event.start_datetime.date_naive();
        let event_end = event.end_datetime.date_naive();

        if event_end < start_date || event_start > end_date {
            continue;
        }

        let adjusted_start = std::cmp::max(event_start, start_date);
        let adjusted_end = std::cmp::min(event_end, end_date);
        let adjusted_start_dt = if adjusted_start == event_start {
            event.start_datetime
        } else {
            datetime_at_start_of_day(adjusted_start, *event.start_datetime.offset())
        };
        let adjusted_end_dt = if adjusted_end == event_end {
            event.end_datetime
        } else {
            datetime_at_end_of_day(adjusted_end, *event.end_datetime.offset())
        };
        let total_days = event_total_days_from_dt(adjusted_start_dt, adjusted_end_dt);
        let eligible_days = event_eligible_days(total_days, event.pr_status);

        filtered.push(Event {
            start_datetime: adjusted_start_dt,
            end_datetime: adjusted_end_dt,
            entry_port: event.entry_port.clone(),
            exit_port: event.exit_port.clone(),
            total_days,
            eligible_days,
            pr_status: event.pr_status,
            notes: event.notes.clone(),
            end_date_estimated: event.end_date_estimated,
        });
    }

    filtered
}

/// Clip absence events to a date range.
pub fn filter_absence_events_by_range(
    events: &[AbsenceEvent],
    start_date: NaiveDate,
    end_date: NaiveDate,
) -> Vec<AbsenceEvent> {
    if start_date > end_date {
        return Vec::new();
    }

    let mut filtered = Vec::new();
    for event in events {
        let event_start = event.start_datetime.date_naive();
        let event_end = event.end_datetime.date_naive();

        if event_end < start_date || event_start > end_date {
            continue;
        }

        let adjusted_start = std::cmp::max(event_start, start_date);
        let adjusted_end = std::cmp::min(event_end, end_date);
        let adjusted_start_dt = if adjusted_start == event_start {
            event.start_datetime
        } else {
            datetime_at_start_of_day(adjusted_start, *event.start_datetime.offset())
        };
        let adjusted_end_dt = if adjusted_end == event_end {
            event.end_datetime
        } else {
            datetime_at_end_of_day(adjusted_end, *event.end_datetime.offset())
        };

        filtered.push(AbsenceEvent {
            start_datetime: adjusted_start_dt,
            end_datetime: adjusted_end_dt,
            destination: event.destination.clone(),
            reason: event.reason.clone(),
        });
    }

    filtered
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
    let total_days = event_total_days_from_dt(start_dt, end_dt);
    let eligible_days = event_eligible_days(total_days, pr_status);
    // let total_days = (end_dt.date_naive() - start_dt.date_naive()).num_days() as i64 + 1;
    // let eligible_days = if pr_status == PRStatus::PrePR {
    //     total_days * 0.5
    // } else {
    //     total_days as f64
    // };
    let notes = event_notes(event);

    Ok(Event {
        start_datetime: start_dt,
        end_datetime: end_dt,
        entry_port,
        exit_port,
        total_days,
        eligible_days,
        pr_status,
        notes,
        end_date_estimated,
    })
}

/// Convert a raw calendar map into a single AbsenceEvent.
pub fn create_absence_event(
    event: &HashMap<String, String>,
    acceptable_timezones: &[String],
    timezone_strict: bool,
) -> Result<AbsenceEvent> {
    let summary_raw = event
        .get("SUMMARY")
        .ok_or_else(|| PrCheckerError::Parse("Missing SUMMARY".to_string()))?;
    let destination = summary_raw.trim().to_string();
    let start_dt = get_datetime(event, "start", acceptable_timezones, timezone_strict)?;
    let end_dt = get_datetime(event, "end", acceptable_timezones, timezone_strict)?;
    let reason = event_notes(event);

    Ok(AbsenceEvent {
        start_datetime: start_dt,
        end_datetime: end_dt,
        destination,
        reason,
    })
}

/// Validate that absence boundaries align with presence events.
pub fn validate_absence_presence_alignment(
    absences: &[AbsenceEvent],
    presence_events: &[Event],
) -> Result<()> {
    if absences.is_empty() || presence_events.is_empty() {
        return Ok(());
    }

    let mut presence_starts = HashSet::with_capacity(presence_events.len());
    let mut presence_ends = HashSet::with_capacity(presence_events.len());
    for event in presence_events {
        presence_starts.insert(event.start_datetime);
        presence_ends.insert(event.end_datetime);
    }

    let mut missing_start = Vec::new();
    let mut missing_end = Vec::new();
    for absence in absences {
        if !presence_ends.contains(&absence.start_datetime) {
            missing_start.push(absence);
        }
        if !presence_starts.contains(&absence.end_datetime) {
            missing_end.push(absence);
        }
    }

    if missing_start.is_empty() && missing_end.is_empty() {
        return Ok(());
    }

    let normalized_description = |value: &str| {
        let sanitized = value.replace(['\n', '\r'], " ");
        let trimmed = sanitized.trim();
        if trimmed.is_empty() {
            "unknown".to_string()
        } else {
            trimmed.to_string()
        }
    };
    let nearest_presence_end = |target: DateTime<FixedOffset>| {
        presence_events.iter().min_by_key(|event| {
            let delta = event.end_datetime - target;
            delta.num_seconds().abs()
        })
    };
    let nearest_presence_start = |target: DateTime<FixedOffset>| {
        presence_events.iter().min_by_key(|event| {
            let delta = event.start_datetime - target;
            delta.num_seconds().abs()
        })
    };

    let mut message = String::from("Absence boundaries do not align with presence events.");
    if !missing_start.is_empty() {
        message.push_str("\n\nAbsence start datetime missing presence end:");
        for absence in &missing_start {
            let nearest = nearest_presence_end(absence.start_datetime);
            let (presence_date, presence_port) = match nearest {
                Some(event) => (event.end_datetime.to_rfc3339(), event.exit_port.clone()),
                None => ("unknown".to_string(), "unknown".to_string()),
            };
            message.push_str(&format!(
                "\n- {} ({}) nearest presence end: {} port: {}",
                absence.start_datetime.to_rfc3339(),
                normalized_description(&absence.reason),
                presence_date,
                presence_port
            ));
        }
    }
    if !missing_end.is_empty() {
        message.push_str("\n\nAbsence end datetime missing presence start:");
        for absence in &missing_end {
            let nearest = nearest_presence_start(absence.end_datetime);
            let (presence_date, presence_port) = match nearest {
                Some(event) => (event.start_datetime.to_rfc3339(), event.entry_port.clone()),
                None => ("unknown".to_string(), "unknown".to_string()),
            };
            message.push_str(&format!(
                "\n- {} ({}) nearest presence start: {} port: {}",
                absence.end_datetime.to_rfc3339(),
                normalized_description(&absence.reason),
                presence_date,
                presence_port
            ));
        }
    }

    Err(PrCheckerError::Date(message))
}

/// Parse a DTSTART/DTEND datetime with timezone validation.
///
/// Return a datetime object that has a fixed offset from UTC.
fn get_datetime(
    event: &HashMap<String, String>,
    kind: &str,
    acceptable_timezones: &[String],
    timezone_strict: bool,
) -> Result<DateTime<FixedOffset>> {
    let key_string = format!("DT{}", kind.to_uppercase());
    let summary = event
        .get("SUMMARY")
        .map(String::as_str)
        .unwrap_or("unknown");

    for (key, value) in event {
        if key.contains(&format!("{key_string};VALUE=DATE")) {
            return Err(PrCheckerError::Date(format!(
                "Event ({summary} - {value}) {kind} date is not a datetime\nCheck event: {key}: {value}"
            )));
        }
        if key.contains(&format!("{key_string};TZID")) {
            let tz = key.split('=').nth(1).unwrap_or("");
            if timezone_strict && !acceptable_timezones.iter().any(|t| t == tz) {
                return Err(PrCheckerError::Date(format!(
                    "Event ({summary} - {value}) {kind} date does not use an acceptable timezone: {tz}"
                )));
            }
            let parsed = NaiveDateTime::parse_from_str(value, "%Y%m%dT%H%M%S")
                .map_err(|err| PrCheckerError::Date(err.to_string()))?;
            let parsed_tz: chrono_tz::Tz = tz
                .parse()
                .map_err(|_| PrCheckerError::Date(format!("Unsupported timezone: {tz}")))?;
            let localized = parsed_tz.from_local_datetime(&parsed);
            let localized = match localized {
                LocalResult::Single(dt) => dt,
                LocalResult::Ambiguous(_, _) => {
                    return Err(PrCheckerError::Date(format!(
                        "Event ({summary} - {value}) {kind} date is ambiguous in timezone: {tz}"
                    )))
                }
                LocalResult::None => {
                    return Err(PrCheckerError::Date(format!(
                        "Event ({summary} - {value}) {kind} date is not valid in timezone: {tz}"
                    )))
                }
            };
            return Ok(localized.with_timezone(&localized.offset().fix()));
        }
    }

    Err(PrCheckerError::Date(format!(
        "Event ({summary}) {kind} date not found"
    )))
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
        let start_date = event.start_datetime.date_naive();
        let end_date = event.end_datetime.date_naive();

        if start_date <= today && today <= end_date {
            if event.end_date_estimated {
                return today;
            }
            return end_date;
        }
    }

    let mut past_events: Vec<&Event> = events
        .iter()
        .filter(|event| event.end_datetime.date_naive() <= today)
        .collect();
    if !past_events.is_empty() {
        past_events.sort_by_key(|event| event.end_datetime.date_naive());
        return past_events
            .last()
            .map(|event| event.end_datetime.date_naive())
            .unwrap_or(today);
    }

    if !events.is_empty() {
        let mut future_events = events.to_vec();
        future_events.sort_by_key(|event| event.end_datetime.date_naive());
        return future_events
            .first()
            .map(|event| event.end_datetime.date_naive())
            .unwrap_or(today);
    }

    today
}

fn event_total_days_from_dt(start_dt: DateTime<FixedOffset>, end_dt: DateTime<FixedOffset>) -> i64 {
    (end_dt.date_naive() - start_dt.date_naive()).num_days() + 1
}

fn event_total_days(event: &Event) -> i64 {
    let start_date = event.start_datetime.date_naive();
    let end_date = event.end_datetime.date_naive();
    (end_date - start_date).num_days() + 1
}

fn event_eligible_days(total_days: i64, pr_status: PRStatus) -> f64 {
    match pr_status {
        PRStatus::PrePR => total_days as f64 * 0.5,
        PRStatus::PostPR => total_days as f64,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn event_map(summary: &str, start: &str, end: &str) -> HashMap<String, String> {
        let mut map = HashMap::new();
        map.insert("SUMMARY".to_string(), summary.to_string());
        map.insert(
            "DTSTART;TZID=America/Toronto".to_string(),
            start.to_string(),
        );
        map.insert("DTEND;TZID=America/Toronto".to_string(), end.to_string());
        map
    }

    fn make_presence_event(start: DateTime<FixedOffset>, end: DateTime<FixedOffset>) -> Event {
        Event {
            start_datetime: start,
            end_datetime: end,
            entry_port: "YYZ".to_string(),
            exit_port: "YYZ".to_string(),
            total_days: 1,
            eligible_days: 1.0,
            pr_status: PRStatus::PostPR,
            notes: String::new(),
            end_date_estimated: false,
        }
    }

    fn make_absence(start: DateTime<FixedOffset>, end: DateTime<FixedOffset>) -> AbsenceEvent {
        AbsenceEvent {
            start_datetime: start,
            end_datetime: end,
            destination: "United States".to_string(),
            reason: String::new(),
        }
    }

    #[test]
    fn strip_end_date_prefix_detects_estimates() {
        let (stripped, estimated) = strip_end_date_prefix("[estimated] YYZ\\;YVR");
        assert_eq!(stripped, "YYZ\\;YVR");
        assert!(estimated);
    }

    #[test]
    fn strip_end_date_prefix_leaves_clean_summary() {
        let (stripped, estimated) = strip_end_date_prefix("YYZ\\;YVR");
        assert_eq!(stripped, "YYZ\\;YVR");
        assert!(!estimated);
    }

    #[test]
    fn ports_parses_entry_and_exit() {
        assert_eq!(ports("YYZ\\;YVR"), ("YYZ".to_string(), "YVR".to_string()));
        assert_eq!(ports("YYZ"), ("YYZ".to_string(), "YYZ".to_string()));
    }

    #[test]
    fn filter_events_by_range_preserves_times_when_unclipped() {
        let offset = FixedOffset::east_opt(-5 * 3600).unwrap();
        let start = NaiveDate::from_ymd_opt(2024, 2, 12)
            .unwrap()
            .and_hms_opt(16, 0, 0)
            .unwrap();
        let end = NaiveDate::from_ymd_opt(2024, 2, 16)
            .unwrap()
            .and_hms_opt(16, 30, 0)
            .unwrap();
        let event = Event {
            start_datetime: offset.from_local_datetime(&start).single().unwrap(),
            end_datetime: offset.from_local_datetime(&end).single().unwrap(),
            entry_port: "YYZ".to_string(),
            exit_port: "YYZ".to_string(),
            total_days: 5,
            eligible_days: 5.0,
            pr_status: PRStatus::PostPR,
            notes: String::new(),
            end_date_estimated: false,
        };

        let filtered = filter_events_by_range(
            &[event.clone()],
            NaiveDate::from_ymd_opt(2024, 2, 12).unwrap(),
            NaiveDate::from_ymd_opt(2024, 2, 16).unwrap(),
        );

        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].start_datetime, event.start_datetime);
        assert_eq!(filtered[0].end_datetime, event.end_datetime);
        assert_eq!(filtered[0].eligible_days, 5.0);
    }

    #[test]
    fn filter_events_by_range_clips_times_to_day_bounds() {
        let offset = FixedOffset::east_opt(-5 * 3600).unwrap();
        let start = NaiveDate::from_ymd_opt(2024, 2, 10)
            .unwrap()
            .and_hms_opt(16, 0, 0)
            .unwrap();
        let end = NaiveDate::from_ymd_opt(2024, 2, 20)
            .unwrap()
            .and_hms_opt(10, 0, 0)
            .unwrap();
        let event = Event {
            start_datetime: offset.from_local_datetime(&start).single().unwrap(),
            end_datetime: offset.from_local_datetime(&end).single().unwrap(),
            entry_port: "YYZ".to_string(),
            exit_port: "YYZ".to_string(),
            total_days: 11,
            eligible_days: 11.0,
            pr_status: PRStatus::PostPR,
            notes: String::new(),
            end_date_estimated: false,
        };

        let range_start = NaiveDate::from_ymd_opt(2024, 2, 12).unwrap();
        let range_end = NaiveDate::from_ymd_opt(2024, 2, 16).unwrap();
        let filtered = filter_events_by_range(&[event], range_start, range_end);

        assert_eq!(filtered.len(), 1);
        assert_eq!(
            filtered[0].start_datetime,
            datetime_at_start_of_day(range_start, offset)
        );
        assert_eq!(
            filtered[0].end_datetime,
            datetime_at_end_of_day(range_end, offset)
        );
        assert_eq!(filtered[0].eligible_days, 5.0);
    }

    #[test]
    fn create_event_builds_event_and_weights_prepr() {
        let mut map = event_map("YYZ\\;YVR", "20240101T000000", "20240103T000000");
        map.insert("DESCRIPTION".to_string(), "notes".to_string());
        let event = create_event(
            &map,
            PRStatus::PrePR,
            &["America/Toronto".to_string()],
            true,
        )
        .expect("event");
        assert_eq!(event.entry_port, "YYZ");
        assert_eq!(event.exit_port, "YVR");
        assert_eq!(event.eligible_days, 1.5);
        assert_eq!(event.notes, "notes");
    }

    #[test]
    fn create_absence_event_parses_destination_and_reason() {
        let mut map = event_map("United States", "20240101T000000", "20240102T000000");
        map.insert("DESCRIPTION".to_string(), "reason: work".to_string());
        let absence =
            create_absence_event(&map, &["America/Toronto".to_string()], true).expect("absence");
        assert_eq!(absence.destination, "United States");
        assert_eq!(absence.reason, "reason: work");
    }

    #[test]
    fn validate_absence_presence_alignment_accepts_matching_boundaries() {
        let offset = FixedOffset::east_opt(0).unwrap();
        let presence_start = offset.with_ymd_and_hms(2024, 1, 1, 9, 0, 0).unwrap();
        let absence_start = offset.with_ymd_and_hms(2024, 1, 10, 18, 0, 0).unwrap();
        let absence_end = offset.with_ymd_and_hms(2024, 1, 20, 8, 0, 0).unwrap();
        let presence_end = offset.with_ymd_and_hms(2024, 1, 30, 17, 0, 0).unwrap();
        let events = vec![
            make_presence_event(presence_start, absence_start),
            make_presence_event(absence_end, presence_end),
        ];
        let absences = vec![make_absence(absence_start, absence_end)];

        validate_absence_presence_alignment(&absences, &events).expect("aligned");
    }

    #[test]
    fn validate_absence_presence_alignment_reports_missing_boundaries() {
        let offset = FixedOffset::east_opt(0).unwrap();
        let presence_start = offset.with_ymd_and_hms(2024, 1, 1, 9, 0, 0).unwrap();
        let presence_end = offset.with_ymd_and_hms(2024, 1, 5, 17, 0, 0).unwrap();
        let absence_start = offset.with_ymd_and_hms(2024, 1, 6, 9, 0, 0).unwrap();
        let absence_end = offset.with_ymd_and_hms(2024, 1, 8, 18, 0, 0).unwrap();
        let events = vec![make_presence_event(presence_start, presence_end)];
        let absences = vec![make_absence(absence_start, absence_end)];

        let err = validate_absence_presence_alignment(&absences, &events).expect_err("should fail");
        match err {
            PrCheckerError::Date(message) => {
                assert!(message.contains("Absence start datetime"));
                assert!(message.contains("Absence end datetime"));
            }
            other => panic!("unexpected error: {other:?}"),
        }
    }

    #[test]
    fn create_event_errors_on_missing_summary() {
        let mut map = HashMap::new();
        map.insert(
            "DTSTART;TZID=America/Toronto".to_string(),
            "20240101T000000".to_string(),
        );
        map.insert(
            "DTEND;TZID=America/Toronto".to_string(),
            "20240102T000000".to_string(),
        );
        let err = create_event(
            &map,
            PRStatus::PostPR,
            &["America/Toronto".to_string()],
            true,
        )
        .expect_err("should fail");
        match err {
            PrCheckerError::Parse(message) => assert!(message.contains("Missing SUMMARY")),
            other => panic!("unexpected error: {other:?}"),
        }
    }

    #[test]
    fn create_event_rejects_unacceptable_timezone() {
        let map = event_map("YYZ", "20240101T000000", "20240102T000000");
        let err = create_event(&map, PRStatus::PostPR, &[], true).expect_err("should fail");
        match err {
            PrCheckerError::Date(message) => {
                assert!(message.contains("acceptable timezone"));
            }
            other => panic!("unexpected error: {other:?}"),
        }
    }

    #[test]
    fn create_event_errors_on_date_only_fields() {
        let mut map = HashMap::new();
        map.insert("SUMMARY".to_string(), "YYZ".to_string());
        map.insert("DTSTART;VALUE=DATE".to_string(), "20240101".to_string());
        map.insert("DTEND;VALUE=DATE".to_string(), "20240102".to_string());
        let err = create_event(
            &map,
            PRStatus::PostPR,
            &["America/Toronto".to_string()],
            true,
        )
        .expect_err("should fail");
        match err {
            PrCheckerError::Date(message) => {
                assert!(message.contains("not a datetime"));
            }
            other => panic!("unexpected error: {other:?}"),
        }
    }

    #[test]
    fn find_current_or_most_recent_end_date_handles_estimated() {
        let today = chrono::Local::now().date_naive();
        let offset = FixedOffset::east_opt(0).unwrap();
        let event = Event {
            start_datetime: datetime_at_start_of_day(
                today.checked_sub_days(chrono::Days::new(1)).unwrap(),
                offset,
            ),
            end_datetime: datetime_at_start_of_day(
                today.checked_add_days(chrono::Days::new(2)).unwrap(),
                offset,
            ),
            entry_port: "YYZ".to_string(),
            exit_port: "YYZ".to_string(),
            total_days: 1,
            eligible_days: 1.0,
            pr_status: PRStatus::PostPR,
            notes: String::new(),
            end_date_estimated: true,
        };
        let end = find_current_or_most_recent_end_date(&[event]);
        assert_eq!(end, today);
    }

    #[test]
    fn find_current_or_most_recent_end_date_prefers_recent_past() {
        let today = chrono::Local::now().date_naive();
        let past_end = today.checked_sub_days(chrono::Days::new(2)).unwrap();
        let offset = FixedOffset::east_opt(0).unwrap();
        let past_event = Event {
            start_datetime: datetime_at_start_of_day(
                past_end.checked_sub_days(chrono::Days::new(1)).unwrap(),
                offset,
            ),
            end_datetime: datetime_at_start_of_day(past_end, offset),
            entry_port: "YYZ".to_string(),
            exit_port: "YYZ".to_string(),
            total_days: 1,
            eligible_days: 1.0,
            pr_status: PRStatus::PostPR,
            notes: String::new(),
            end_date_estimated: false,
        };
        let future_event = Event {
            start_datetime: datetime_at_start_of_day(
                today.checked_add_days(chrono::Days::new(1)).unwrap(),
                offset,
            ),
            end_datetime: datetime_at_start_of_day(
                today.checked_add_days(chrono::Days::new(3)).unwrap(),
                offset,
            ),
            entry_port: "YYZ".to_string(),
            exit_port: "YYZ".to_string(),
            total_days: 1,
            eligible_days: 1.0,
            pr_status: PRStatus::PostPR,
            notes: String::new(),
            end_date_estimated: false,
        };
        let end = find_current_or_most_recent_end_date(&[future_event, past_event]);
        assert_eq!(end, past_end);
    }
}
