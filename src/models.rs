use chrono::{DateTime, FixedOffset, NaiveDate};
use serde::{Deserialize, Serialize};

/// Permanent resident status for an event.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PRStatus {
    /// Temporary resident or pre-PR status.
    PrePR,
    /// Permanent resident status.
    PostPR,
}

/// Normalized travel event record.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Event {
    /// Event start datetime.
    pub start_datetime: DateTime<FixedOffset>,
    /// Event end datetime.
    pub end_datetime: DateTime<FixedOffset>,
    /// Entry port description.
    pub entry_port: String,
    /// Exit port description.
    pub exit_port: String,
    /// Duration in days
    pub total_days: i64,
    /// Duration in days eligible for citizenship (weighted for PrePR).
    pub eligible_days: f64,
    /// PR status during the event.
    pub pr_status: PRStatus,
    /// Event notes from calendar.
    pub notes: String,
    /// Whether the end date is estimated.
    pub end_date_estimated: bool,
}

/// Recorded absence from Canada.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AbsenceEvent {
    /// Exit datetime from Canada.
    pub start_datetime: DateTime<FixedOffset>,
    /// Re-entry datetime to Canada.
    pub end_datetime: DateTime<FixedOffset>,
    /// Destination country or location.
    pub destination: String,
    /// Reason for the absence.
    pub reason: String,
}

/// Daily presence record for eligibility calculations.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DailyPresence {
    /// Calendar date.
    pub date: NaiveDate,
    /// Whether present in Canada on that date.
    pub presence: bool,
    /// PR status for the date.
    pub pr_status: PRStatus,
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn pr_status_serializes_to_snake_case() {
        let status = PRStatus::PrePR;
        let json = serde_json::to_string(&status).expect("serialize");
        assert_eq!(json, "\"pre_p_r\"");
    }

    #[test]
    fn event_serializes_with_fields() {
        let offset = FixedOffset::east_opt(0).unwrap();
        let start = NaiveDate::from_ymd_opt(2024, 1, 1)
            .unwrap()
            .and_hms_opt(0, 0, 0)
            .unwrap();
        let end = NaiveDate::from_ymd_opt(2024, 1, 2)
            .unwrap()
            .and_hms_opt(0, 0, 0)
            .unwrap();
        let event = Event {
            start_datetime: offset.from_local_datetime(&start).single().unwrap(),
            end_datetime: offset.from_local_datetime(&end).single().unwrap(),
            entry_port: "YYZ".to_string(),
            exit_port: "YVR".to_string(),
            total_days: 2,
            eligible_days: 2.0,
            pr_status: PRStatus::PostPR,
            notes: "note".to_string(),
            end_date_estimated: false,
        };
        let json = serde_json::to_string(&event).expect("serialize");
        assert!(json.contains("entry_port"));
        assert!(json.contains("total_days"));
        assert!(json.contains("eligible_days"));
    }
}
