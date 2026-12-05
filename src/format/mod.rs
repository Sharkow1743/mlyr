pub mod inline_text;
#[cfg(feature = "convert")]
pub(crate) mod normalize;
#[cfg(feature = "qiml")]
pub mod qiml;
pub mod timestamp;

#[cfg(feature = "qiml")]
pub use qiml::MlyrQiml;
pub use timestamp::SignedTimestamp;

use crate::validation::ValidationError;

#[derive(Debug, thiserror::Error)]
pub enum FormatError {
    #[error("Validation error: {0}")]
    Validation(#[from] ValidationError),

    #[error("Invalid timestamp '{input}': {reason}")]
    InvalidTimestamp { input: String, reason: &'static str },

    #[error("Invalid inline synced text: {reason}")]
    InvalidInlineText { reason: String },

    #[error("Failed to parse MLYR QIML: {0}")]
    QimlDeserialize(String),

    #[error("Failed to serialize MLYR QIML: {0}")]
    QimlSerialize(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

#[cfg(feature = "qiml")]
impl From<::qiml::Error> for FormatError {
    fn from(err: ::qiml::Error) -> Self {
        FormatError::QimlDeserialize(err.to_string())
    }
}
