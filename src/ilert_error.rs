//! The error type.

use std::error::Error;
use std::fmt;

/// The result type of this crate.
pub type ILertResult<T> = Result<T, ILertError>;

/// An error building or sending a request, or parsing a JSON response.
#[derive(Debug)]
pub struct ILertError {
    /// Description of the error.
    pub message: String,
}

impl ILertError {
    /// An error with this message.
    pub fn new(message: &str) -> ILertError {
        ILertError {
            message: message.to_string(),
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
