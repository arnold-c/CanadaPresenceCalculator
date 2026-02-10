use chrono::{NaiveDate, NaiveDateTime};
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
    pub start_datetime: NaiveDateTime,
    /// Event end datetime.
    pub end_datetime: NaiveDateTime,
    /// Entry port description.
    pub entry_port: String,
    /// Exit port description.
    pub exit_port: String,
    /// Duration in days (weighted for PrePR).
    pub duration_days: f64,
    /// PR status during the event.
    pub pr_status: PRStatus,
    /// Event notes from calendar.
    pub notes: String,
    /// Whether the end date is estimated.
    pub end_date_estimated: bool,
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
