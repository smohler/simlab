//! Why a manifest was refused.

use std::fmt;
use std::path::PathBuf;

#[derive(Debug)]
pub enum Error {
    /// The file could not be read.
    Io { path: PathBuf, source: std::io::Error },
    /// Not valid TOML, or not the manifest's shape. `toml`'s message carries the line,
    /// the column and a snippet, so it is passed through rather than reworded.
    Parse(toml::de::Error),
    /// Well-formed TOML describing an impossible lab (an empty bench, a negative time).
    Invalid(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io { path, source } => write!(f, "{}: {source}", path.display()),
            Error::Parse(e) => write!(f, "{e}"),
            Error::Invalid(why) => write!(f, "{why}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io { source, .. } => Some(source),
            Error::Parse(e) => Some(e),
            Error::Invalid(_) => None,
        }
    }
}
