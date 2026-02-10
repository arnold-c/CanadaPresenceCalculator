use clap::{Parser, Subcommand, ValueEnum};
use std::path::{Path, PathBuf};

use prchecker::config::{Config, OutputFormat};
use prchecker::eligibility::{check_citizenship_time_requirement, check_pr_time_requirement};
use prchecker::errors::{PrCheckerError, Result};
use prchecker::events::create_time_in_canada_events;
use prchecker::models::PRStatus;
use prchecker::output::create_time_in_canada_csv;

#[derive(Parser)]
#[command(name = "prchecker")]
#[command(about = "PR and citizenship time-in-Canada checker")]
struct Cli {
    #[arg(long)]
    config: Option<PathBuf>,
    #[arg(long, value_enum)]
    format: Option<FormatArg>,
    #[command(subcommand)]
    command: Commands,
}

#[derive(ValueEnum, Clone, Copy, Debug)]
enum FormatArg {
    Text,
    Json,
}

impl From<FormatArg> for OutputFormat {
    fn from(value: FormatArg) -> Self {
        match value {
            FormatArg::Text => OutputFormat::Text,
            FormatArg::Json => OutputFormat::Json,
        }
    }
}

#[derive(Subcommand)]
enum Commands {
    Run {
        #[arg(long)]
        planning_mode: Option<bool>,
        #[arg(long)]
        citizenship_application_date: Option<String>,
        #[arg(long)]
        pr_min_required_days: Option<i64>,
        #[arg(long)]
        pr_requirement_period_days: Option<i64>,
        #[arg(long)]
        citizen_min_required_days: Option<i64>,
        #[arg(long)]
        citizen_requirement_period_days: Option<i64>,
        #[arg(long)]
        max_temp_days: Option<i64>,
        #[arg(long)]
        filter_to_present: Option<bool>,
    },
    PrCheck {
        #[arg(long)]
        planning_mode: Option<bool>,
        #[arg(long)]
        min_required_days: Option<i64>,
        #[arg(long)]
        requirement_period_days: Option<i64>,
    },
    CitizenshipCheck {
        #[arg(long)]
        application_date: Option<String>,
        #[arg(long)]
        planning_mode: Option<bool>,
        #[arg(long)]
        min_required_days: Option<i64>,
        #[arg(long)]
        requirement_period_days: Option<i64>,
        #[arg(long)]
        max_temp_days: Option<i64>,
    },
    Csv {
        #[arg(long)]
        filter_to_present: Option<bool>,
        #[arg(long)]
        out: Option<String>,
    },
}

fn main() {
    if let Err(err) = run() {
        eprintln!("Error: {err}");
        std::process::exit(1);
    }
}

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

fn parse_date(value: &str) -> Result<chrono::NaiveDate> {
    chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map_err(|err| PrCheckerError::Date(err.to_string()))
}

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

    let pr_events_present = create_time_in_canada_events(
        &config.calendars.pr_url,
        PRStatus::PrePR,
        // "post_pr",
        &config.options.acceptable_timezones,
        filter_to_present,
        config.options.timezone_strict,
    )?;
    create_time_in_canada_csv(&pr_events_present, &config.outputs.csv_dir)?;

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

    let pr_min_required_days = pr_min_required_days.unwrap_or(config.pr.min_required_days);
    let pr_requirement_period_days =
        pr_requirement_period_days.unwrap_or(config.pr.requirement_period_days);
    let citizen_min_required_days =
        citizen_min_required_days.unwrap_or(config.citizenship.min_required_days);
    let citizen_requirement_period_days =
        citizen_requirement_period_days.unwrap_or(config.citizenship.requirement_period_days);
    let max_temp_days = max_temp_days.unwrap_or(config.citizenship.max_temp_days);

    let application_date = citizenship_application_date
        .or_else(|| config.citizenship.application_date.clone())
        .ok_or_else(|| {
            PrCheckerError::Config("Citizenship application date is required".to_string())
        })?;
    let application_date = parse_date(&application_date)?;

    let print_results = matches!(config.outputs.format, OutputFormat::Text);

    let pr_output = check_pr_time_requirement(
        &all_pr_events,
        pr_min_required_days,
        pr_requirement_period_days,
        planning_mode,
        print_results,
    )?;

    if print_results {
        println!("{}", "=".repeat(60));
    }

    let citizen_output = check_citizenship_time_requirement(
        &all_pr_events,
        &visit_events,
        application_date,
        citizen_min_required_days,
        citizen_requirement_period_days,
        max_temp_days,
        planning_mode,
        print_results,
    )?;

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

    let print_results = matches!(config.outputs.format, OutputFormat::Text);
    let output = check_pr_time_requirement(
        &all_pr_events,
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

    let application_date = application_date
        .or_else(|| config.citizenship.application_date.clone())
        .ok_or_else(|| {
            PrCheckerError::Config("Citizenship application date is required".to_string())
        })?;
    let application_date = parse_date(&application_date)?;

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

    let print_results = matches!(config.outputs.format, OutputFormat::Text);
    let output = check_citizenship_time_requirement(
        &all_pr_events,
        &visit_events,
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
    Ok(())
}
