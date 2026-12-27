//! The error type of the library.

use std::fmt;

/// An error while reading or writing a document. Its text names the place and the problem,
/// e.g. `info.title: XML cannot contain the character '\0'`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    /// The path of a field, or `XML` for the file, with the line if it is known.
    place: String,
    reason: String,
}

impl Error {
    pub(crate) fn new(place: impl Into<String>, reason: impl Into<String>) -> Self {
        let (place, reason) = (place.into(), reason.into());
        Self { place, reason }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.place, self.reason)
    }
}

impl std::error::Error for Error {}
