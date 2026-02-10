use thiserror::Error;

#[derive(Error, Debug)]
pub enum PrCheckerError {
    #[error("config error: {0}")]
    Config(String),
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("csv error: {0}")]
    Csv(#[from] csv::Error),
    #[error("parse error: {0}")]
    Parse(String),
    #[error("date error: {0}")]
    Date(String),
}

pub type Result<T> = std::result::Result<T, PrCheckerError>;
