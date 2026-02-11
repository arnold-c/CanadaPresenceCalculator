use std::collections::{HashMap, HashSet};

use chrono::{Duration, NaiveDate};

use crate::events::find_current_or_most_recent_end_date;
use crate::models::{AbsenceEvent, DailyPresence, Event, PRStatus};

/// Expand events into a de-duplicated daily presence list.
///
/// Each event contributes one `DailyPresence` entry per calendar day from
/// start to end (inclusive). After expansion, the list is sorted and unique by
/// date so overlapping events do not double-count a single day.
pub fn create_presence_list(events: &[Event]) -> Vec<DailyPresence> {
    let mut presence_list = Vec::new();

    for event in events {
        let start_date = event.start_datetime.date_naive();
        let end_date = event.end_datetime.date_naive();
        let mut current = start_date;
        while current <= end_date {
            presence_list.push(DailyPresence {
                date: current,
                presence: true,
                pr_status: event.pr_status,
            });
            current += Duration::days(1);
        }
    }

    presence_list.sort_by_key(|presence| presence.date);
    let mut seen = HashSet::new();
    presence_list.retain(|presence| seen.insert(presence.date));
    presence_list
}

/// Expand absence events into a set of full-day absences.
///
/// Absence days are counted as dates strictly between exit and re-entry.
pub fn absence_dates(absences: &[AbsenceEvent]) -> HashSet<NaiveDate> {
    let mut dates = HashSet::new();

    for absence in absences {
        let start_date = absence.start_datetime.date_naive();
        let end_date = absence.end_datetime.date_naive();
        if end_date <= start_date + Duration::days(1) {
            continue;
        }
        let mut current = start_date + Duration::days(1);
        let last = end_date - Duration::days(1);
        while current <= last {
            dates.insert(current);
            current += Duration::days(1);
        }
    }

    dates
}

/// Apply absences to a daily presence list by masking presence days.
pub fn apply_absences_to_presence_list(
    presence_list: &[DailyPresence],
    absence_dates: &HashSet<NaiveDate>,
) -> Vec<DailyPresence> {
    if absence_dates.is_empty() {
        return presence_list.to_vec();
    }

    let mut masked = Vec::with_capacity(presence_list.len());
    for presence in presence_list {
        let mut entry = presence.clone();
        if absence_dates.contains(&entry.date) {
            entry.presence = false;
        }
        masked.push(entry);
    }
    masked
}

/// Create a presence list and mask full-day absences.
pub fn create_presence_list_with_absences(
    events: &[Event],
    absences: &[AbsenceEvent],
) -> Vec<DailyPresence> {
    let presence_list = create_presence_list(events);
    let absence_days = absence_dates(absences);
    apply_absences_to_presence_list(&presence_list, &absence_days)
}

/// Filter presence list based on planning mode and window size.
///
/// Planning mode uses the final day present in the list (or today if empty),
/// which allows future dates to be considered. Non-planning mode uses the
/// "current or most recent" trip end date to avoid counting future events.
pub fn filter_presence_list_by_mode(
    presence_list: &[DailyPresence],
    original_events: &[Event],
    requirement_time_period: i64,
    planning_mode: bool,
) -> Vec<DailyPresence> {
    let end_date = if planning_mode {
        presence_list
            .last()
            .map(|presence| presence.date)
            .unwrap_or_else(|| chrono::Local::now().date_naive())
    } else {
        find_current_or_most_recent_end_date(original_events)
    };

    filter_presence_list_by_end_date(presence_list, end_date, requirement_time_period)
}

/// Filter presence list by end date and window size.
///
/// The window start is computed with `calculate_start_date`, which ensures the
/// rolling window never predates the first entry date. The resulting list
/// includes explicit absence entries for dates with no presence.
pub fn filter_presence_list_by_end_date(
    presence_list: &[DailyPresence],
    end_date: NaiveDate,
    requirement_time_period: i64,
) -> Vec<DailyPresence> {
    if presence_list.is_empty() {
        return Vec::new();
    }

    let start_date = calculate_start_date(presence_list[0].date, end_date, requirement_time_period);
    filter_presence_list_by_range(presence_list, start_date, end_date)
}

/// Filter presence list to a specific date range.
///
/// The returned list is dense and contiguous: any date between start and end
/// that lacks a presence record is filled with `presence = false`. This keeps
/// totals consistent when computing percentages.
pub fn filter_presence_list_by_range(
    presence_list: &[DailyPresence],
    start_date: NaiveDate,
    end_date: NaiveDate,
) -> Vec<DailyPresence> {
    let filtered: Vec<DailyPresence> = presence_list
        .iter()
        .filter(|presence| presence.date >= start_date && presence.date <= end_date)
        .cloned()
        .collect();

    let pr_status = presence_list
        .first()
        .map(|presence| presence.pr_status)
        .unwrap_or(PRStatus::PostPR);

    let present_dates: HashMap<NaiveDate, DailyPresence> = filtered
        .into_iter()
        .map(|presence| (presence.date, presence))
        .collect();

    let mut final_list = Vec::new();
    let mut current = start_date;
    while current <= end_date {
        if let Some(existing) = present_dates.get(&current) {
            final_list.push(existing.clone());
        } else {
            final_list.push(DailyPresence {
                date: current,
                presence: false,
                pr_status,
            });
        }
        current += Duration::days(1);
    }

    final_list
}

/// Calculate the start date for a rolling window.
///
/// If the rolling window would start before the initial entry date, the entry
/// date is used instead. Otherwise the window starts at
/// `end_date - requirement_time_period + 1`.
pub fn calculate_start_date(
    entry_date: NaiveDate,
    end_date: NaiveDate,
    requirement_time_period: i64,
) -> NaiveDate {
    if end_date - Duration::days(requirement_time_period) > entry_date {
        return end_date - Duration::days(requirement_time_period) + Duration::days(1);
    }
    entry_date
}

#[cfg(test)]
mod tests {
    use super::*;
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
    fn create_presence_list_deduplicates_overlaps() {
        let event1 = make_event(
            NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
            NaiveDate::from_ymd_opt(2024, 1, 3).unwrap(),
        );
        let event2 = make_event(
            NaiveDate::from_ymd_opt(2024, 1, 2).unwrap(),
            NaiveDate::from_ymd_opt(2024, 1, 4).unwrap(),
        );
        let list = create_presence_list(&[event1, event2]);
        assert_eq!(list.len(), 4);
        assert_eq!(list[0].date, NaiveDate::from_ymd_opt(2024, 1, 1).unwrap());
        assert_eq!(list[3].date, NaiveDate::from_ymd_opt(2024, 1, 4).unwrap());
    }

    #[test]
    fn filter_presence_list_by_range_fills_absences() {
        let event = make_event(
            NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
            NaiveDate::from_ymd_opt(2024, 1, 2).unwrap(),
        );
        let list = create_presence_list(&[event]);
        let filtered = filter_presence_list_by_range(
            &list,
            NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
            NaiveDate::from_ymd_opt(2024, 1, 3).unwrap(),
        );
        assert_eq!(filtered.len(), 3);
        assert!(!filtered[2].presence);
    }

    #[test]
    fn absence_dates_excludes_exit_and_entry_days() {
        let absence = make_absence(
            NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
            NaiveDate::from_ymd_opt(2024, 1, 2).unwrap(),
        );
        let dates = absence_dates(&[absence]);
        assert!(dates.is_empty());

        let absence = make_absence(
            NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
            NaiveDate::from_ymd_opt(2024, 1, 3).unwrap(),
        );
        let dates = absence_dates(&[absence]);
        assert_eq!(dates.len(), 1);
        assert!(dates.contains(&NaiveDate::from_ymd_opt(2024, 1, 2).unwrap()));
    }

    #[test]
    fn apply_absences_to_presence_list_masks_days() {
        let event = make_event(
            NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
            NaiveDate::from_ymd_opt(2024, 1, 3).unwrap(),
        );
        let absence = make_absence(
            NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
            NaiveDate::from_ymd_opt(2024, 1, 3).unwrap(),
        );
        let presence_list = create_presence_list(&[event]);
        let masked = apply_absences_to_presence_list(&presence_list, &absence_dates(&[absence]));
        let day = masked
            .iter()
            .find(|presence| presence.date == NaiveDate::from_ymd_opt(2024, 1, 2).unwrap())
            .expect("day");
        assert!(!day.presence);
    }

    #[test]
    fn calculate_start_date_uses_entry_when_window_precedes() {
        let entry = NaiveDate::from_ymd_opt(2024, 1, 10).unwrap();
        let end = NaiveDate::from_ymd_opt(2024, 1, 12).unwrap();
        let start = calculate_start_date(entry, end, 10);
        assert_eq!(start, entry);
    }

    #[test]
    fn calculate_start_date_slides_window() {
        let entry = NaiveDate::from_ymd_opt(2024, 1, 1).unwrap();
        let end = NaiveDate::from_ymd_opt(2024, 1, 10).unwrap();
        let start = calculate_start_date(entry, end, 5);
        assert_eq!(start, NaiveDate::from_ymd_opt(2024, 1, 6).unwrap());
    }

    #[test]
    fn filter_presence_list_by_end_date_empty_returns_empty() {
        let end = NaiveDate::from_ymd_opt(2024, 1, 10).unwrap();
        let filtered = filter_presence_list_by_end_date(&[], end, 5);
        assert!(filtered.is_empty());
    }
}
