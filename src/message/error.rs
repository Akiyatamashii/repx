use std::io;

use thiserror::Error;

#[derive(Debug, Error)]
pub(crate) enum AppError {
    #[error("{message}")]
    Message { message: String },

    #[error("{message}: {source}")]
    Io {
        message: String,
        #[source]
        source: io::Error,
    },

    #[error("{message}: {source}")]
    Utf8 {
        message: String,
        #[source]
        source: std::string::FromUtf8Error,
    },
}

pub(crate) type Result<T> = std::result::Result<T, AppError>;

pub(crate) fn msg(message: impl Into<String>) -> AppError {
    AppError::Message {
        message: message.into(),
    }
}

pub(crate) fn io_err(message: impl Into<String>, source: io::Error) -> AppError {
    AppError::Io {
        message: message.into(),
        source,
    }
}

pub(crate) fn utf8_err(message: impl Into<String>, source: std::string::FromUtf8Error) -> AppError {
    AppError::Utf8 {
        message: message.into(),
        source,
    }
}
