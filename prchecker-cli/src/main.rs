use chrono::TimeZone;
use clap::{Parser, Subcommand, ValueEnum};
use std::path::{Path, PathBuf};

use prchecker::config::{Config, OutputFormat};
use prchecker::eligibility::{
    check_citizenship_time_requirement, check_pr_time_requirement, citizenship_counted_intervals,
    get_pr_date,
};
use prchecker::errors::{PrCheckerError, Result};
use prchecker::events::{
    create_absence_events, create_time_in_canada_events, filter_absence_events_by_range,
    filter_events_by_range,
};
use prchecker::intervals::DateInterval;
use prchecker::models::PRStatus;
use prchecker::output::{
    create_absence_csv_named, create_time_in_canada_csv, create_time_in_canada_csv_named,
};

/// CLI arguments for the PR checker tool.
#[derive(Parser)]
#[command(name = "prchecker")]
#[command(about = "PR and citizenship time-in-Canada checker")]
struct Cli {
    /// Optional config file path.
    #[arg(long)]
    config: Option<PathBuf>,
    /// Optional output format override.
    #[arg(long, value_enum)]
    format: Option<FormatArg>,
    /// Subcommand to execute.
    #[command(subcommand)]
    command: Commands,
}

/// CLI output format choices.
#[derive(ValueEnum, Clone, Copy, Debug)]
enum FormatArg {
    /// Human-friendly text output.
    Text,
    /// JSON output for machine consumption.
    Json,
}

/// Convert CLI format to config output format.
impl From<FormatArg> for OutputFormat {
    fn from(value: FormatArg) -> Self {
        match value {
            FormatArg::Text => OutputFormat::Text,
            FormatArg::Json => OutputFormat::Json,
        }
    }
}

/// Subcommands supported by the CLI.
#[derive(Subcommand)]
enum Commands {
    /// Run PR and citizenship checks together.
    Run {
        /// Override planning mode from config.
        #[arg(long)]
        planning_mode: Option<bool>,
        /// Override citizenship application date.
        #[arg(long)]
        citizenship_application_date: Option<String>,
        /// Override PR minimum required days.
        #[arg(long)]
        pr_min_required_days: Option<i64>,
        /// Override PR requirement window size in days.
        #[arg(long)]
        pr_requirement_period_days: Option<i64>,
        /// Override citizenship minimum required days.
        #[arg(long)]
        citizen_min_required_days: Option<i64>,
        /// Override citizenship requirement window size in days.
        #[arg(long)]
        citizen_requirement_period_days: Option<i64>,
        /// Override max temporary resident days counted.
        #[arg(long)]
        max_temp_days: Option<i64>,
        /// Limit CSV generation to present day.
        #[arg(long)]
        filter_to_present: Option<bool>,
    },
    /// Run the PR eligibility check.
    PrCheck {
        /// Override planning mode from config.
        #[arg(long)]
        planning_mode: Option<bool>,
        /// Override minimum required days.
        #[arg(long)]
        min_required_days: Option<i64>,
        /// Override requirement window size in days.
        #[arg(long)]
        requirement_period_days: Option<i64>,
    },
    /// Run the citizenship eligibility check.
    CitizenshipCheck {
        /// Override citizenship application date.
        #[arg(long)]
        application_date: Option<String>,
        /// Override planning mode from config.
        #[arg(long)]
        planning_mode: Option<bool>,
        /// Override minimum required days.
        #[arg(long)]
        min_required_days: Option<i64>,
        /// Override requirement window size in days.
        #[arg(long)]
        requirement_period_days: Option<i64>,
        /// Override max temporary resident days counted.
        #[arg(long)]
        max_temp_days: Option<i64>,
    },
    /// Generate the time-in-Canada CSV export.
    Csv {
        /// Limit CSV generation to present day.
        #[arg(long)]
        filter_to_present: Option<bool>,
        /// Override output directory for CSV.
        #[arg(long)]
        out: Option<String>,
    },
}

/// Entry point for the CLI binary.
fn main() {
    if let Err(err) = run() {
        eprintln!("Error: {err}");
        std::process::exit(1);
    }
}

/// Parse CLI args, load config, and dispatch the command.
fn run() -> Result<()> {
    let cli = Cli::parse();
    let config_path = resolve_config_path(cli.config.as_deref())?;
    let mut config = Config::from_path(&config_path)?;
    if let Some(format) = cli.format {
        config.outputs.format = format.into();
    }

    match cli.command {
        Commands::Run {
            planning_mode,
            citizenship_application_date,
            pr_min_required_days,
            pr_requirement_period_days,
            citizen_min_required_days,
            citizen_requirement_period_days,
            max_temp_days,
            filter_to_present,
        } => run_all(
            &config,
            planning_mode,
            citizenship_application_date,
            pr_min_required_days,
            pr_requirement_period_days,
            citizen_min_required_days,
            citizen_requirement_period_days,
            max_temp_days,
            filter_to_present,
        ),
        Commands::PrCheck {
            planning_mode,
            min_required_days,
            requirement_period_days,
        } => run_pr_check(
            &config,
            planning_mode,
            min_required_days,
            requirement_period_days,
        ),
        Commands::CitizenshipCheck {
            application_date,
            planning_mode,
            min_required_days,
            requirement_period_days,
            max_temp_days,
        } => run_citizenship_check(
            &config,
            application_date,
            planning_mode,
            min_required_days,
            requirement_period_days,
            max_temp_days,
        ),
        Commands::Csv {
            filter_to_present,
            out,
        } => run_csv(&config, filter_to_present, out),
    }
}

/// Resolve the config path or return a config error.
fn resolve_config_path(path: Option<&Path>) -> Result<PathBuf> {
    if let Some(path) = path {
        return Ok(path.to_path_buf());
    }
    let default = PathBuf::from("prchecker.toml");
    if default.exists() {
        return Ok(default);
    }
    Err(PrCheckerError::Config(
        "No config file provided and prchecker.toml not found".to_string(),
    ))
}

/// Parse an ISO date string into a NaiveDate.
fn parse_date(value: &str) -> Result<chrono::NaiveDate> {
    chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map_err(|err| PrCheckerError::Date(err.to_string()))
}

/// Resolve application date from CLI/config, defaulting blank to today.
fn resolve_application_date(
    cli_date: Option<String>,
    config_date: Option<String>,
) -> Result<chrono::NaiveDate> {
    let value = cli_date.or(config_date).unwrap_or_default();
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(chrono::Local::now().date_naive());
    }
    parse_date(trimmed)
}

fn citizenship_effective_end_date_for_csv(
    application_date: chrono::NaiveDate,
    current_or_recent_end: chrono::NaiveDate,
    csv_planning_mode: bool,
) -> chrono::NaiveDate {
    let day_before_application = application_date - chrono::Duration::days(1);
    if csv_planning_mode {
        return day_before_application;
    }
    std::cmp::min(day_before_application, current_or_recent_end)
}

fn allocate_temp_eligible_days(interval_days: &[i64], max_temp_days: i64) -> Vec<f64> {
    let mut remaining = max_temp_days as f64;
    interval_days
        .iter()
        .map(|days| {
            if remaining <= 0.0 {
                return 0.0;
            }
            let weighted = *days as f64 * 0.5;
            let eligible = weighted.min(remaining);
            remaining -= eligible;
            eligible
        })
        .collect()
}

fn build_interval_events(
    intervals: &[DateInterval],
    pr_status: PRStatus,
    source_events: &[prchecker::models::Event],
    max_temp_days: Option<i64>,
) -> Vec<prchecker::models::Event> {
    if intervals.is_empty() {
        return Vec::new();
    }

    let interval_days: Vec<i64> = intervals.iter().map(DateInterval::days_inclusive).collect();
    let temp_eligible_days = if pr_status == PRStatus::PrePR {
        allocate_temp_eligible_days(&interval_days, max_temp_days.unwrap_or(0))
    } else {
        Vec::new()
    };

    intervals
        .iter()
        .enumerate()
        .map(|(index, interval)| {
            let source = source_events
                .iter()
                .find(|event| {
                    event.start_datetime.date_naive() <= interval.start
                        && interval.start <= event.end_datetime.date_naive()
                })
                .or_else(|| source_events.first());

            let offset = source
                .map(|event| *event.start_datetime.offset())
                .unwrap_or_else(|| chrono::FixedOffset::east_opt(0).unwrap());
            let start_naive = interval.start.and_hms_opt(0, 0, 0).unwrap();
            let end_naive = interval.end.and_hms_opt(23, 59, 59).unwrap();
            let start_datetime = offset.from_local_datetime(&start_naive).single().unwrap();
            let end_datetime = offset.from_local_datetime(&end_naive).single().unwrap();

            let total_days = interval_days[index];
            let eligible_days = if pr_status == PRStatus::PrePR {
                temp_eligible_days[index]
            } else {
                total_days as f64
            };

            prchecker::models::Event {
                start_datetime,
                end_datetime,
                total_days,
                eligible_days,
                pr_status,
                entry_port: source
                    .map(|event| event.entry_port.clone())
                    .unwrap_or_else(|| "N/A".to_string()),
                exit_port: source
                    .map(|event| event.exit_port.clone())
                    .unwrap_or_else(|| "N/A".to_string()),
                notes: source.map(|event| event.notes.clone()).unwrap_or_default(),
                end_date_estimated: false,
            }
        })
        .collect()
}

/// Run PR and citizenship checks with shared config.
fn run_all(
    config: &Config,
    planning_mode_override: Option<bool>,
    citizenship_application_date: Option<String>,
    pr_min_required_days: Option<i64>,
    pr_requirement_period_days: Option<i64>,
    citizen_min_required_days: Option<i64>,
    citizen_requirement_period_days: Option<i64>,
    max_temp_days: Option<i64>,
    filter_to_present: Option<bool>,
) -> Result<()> {
    let planning_mode = planning_mode_override.unwrap_or(config.options.planning_mode);
    let filter_to_present = filter_to_present.unwrap_or(true);
    let csv_planning_mode = if filter_to_present {
        false
    } else {
        planning_mode
    };

    let all_pr_events = create_time_in_canada_events(
        &config.calendars.pr_url,
        PRStatus::PostPR,
        &config.options.acceptable_timezones,
        false,
        config.options.timezone_strict,
    )?;

    let visit_events = create_time_in_canada_events(
        &config.calendars.visit_url,
        PRStatus::PrePR,
        &config.options.acceptable_timezones,
        false,
        config.options.timezone_strict,
    )?;

    let (absence_events, has_absence_calendar) = if let Some(url) = &config.calendars.absence_url {
        (
            create_absence_events(
                url,
                &config.options.acceptable_timezones,
                config.options.timezone_strict,
            )?,
            true,
        )
    } else {
        (Vec::new(), false)
    };

    let mut all_calendar_events = Vec::new();
    all_calendar_events.extend_from_slice(&all_pr_events);
    all_calendar_events.extend_from_slice(&visit_events);
    all_calendar_events.sort_by_key(|event| event.start_datetime);
    create_time_in_canada_csv_named(
        &all_calendar_events,
        &config.outputs.csv_dir,
        "time-in-canada-all.csv",
    )?;

    let pr_start_date = get_pr_date(&all_pr_events)?;
    if has_absence_calendar {
        create_absence_csv_named(
            &absence_events,
            &config.outputs.csv_dir,
            "absences-all.csv",
            Some(pr_start_date),
        )?;
    }

    let pr_min_required_days = pr_min_required_days.unwrap_or(config.pr.min_required_days);
    let pr_requirement_period_days =
        pr_requirement_period_days.unwrap_or(config.pr.requirement_period_days);
    let citizen_min_required_days =
        citizen_min_required_days.unwrap_or(config.citizenship.min_required_days);
    let citizen_requirement_period_days =
        citizen_requirement_period_days.unwrap_or(config.citizenship.requirement_period_days);
    let max_temp_days = max_temp_days.unwrap_or(config.citizenship.max_temp_days);

    let application_date = resolve_application_date(
        citizenship_application_date,
        config.citizenship.application_date.clone(),
    )?;

    let print_results = matches!(config.outputs.format, OutputFormat::Text);

    let mut alignment_events = Vec::new();
    alignment_events.extend_from_slice(&all_pr_events);
    alignment_events.extend_from_slice(&visit_events);

    let pr_output = check_pr_time_requirement(
        &all_pr_events,
        &absence_events,
        &alignment_events,
        pr_min_required_days,
        pr_requirement_period_days,
        planning_mode,
        print_results,
    )?;

    let pr_end_date = if csv_planning_mode {
        pr_output.last_event_end_date
    } else {
        let today = chrono::Local::now().date_naive();
        std::cmp::min(today, pr_output.last_event_end_date)
    };
    let pr_window_start = std::cmp::max(
        pr_start_date,
        pr_end_date - chrono::Duration::days(pr_requirement_period_days - 1),
    );
    let mut pr_rolling_events =
        filter_events_by_range(&all_pr_events, pr_window_start, pr_end_date);
    pr_rolling_events.sort_by_key(|event| event.start_datetime);
    create_time_in_canada_csv_named(
        &pr_rolling_events,
        &config.outputs.csv_dir,
        "time-in-canada-pr-rolling.csv",
    )?;

    if print_results {
        println!("{}", "=".repeat(60));
    }

    let citizen_output = check_citizenship_time_requirement(
        &all_pr_events,
        &visit_events,
        &absence_events,
        application_date,
        citizen_min_required_days,
        citizen_requirement_period_days,
        max_temp_days,
        planning_mode,
        print_results,
    )?;

    let counted = citizenship_counted_intervals(
        &all_pr_events,
        &visit_events,
        &absence_events,
        application_date,
        citizen_requirement_period_days,
        csv_planning_mode,
    )?;

    let mut citizen_events = build_interval_events(
        &counted.pr_present_intervals,
        PRStatus::PostPR,
        &all_pr_events,
        None,
    );
    citizen_events.extend_from_slice(&build_interval_events(
        &counted.temp_present_intervals,
        PRStatus::PrePR,
        &visit_events,
        Some(max_temp_days),
    ));
    citizen_events.sort_by_key(|event| event.start_datetime);
    create_time_in_canada_csv_named(
        &citizen_events,
        &config.outputs.csv_dir,
        "time-in-canada-citizenship-rolling.csv",
    )?;

    if has_absence_calendar {
        let citizen_window_start = counted.temp_window_start;
        let effective_end_date = counted.pr_window_end;
        let first_exit_date = all_calendar_events
            .iter()
            .map(|event| event.end_datetime.date_naive())
            .min()
            .unwrap_or(citizen_window_start);
        let absence_window_start = std::cmp::max(citizen_window_start, first_exit_date);
        let rolling_absences = filter_absence_events_by_range(
            &absence_events,
            absence_window_start,
            effective_end_date,
        );
        create_absence_csv_named(
            &rolling_absences,
            &config.outputs.csv_dir,
            "absences-citizenship-rolling.csv",
            Some(pr_start_date),
        )?;
    }

    if matches!(config.outputs.format, OutputFormat::Json) {
        let value = serde_json::json!({
            "pr_check": pr_output,
            "citizenship_check": citizen_output,
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&value).unwrap_or_default()
        );
    }

    Ok(())
}

/// Run the PR eligibility check command.
fn run_pr_check(
    config: &Config,
    planning_mode_override: Option<bool>,
    min_required_days: Option<i64>,
    requirement_period_days: Option<i64>,
) -> Result<()> {
    let planning_mode = planning_mode_override.unwrap_or(config.options.planning_mode);
    let min_required_days = min_required_days.unwrap_or(config.pr.min_required_days);
    let requirement_period_days =
        requirement_period_days.unwrap_or(config.pr.requirement_period_days);

    let all_pr_events = create_time_in_canada_events(
        &config.calendars.pr_url,
        PRStatus::PostPR,
        &config.options.acceptable_timezones,
        false,
        config.options.timezone_strict,
    )?;
    let visit_events = create_time_in_canada_events(
        &config.calendars.visit_url,
        PRStatus::PrePR,
        &config.options.acceptable_timezones,
        false,
        config.options.timezone_strict,
    )?;
    let absence_events = if let Some(url) = &config.calendars.absence_url {
        create_absence_events(
            url,
            &config.options.acceptable_timezones,
            config.options.timezone_strict,
        )?
    } else {
        Vec::new()
    };

    let print_results = matches!(config.outputs.format, OutputFormat::Text);
    let mut alignment_events = Vec::new();
    alignment_events.extend_from_slice(&all_pr_events);
    alignment_events.extend_from_slice(&visit_events);
    let output = check_pr_time_requirement(
        &all_pr_events,
        &absence_events,
        &alignment_events,
        min_required_days,
        requirement_period_days,
        planning_mode,
        print_results,
    )?;

    if matches!(config.outputs.format, OutputFormat::Json) {
        println!(
            "{}",
            serde_json::to_string_pretty(&output).unwrap_or_default()
        );
    }

    Ok(())
}

/// Run the citizenship eligibility check command.
fn run_citizenship_check(
    config: &Config,
    application_date: Option<String>,
    planning_mode_override: Option<bool>,
    min_required_days: Option<i64>,
    requirement_period_days: Option<i64>,
    max_temp_days: Option<i64>,
) -> Result<()> {
    let planning_mode = planning_mode_override.unwrap_or(config.options.planning_mode);
    let min_required_days = min_required_days.unwrap_or(config.citizenship.min_required_days);
    let requirement_period_days =
        requirement_period_days.unwrap_or(config.citizenship.requirement_period_days);
    let max_temp_days = max_temp_days.unwrap_or(config.citizenship.max_temp_days);

    let application_date = resolve_application_date(
        application_date,
        config.citizenship.application_date.clone(),
    )?;

    let all_pr_events = create_time_in_canada_events(
        &config.calendars.pr_url,
        PRStatus::PostPR,
        &config.options.acceptable_timezones,
        false,
        config.options.timezone_strict,
    )?;
    let visit_events = create_time_in_canada_events(
        &config.calendars.visit_url,
        PRStatus::PrePR,
        &config.options.acceptable_timezones,
        false,
        config.options.timezone_strict,
    )?;
    let absence_events = if let Some(url) = &config.calendars.absence_url {
        create_absence_events(
            url,
            &config.options.acceptable_timezones,
            config.options.timezone_strict,
        )?
    } else {
        Vec::new()
    };

    let print_results = matches!(config.outputs.format, OutputFormat::Text);
    let output = check_citizenship_time_requirement(
        &all_pr_events,
        &visit_events,
        &absence_events,
        application_date,
        min_required_days,
        requirement_period_days,
        max_temp_days,
        planning_mode,
        print_results,
    )?;

    if matches!(config.outputs.format, OutputFormat::Json) {
        println!(
            "{}",
            serde_json::to_string_pretty(&output).unwrap_or_default()
        );
    }

    Ok(())
}

/// Generate a time-in-Canada CSV export.
fn run_csv(config: &Config, filter_to_present: Option<bool>, out: Option<String>) -> Result<()> {
    let filter_to_present = filter_to_present.unwrap_or(true);
    let dir = out.unwrap_or_else(|| config.outputs.csv_dir.clone());

    let pr_events_present = create_time_in_canada_events(
        &config.calendars.pr_url,
        PRStatus::PostPR,
        &config.options.acceptable_timezones,
        filter_to_present,
        config.options.timezone_strict,
    )?;
    create_time_in_canada_csv(&pr_events_present, &dir)?;

    if let Some(url) = &config.calendars.absence_url {
        let absences = create_absence_events(
            url,
            &config.options.acceptable_timezones,
            config.options.timezone_strict,
        )?;
        let pr_date = get_pr_date(&pr_events_present).ok();
        create_absence_csv_named(&absences, &dir, "absences-all.csv", pr_date)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_file() -> PathBuf {
        let mut path = std::env::temp_dir();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        path.push(format!("prchecker_config_{nanos}.toml"));
        fs::write(&path, "").expect("write temp file");
        path
    }

    #[test]
    fn parse_date_accepts_iso_date() {
        let date = parse_date("2024-01-02").expect("date");
        assert_eq!(date, chrono::NaiveDate::from_ymd_opt(2024, 1, 2).unwrap());
    }

    #[test]
    fn parse_date_rejects_invalid() {
        let err = parse_date("2024-13-40").expect_err("expected error");
        match err {
            PrCheckerError::Date(message) => assert!(!message.is_empty()),
            other => panic!("unexpected error: {other:?}"),
        }
    }

    #[test]
    fn resolve_application_date_uses_today_when_missing() {
        let today = chrono::Local::now().date_naive();
        let resolved = resolve_application_date(None, None).expect("date");
        assert_eq!(resolved, today);
    }

    #[test]
    fn resolve_application_date_uses_today_when_blank() {
        let today = chrono::Local::now().date_naive();
        let resolved =
            resolve_application_date(Some("   ".to_string()), Some("".to_string())).expect("date");
        assert_eq!(resolved, today);
    }

    #[test]
    fn resolve_application_date_prefers_cli_date() {
        let resolved = resolve_application_date(
            Some("2024-03-04".to_string()),
            Some("2024-01-02".to_string()),
        )
        .expect("date");
        assert_eq!(
            resolved,
            chrono::NaiveDate::from_ymd_opt(2024, 3, 4).unwrap()
        );
    }

    #[test]
    fn resolve_config_path_uses_explicit_path() {
        let path = temp_file();
        let resolved = resolve_config_path(Some(&path)).expect("path resolved");
        assert_eq!(resolved, path);
        fs::remove_file(&path).ok();
    }

    #[test]
    fn resolve_config_path_errors_without_default() {
        let err = resolve_config_path(None).expect_err("expected error");
        match err {
            PrCheckerError::Config(message) => {
                assert!(message.contains("No config file provided"));
            }
            other => panic!("unexpected error: {other:?}"),
        }
    }

    #[test]
    fn citizenship_effective_end_date_for_csv_excludes_application_date() {
        let application_date = chrono::NaiveDate::from_ymd_opt(2026, 2, 11).unwrap();
        let current_or_recent_end = chrono::NaiveDate::from_ymd_opt(2026, 2, 11).unwrap();
        let effective_end_date =
            citizenship_effective_end_date_for_csv(application_date, current_or_recent_end, false);
        assert_eq!(
            effective_end_date,
            chrono::NaiveDate::from_ymd_opt(2026, 2, 10).unwrap()
        );
    }

    #[test]
    fn citizenship_effective_end_date_for_csv_respects_earlier_recent_end() {
        let application_date = chrono::NaiveDate::from_ymd_opt(2026, 2, 11).unwrap();
        let current_or_recent_end = chrono::NaiveDate::from_ymd_opt(2026, 2, 8).unwrap();
        let effective_end_date =
            citizenship_effective_end_date_for_csv(application_date, current_or_recent_end, false);
        assert_eq!(
            effective_end_date,
            chrono::NaiveDate::from_ymd_opt(2026, 2, 8).unwrap()
        );
    }

    #[test]
    fn allocate_temp_eligible_days_caps_weighted_total() {
        let eligible = allocate_temp_eligible_days(&[3, 3], 2);
        assert_eq!(eligible, vec![1.5, 0.5]);
    }

    #[test]
    fn build_interval_events_uses_counted_day_bounds() {
        let offset = chrono::FixedOffset::east_opt(0).unwrap();
        let source_start = chrono::NaiveDate::from_ymd_opt(2021, 2, 12)
            .unwrap()
            .and_hms_opt(8, 0, 0)
            .unwrap();
        let source_end = chrono::NaiveDate::from_ymd_opt(2024, 4, 4)
            .unwrap()
            .and_hms_opt(20, 0, 0)
            .unwrap();
        let source = vec![prchecker::models::Event {
            start_datetime: offset.from_local_datetime(&source_start).single().unwrap(),
            end_datetime: offset.from_local_datetime(&source_end).single().unwrap(),
            entry_port: "YYZ".to_string(),
            exit_port: "YVR".to_string(),
            total_days: 1,
            eligible_days: 1.0,
            pr_status: PRStatus::PrePR,
            notes: String::new(),
            end_date_estimated: false,
        }];
        let intervals = vec![prchecker::intervals::DateInterval {
            start: chrono::NaiveDate::from_ymd_opt(2021, 2, 12).unwrap(),
            end: chrono::NaiveDate::from_ymd_opt(2021, 2, 13).unwrap(),
        }];

        let events = build_interval_events(&intervals, PRStatus::PrePR, &source, Some(365));
        assert_eq!(events.len(), 1);
        assert_eq!(
            events[0].start_datetime,
            offset
                .from_local_datetime(
                    &chrono::NaiveDate::from_ymd_opt(2021, 2, 12)
                        .unwrap()
                        .and_hms_opt(0, 0, 0)
                        .unwrap(),
                )
                .single()
                .unwrap()
        );
        assert_eq!(
            events[0].end_datetime,
            offset
                .from_local_datetime(
                    &chrono::NaiveDate::from_ymd_opt(2021, 2, 13)
                        .unwrap()
                        .and_hms_opt(23, 59, 59)
                        .unwrap(),
                )
                .single()
                .unwrap()
        );
    }
}
