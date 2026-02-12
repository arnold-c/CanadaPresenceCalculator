use std::fs;
use std::path::Path;

use chrono::{Duration, NaiveDate};

use crate::errors::Result;
use crate::models::{AbsenceEvent, Event};

/// Build a path under the default output directory.
pub fn outdir<P: AsRef<Path>>(paths: &[P]) -> String {
    let mut path = Path::new("out").to_path_buf();
    for part in paths {
        path.push(part);
    }
    path.to_string_lossy().to_string()
}

/// Ensure the output directory exists.
pub fn ensure_outdir(path: &str) -> Result<()> {
    fs::create_dir_all(path)?;
    Ok(())
}

/// Write time-in-Canada events to a CSV file.
pub fn create_time_in_canada_csv(events: &[Event], dir: &str) -> Result<()> {
    create_time_in_canada_csv_named(events, dir, "time-in-canada.csv")
}

/// Write time-in-Canada events to a named CSV file.
pub fn create_time_in_canada_csv_named(events: &[Event], dir: &str, filename: &str) -> Result<()> {
    ensure_outdir(dir)?;
    let file_path = Path::new(dir).join(filename);
    let mut writer = csv::Writer::from_path(file_path)?;

    writer.write_record([
        "start_datetime",
        "end_datetime",
        "total_days",
        "citizenship_eligible_days",
        "entry_port",
        "exit_port",
        "pr_status",
        "notes",
        "end_date_estimated",
    ])?;

    for event in events {
        // let total_days = event_total_days(event);
        // let eligible_days = event_eligible_days(total_days, event.pr_status);
        writer.write_record([
            event.start_datetime.to_rfc3339(),
            event.end_datetime.to_rfc3339(),
            event.total_days.to_string(),
            event.eligible_days.to_string(),
            event.entry_port.clone(),
            event.exit_port.clone(),
            format!("{:?}", event.pr_status),
            event.notes.clone(),
            event.end_date_estimated.to_string(),
        ])?;
    }

    writer.flush()?;
    Ok(())
}

/// Write absence events to a named CSV file.
pub fn create_absence_csv_named(
    absences: &[AbsenceEvent],
    dir: &str,
    filename: &str,
    pr_date: Option<NaiveDate>,
) -> Result<()> {
    ensure_outdir(dir)?;
    let file_path = Path::new(dir).join(filename);
    let mut writer = csv::Writer::from_path(file_path)?;

    writer.write_record([
        "start_datetime",
        "end_datetime",
        "absent_days",
        "destination",
        "reason",
    ])?;

    for absence in absences {
        let absent_days = absence_full_days(absence, pr_date);
        writer.write_record([
            absence.start_datetime.to_rfc3339(),
            absence.end_datetime.to_rfc3339(),
            absent_days.to_string(),
            absence.destination.clone(),
            absence.reason.clone(),
        ])?;
    }

    writer.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn temp_dir() -> String {
        let mut path = std::env::temp_dir();
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        path.push(format!("canada_presence_calculator_out_{nanos}"));
        path.to_string_lossy().to_string()
    }

    fn sample_event() -> Event {
        let offset = chrono::FixedOffset::east_opt(0).unwrap();
        let start = chrono::NaiveDate::from_ymd_opt(2024, 1, 1)
            .unwrap()
            .and_hms_opt(0, 0, 0)
            .unwrap();
        let end = chrono::NaiveDate::from_ymd_opt(2024, 1, 1)
            .unwrap()
            .and_hms_opt(0, 0, 0)
            .unwrap();
        Event {
            start_datetime: offset.from_local_datetime(&start).single().unwrap(),
            end_datetime: offset.from_local_datetime(&end).single().unwrap(),
            entry_port: "YYZ".to_string(),
            exit_port: "YVR".to_string(),
            total_days: 1,
            eligible_days: 1.0,
            pr_status: crate::models::PRStatus::PostPR,
            notes: String::new(),
            end_date_estimated: false,
        }
    }

    fn sample_absence() -> AbsenceEvent {
        let offset = chrono::FixedOffset::east_opt(0).unwrap();
        let start = chrono::NaiveDate::from_ymd_opt(2024, 1, 1)
            .unwrap()
            .and_hms_opt(0, 0, 0)
            .unwrap();
        let end = chrono::NaiveDate::from_ymd_opt(2024, 1, 2)
            .unwrap()
            .and_hms_opt(0, 0, 0)
            .unwrap();
        AbsenceEvent {
            start_datetime: offset.from_local_datetime(&start).single().unwrap(),
            end_datetime: offset.from_local_datetime(&end).single().unwrap(),
            destination: "United States".to_string(),
            reason: "work".to_string(),
        }
    }

    #[test]
    fn outdir_builds_subpath() {
        let path = outdir(&["reports", "daily.csv"]);
        assert!(path.contains("out"));
        assert!(path.contains("reports"));
    }

    #[test]
    fn ensure_outdir_creates_directory() {
        let dir = temp_dir();
        ensure_outdir(&dir).expect("create dir");
        assert!(Path::new(&dir).exists());
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn create_time_in_canada_csv_writes_file() {
        let dir = temp_dir();
        create_time_in_canada_csv(&[sample_event()], &dir).expect("write csv");
        let file_path = Path::new(&dir).join("time-in-canada.csv");
        let contents = fs::read_to_string(&file_path).expect("read csv");
        assert!(contents
            .lines()
            .next()
            .unwrap_or_default()
            .contains("start_datetime"));
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn create_absence_csv_writes_file() {
        let dir = temp_dir();
        create_absence_csv_named(&[sample_absence()], &dir, "absences.csv", None)
            .expect("write csv");
        let file_path = Path::new(&dir).join("absences.csv");
        let contents = fs::read_to_string(&file_path).expect("read csv");
        assert!(contents
            .lines()
            .next()
            .unwrap_or_default()
            .contains("destination"));
        fs::remove_dir_all(&dir).ok();
    }
}

fn absence_full_days(absence: &AbsenceEvent, pr_date: Option<NaiveDate>) -> i64 {
    let start_date = absence.start_datetime.date_naive();
    let end_date = absence.end_datetime.date_naive();
    if end_date <= start_date + Duration::days(1) {
        return 0;
    }

    let mut effective_start = start_date + Duration::days(1);
    let effective_end = end_date - Duration::days(1);

    if let Some(pr_date) = pr_date {
        if pr_date > effective_start {
            effective_start = pr_date;
        }
    }

    if effective_end < effective_start {
        0
    } else {
        (effective_end - effective_start).num_days() + 1
    }
}
