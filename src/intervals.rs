use chrono::{Duration, NaiveDate};

use crate::models::{AbsenceEvent, Event};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DateInterval {
    pub start: NaiveDate,
    pub end: NaiveDate,
}

impl DateInterval {
    pub fn days_inclusive(&self) -> i64 {
        (self.end - self.start).num_days() + 1
    }
}

pub fn merge_intervals(_intervals: &[DateInterval]) -> Vec<DateInterval> {
    if _intervals.is_empty() {
        return Vec::new();
    }

    let mut sorted = _intervals.to_vec();
    sorted.sort_by_key(|interval| interval.start);

    let mut merged: Vec<DateInterval> = Vec::new();
    for interval in sorted {
        if let Some(last) = merged.last_mut() {
            if interval.start <= last.end + Duration::days(1) {
                if interval.end > last.end {
                    last.end = interval.end;
                }
                continue;
            }
        }
        merged.push(interval);
    }

    merged
}

pub fn clip_interval(
    interval: DateInterval,
    window_start: NaiveDate,
    window_end: NaiveDate,
) -> Option<DateInterval> {
    if window_start > window_end {
        return None;
    }
    if interval.end < window_start || interval.start > window_end {
        return None;
    }
    Some(DateInterval {
        start: std::cmp::max(interval.start, window_start),
        end: std::cmp::min(interval.end, window_end),
    })
}

pub fn subtract_intervals(
    present_intervals: &[DateInterval],
    absence_intervals: &[DateInterval],
) -> Vec<DateInterval> {
    let merged_present = merge_intervals(present_intervals);
    let merged_absence = merge_intervals(absence_intervals);
    if merged_present.is_empty() {
        return Vec::new();
    }
    if merged_absence.is_empty() {
        return merged_present;
    }

    let mut result = Vec::new();
    for present in merged_present {
        let mut segments = vec![present];
        for absence in &merged_absence {
            let mut next_segments = Vec::new();
            for segment in segments {
                if absence.end < segment.start || absence.start > segment.end {
                    next_segments.push(segment);
                    continue;
                }

                if absence.start > segment.start {
                    next_segments.push(DateInterval {
                        start: segment.start,
                        end: absence.start - Duration::days(1),
                    });
                }
                if absence.end < segment.end {
                    next_segments.push(DateInterval {
                        start: absence.end + Duration::days(1),
                        end: segment.end,
                    });
                }
            }
            segments = next_segments;
            if segments.is_empty() {
                break;
            }
        }
        result.extend(segments);
    }

    merge_intervals(&result)
}

pub fn absence_full_day_intervals(absences: &[AbsenceEvent]) -> Vec<DateInterval> {
    let mut intervals = Vec::new();

    for absence in absences {
        let start_date = absence.start_datetime.date_naive();
        let end_date = absence.end_datetime.date_naive();
        if end_date <= start_date + Duration::days(1) {
            continue;
        }

        intervals.push(DateInterval {
            start: start_date + Duration::days(1),
            end: end_date - Duration::days(1),
        });
    }

    merge_intervals(&intervals)
}

pub fn clipped_event_intervals(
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

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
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
            pr_status: crate::models::PRStatus::PostPR,
            notes: String::new(),
            end_date_estimated: false,
        }
    }

    #[test]
    fn merge_intervals_merges_adjacent_ranges() {
        let merged = merge_intervals(&[
            DateInterval {
                start: d(2024, 1, 1),
                end: d(2024, 1, 3),
            },
            DateInterval {
                start: d(2024, 1, 4),
                end: d(2024, 1, 6),
            },
        ]);
        assert_eq!(
            merged,
            vec![DateInterval {
                start: d(2024, 1, 1),
                end: d(2024, 1, 6),
            }]
        );
    }

    #[test]
    fn clip_interval_trims_to_window() {
        let clipped = clip_interval(
            DateInterval {
                start: d(2024, 1, 1),
                end: d(2024, 1, 10),
            },
            d(2024, 1, 3),
            d(2024, 1, 5),
        )
        .expect("clipped");
        assert_eq!(
            clipped,
            DateInterval {
                start: d(2024, 1, 3),
                end: d(2024, 1, 5),
            }
        );
    }

    #[test]
    fn subtract_intervals_handles_middle_gap() {
        let present = vec![DateInterval {
            start: d(2024, 1, 1),
            end: d(2024, 1, 10),
        }];
        let absent = vec![DateInterval {
            start: d(2024, 1, 4),
            end: d(2024, 1, 6),
        }];
        let result = subtract_intervals(&present, &absent);
        assert_eq!(
            result,
            vec![
                DateInterval {
                    start: d(2024, 1, 1),
                    end: d(2024, 1, 3),
                },
                DateInterval {
                    start: d(2024, 1, 7),
                    end: d(2024, 1, 10),
                },
            ]
        );
    }

    #[test]
    fn absence_full_day_intervals_exclude_exit_and_entry_days() {
        let absences = vec![make_absence(d(2024, 1, 10), d(2024, 1, 13))];
        let intervals = absence_full_day_intervals(&absences);
        assert_eq!(
            intervals,
            vec![DateInterval {
                start: d(2024, 1, 11),
                end: d(2024, 1, 12),
            }]
        );
    }

    #[test]
    fn days_inclusive_counts_both_bounds() {
        let interval = DateInterval {
            start: d(2024, 1, 1),
            end: d(2024, 1, 1),
        };
        assert_eq!(interval.days_inclusive(), 1);
    }

    #[test]
    fn clipped_event_intervals_merges_after_clipping() {
        let events = vec![
            make_event(d(2024, 1, 1), d(2024, 1, 4)),
            make_event(d(2024, 1, 5), d(2024, 1, 9)),
        ];
        let clipped = clipped_event_intervals(&events, d(2024, 1, 3), d(2024, 1, 6));
        assert_eq!(
            clipped,
            vec![DateInterval {
                start: d(2024, 1, 3),
                end: d(2024, 1, 6),
            }]
        );
    }
}
