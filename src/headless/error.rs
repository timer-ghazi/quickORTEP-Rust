//! Error type of the headless mode, carrying the exit-status class.

use std::fmt;

/// An error of `quickortep render` / `quickortep info`.
///
/// `Usage` (exit status 2): the arguments are malformed, contradict each
/// other, or do not fit the input (atom or frame out of range, `--mode` on a
/// file without frequencies, ...). `Failure` (exit status 1): an input cannot
/// be read or parsed, an output cannot be written, or rendering failed.
#[derive(Debug, Clone, PartialEq)]
pub enum HeadlessError {
    Usage(String),
    Failure(String),
}

impl HeadlessError {
    pub fn usage(msg: impl Into<String>) -> Self {
        HeadlessError::Usage(msg.into())
    }

    pub fn failure(msg: impl Into<String>) -> Self {
        HeadlessError::Failure(msg.into())
    }

    pub fn exit_code(&self) -> i32 {
        match self {
            HeadlessError::Usage(_) => 2,
            HeadlessError::Failure(_) => 1,
        }
    }

    pub fn message(&self) -> &str {
        match self {
            HeadlessError::Usage(m) | HeadlessError::Failure(m) => m,
        }
    }
}

impl fmt::Display for HeadlessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for HeadlessError {}
