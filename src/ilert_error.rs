//! The error type.

use std::error::Error;
use std::fmt;

use crate::ilert::redact_key;

/// The result type of this crate.
pub type ILertResult<T> = Result<T, ILertError>;

/// An error creating the client (for example with an invalid `caller_agent`), building or
/// sending a request, or parsing a JSON response. `from_str` methods return it for unknown values.
#[derive(Debug)]
pub struct ILertError {
    pub message: String,
}

impl ILertError {
    pub fn new(message: &str) -> ILertError {
        ILertError {
            message: message.to_string(),
        }
    }

    /// reqwest's message ends with the URL, which can end with an integration key: it is redacted.
    pub(crate) fn from_request(err: reqwest::Error) -> ILertError {
        let url = err.url().map(|url| redact_key(url.as_str()));
        let message = err.without_url().to_string();
        match url {
            Some(url) => ILertError::new(format!("{message} for url ({url})").as_str()),
            None => ILertError::new(message.as_str()),
        }
    }
}

impl fmt::Display for ILertError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl Error for ILertError {
    fn description(&self) -> &str {
        &self.message
    }
}
