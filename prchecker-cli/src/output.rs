use std::fs;
use std::path::Path;

use crate::errors::Result;
use crate::models::Event;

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
    ensure_outdir(dir)?;
    let file_path = Path::new(dir).join("time-in-canada.csv");
    let mut writer = csv::Writer::from_path(file_path)?;

    writer.write_record([
        "start_datetime",
        "end_datetime",
        "entry_port",
        "exit_port",
        "duration_days",
        "pr_status",
        "notes",
        "end_date_estimated",
    ])?;

    for event in events {
        writer.write_record([
            event.start_datetime.to_string(),
            event.end_datetime.to_string(),
            event.entry_port.clone(),
            event.exit_port.clone(),
            event.duration_days.to_string(),
            format!("{:?}", event.pr_status),
            event.notes.clone(),
            event.end_date_estimated.to_string(),
        ])?;
    }

    writer.flush()?;
    Ok(())
}
