use chrono::{NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PRStatus {
    PrePR,
    PostPR,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Event {
    pub start_datetime: NaiveDateTime,
    pub end_datetime: NaiveDateTime,
    pub entry_port: String,
    pub exit_port: String,
    pub duration_days: f64,
    pub pr_status: PRStatus,
    pub notes: String,
    pub end_date_estimated: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DailyPresence {
    pub date: NaiveDate,
    pub presence: bool,
    pub pr_status: PRStatus,
}
