use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::errors::{PrCheckerError, Result};

/// Supported output formats.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OutputFormat {
    /// Human-friendly text output.
    Text,
    /// JSON output for machine consumption.
    Json,
}

/// Default output format is text.
impl Default for OutputFormat {
    fn default() -> Self {
        OutputFormat::Text
    }
}

/// Top-level configuration loaded from TOML.
#[derive(Clone, Debug, Deserialize)]
pub struct Config {
    /// Calendar source URLs.
    pub calendars: Calendars,
    /// General options with defaults.
    #[serde(default)]
    pub options: Options,
    /// PR eligibility configuration.
    #[serde(default)]
    pub pr: PrConfig,
    /// Citizenship eligibility configuration.
    #[serde(default)]
    pub citizenship: CitizenshipConfig,
    /// Output formatting configuration.
    #[serde(default)]
    pub outputs: OutputsConfig,
}

/// Calendar URLs used to load travel events.
#[derive(Clone, Debug, Deserialize)]
pub struct Calendars {
    /// Calendar URL for PR events.
    pub pr_url: String,
    /// Calendar URL for temporary visits.
    pub visit_url: String,
    /// Optional calendar URL for absences.
    #[serde(default)]
    pub absence_url: Option<String>,
}

/// Behavioral options that affect event parsing and filtering.
#[derive(Clone, Debug, Deserialize)]
pub struct Options {
    /// Allowed timezones for event parsing.
    #[serde(default = "default_timezones")]
    pub acceptable_timezones: Vec<String>,
    /// If true, include future events in calculations.
    #[serde(default)]
    pub planning_mode: bool,
    /// If true, reject events with unacceptable timezones.
    #[serde(default = "default_true")]
    pub timezone_strict: bool,
    /// If true, limit CSV to present day.
    #[serde(default)]
    pub filter_to_present: bool,
}

/// PR eligibility settings.
#[derive(Clone, Debug, Deserialize)]
pub struct PrConfig {
    /// Minimum required PR days.
    #[serde(default = "default_pr_min_required_days")]
    pub min_required_days: i64,
    /// Rolling window length in days.
    #[serde(default = "default_requirement_period_days")]
    pub requirement_period_days: i64,
}

/// Citizenship eligibility settings.
#[derive(Clone, Debug, Deserialize)]
pub struct CitizenshipConfig {
    /// Minimum required days in Canada.
    #[serde(default = "default_citizenship_min_required_days")]
    pub min_required_days: i64,
    /// Rolling window length in days.
    #[serde(default = "default_requirement_period_days")]
    pub requirement_period_days: i64,
    /// Max temporary resident days that count.
    #[serde(default = "default_max_temp_days")]
    pub max_temp_days: i64,
    /// Optional citizenship application date.
    pub application_date: Option<String>,
}

/// Output formatting and destination settings.
#[derive(Clone, Debug, Deserialize)]
pub struct OutputsConfig {
    /// Directory for CSV outputs.
    #[serde(default = "default_csv_dir")]
    pub csv_dir: String,
    /// Output format for console results.
    #[serde(default)]
    pub format: OutputFormat,
}

/// Default list of allowed timezones.
fn default_timezones() -> Vec<String> {
    vec![
        "America/New_York".to_string(),
        "America/Toronto".to_string(),
        "America/Vancouver".to_string(),
        "America/Edmonton".to_string(),
    ]
}

/// Default directory for CSV outputs.
fn default_csv_dir() -> String {
    "out".to_string()
}

/// Default value for strict timezone behavior.
fn default_true() -> bool {
    true
}

/// Default rolling window length in days.
fn default_requirement_period_days() -> i64 {
    5 * 365
}

/// Default minimum PR days required.
fn default_pr_min_required_days() -> i64 {
    730
}

/// Default minimum citizenship days required.
fn default_citizenship_min_required_days() -> i64 {
    1095
}

/// Default maximum temporary days that count.
fn default_max_temp_days() -> i64 {
    365
}

/// Defaults for options when not provided.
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

/// Defaults for PR settings when not provided.
impl Default for PrConfig {
    fn default() -> Self {
        PrConfig {
            min_required_days: default_pr_min_required_days(),
            requirement_period_days: default_requirement_period_days(),
        }
    }
}

/// Defaults for citizenship settings when not provided.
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

/// Defaults for outputs when not provided.
impl Default for OutputsConfig {
    fn default() -> Self {
        OutputsConfig {
            csv_dir: default_csv_dir(),
            format: OutputFormat::Text,
        }
    }
}

impl Config {
    /// Load config from a TOML file path.
    pub fn from_path(path: &Path) -> Result<Self> {
        let contents = std::fs::read_to_string(path)?;
        let config: Config =
            toml::from_str(&contents).map_err(|err| PrCheckerError::Config(err.to_string()))?;
        Ok(config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn write_temp_file(contents: &str) -> PathBuf {
        let mut path = std::env::temp_dir();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        path.push(format!("canada_presence_calculator_config_{nanos}.toml"));
        fs::write(&path, contents).expect("write temp config");
        path
    }

    #[test]
    fn options_defaults_are_set() {
        let options = Options::default();
        assert_eq!(options.acceptable_timezones.len(), 4);
        assert!(!options.planning_mode);
        assert!(options.timezone_strict);
        assert!(!options.filter_to_present);
    }

    #[test]
    fn pr_defaults_are_set() {
        let pr = PrConfig::default();
        assert_eq!(pr.min_required_days, 730);
        assert_eq!(pr.requirement_period_days, 5 * 365);
    }

    #[test]
    fn citizenship_defaults_are_set() {
        let citizen = CitizenshipConfig::default();
        assert_eq!(citizen.min_required_days, 1095);
        assert_eq!(citizen.requirement_period_days, 5 * 365);
        assert_eq!(citizen.max_temp_days, 365);
        assert!(citizen.application_date.is_none());
    }

    #[test]
    fn outputs_defaults_are_set() {
        let outputs = OutputsConfig::default();
        assert_eq!(outputs.csv_dir, "out");
        assert!(matches!(outputs.format, OutputFormat::Text));
    }

    #[test]
    fn from_path_reads_toml_and_applies_defaults() {
        let path = write_temp_file(
            r#"
[calendars]
pr_url = "https://example.com/pr.ics"
visit_url = "https://example.com/visit.ics"

[outputs]
format = "json"
"#,
        );
        let config = Config::from_path(&path).expect("config parsed");
        assert_eq!(config.calendars.pr_url, "https://example.com/pr.ics");
        assert_eq!(config.calendars.visit_url, "https://example.com/visit.ics");
        assert!(config.calendars.absence_url.is_none());
        assert!(matches!(config.outputs.format, OutputFormat::Json));
        assert_eq!(config.outputs.csv_dir, "out");
        assert!(config.citizenship.application_date.is_none());
        fs::remove_file(path).ok();
    }

    #[test]
    fn from_path_returns_config_error_on_invalid_toml() {
        let path = write_temp_file("invalid = [");
        let err = Config::from_path(&path).expect_err("expected parse error");
        match err {
            PrCheckerError::Config(_) => {}
            other => panic!("expected config error, got {other:?}"),
        }
        fs::remove_file(path).ok();
    }
}
