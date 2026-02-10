use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::errors::{PrCheckerError, Result};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OutputFormat {
    Text,
    Json,
}

impl Default for OutputFormat {
    fn default() -> Self {
        OutputFormat::Text
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Config {
    pub calendars: Calendars,
    #[serde(default)]
    pub options: Options,
    #[serde(default)]
    pub pr: PrConfig,
    #[serde(default)]
    pub citizenship: CitizenshipConfig,
    #[serde(default)]
    pub outputs: OutputsConfig,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Calendars {
    pub pr_url: String,
    pub visit_url: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Options {
    #[serde(default = "default_timezones")]
    pub acceptable_timezones: Vec<String>,
    #[serde(default)]
    pub planning_mode: bool,
    #[serde(default = "default_true")]
    pub timezone_strict: bool,
    #[serde(default)]
    pub filter_to_present: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub struct PrConfig {
    #[serde(default = "default_pr_min_required_days")]
    pub min_required_days: i64,
    #[serde(default = "default_requirement_period_days")]
    pub requirement_period_days: i64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CitizenshipConfig {
    #[serde(default = "default_citizenship_min_required_days")]
    pub min_required_days: i64,
    #[serde(default = "default_requirement_period_days")]
    pub requirement_period_days: i64,
    #[serde(default = "default_max_temp_days")]
    pub max_temp_days: i64,
    pub application_date: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct OutputsConfig {
    #[serde(default = "default_csv_dir")]
    pub csv_dir: String,
    #[serde(default)]
    pub format: OutputFormat,
}

fn default_timezones() -> Vec<String> {
    vec![
        "America/New_York".to_string(),
        "America/Toronto".to_string(),
        "America/Vancouver".to_string(),
        "America/Edmonton".to_string(),
    ]
}

fn default_csv_dir() -> String {
    "out".to_string()
}

fn default_true() -> bool {
    true
}

fn default_requirement_period_days() -> i64 {
    5 * 365
}

fn default_pr_min_required_days() -> i64 {
    730
}

fn default_citizenship_min_required_days() -> i64 {
    1095
}

fn default_max_temp_days() -> i64 {
    365
}

impl Default for Options {
    fn default() -> Self {
        Options {
            acceptable_timezones: default_timezones(),
            planning_mode: false,
            timezone_strict: true,
            filter_to_present: false,
        }
    }
}

impl Default for PrConfig {
    fn default() -> Self {
        PrConfig {
            min_required_days: default_pr_min_required_days(),
            requirement_period_days: default_requirement_period_days(),
        }
    }
}

impl Default for CitizenshipConfig {
    fn default() -> Self {
        CitizenshipConfig {
            min_required_days: default_citizenship_min_required_days(),
            requirement_period_days: default_requirement_period_days(),
            max_temp_days: default_max_temp_days(),
            application_date: None,
        }
    }
}

impl Default for OutputsConfig {
    fn default() -> Self {
        OutputsConfig {
            csv_dir: default_csv_dir(),
            format: OutputFormat::Text,
        }
    }
}

impl Config {
    pub fn from_path(path: &Path) -> Result<Self> {
        let contents = std::fs::read_to_string(path)?;
        let config: Config = toml::from_str(&contents)
            .map_err(|err| PrCheckerError::Config(err.to_string()))?;
        Ok(config)
    }
}
