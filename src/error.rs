use thiserror::Error;

pub type Result<T> = std::result::Result<T, SudoBotError>;

#[derive(Debug, Error)]
pub enum SudoBotError {
    #[error("invalid token: must start with sbot_")]
    InvalidToken,
    #[error("api {status}: {error}")]
    Api { status: u16, error: String },
    #[error(transparent)]
    Http(#[from] reqwest::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
    Message(String),
}
