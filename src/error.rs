use thiserror::Error;

#[derive(Debug, Error)]
pub enum PiiError {
    #[error("invalid language profile: {0}")]
    InvalidProfile(String),
    #[error("nlp engine error: {0}")]
    NlpEngine(String),
    #[error("recognizer error: {0}")]
    Recognizer(String),
    #[error("anonymizer error: {0}")]
    Anonymizer(String),
}

pub type PiiResult<T> = Result<T, PiiError>;
