use thiserror::Error;

/// Application error types for the CLI.
#[derive(Error, Debug)]
pub enum PrCheckerError {
    /// Configuration-related errors.
    #[error("config error: {0}")]
    Config(String),
    /// HTTP request failures.
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),
    /// I/O failures.
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    /// CSV read/write failures.
    #[error("csv error: {0}")]
    Csv(#[from] csv::Error),
    /// Parse failures for calendar data.
    #[error("parse error: {0}")]
    Parse(String),
    /// Date parsing and validation failures.
    #[error("date error: {0}")]
    Date(String),
}

/// Convenience result type for PR checker operations.
pub type Result<T> = std::result::Result<T, PrCheckerError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_error_formats_message() {
        let err = PrCheckerError::Config("missing".to_string());
        assert_eq!(format!("{err}"), "config error: missing");
    }
}
