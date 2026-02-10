use std::collections::{HashMap, HashSet};

use chrono::{Duration, NaiveDate};

use crate::events::find_current_or_most_recent_end_date;
use crate::models::{DailyPresence, Event, PRStatus};

pub fn create_presence_list(events: &[Event]) -> Vec<DailyPresence> {
    let mut presence_list = Vec::new();

    for event in events {
        let start_date = event.start_datetime.date();
        let end_date = event.end_datetime.date();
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

    let present_dates: HashMap<NaiveDate, DailyPresence> =
        filtered.into_iter().map(|presence| (presence.date, presence)).collect();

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
