//! What can go wrong for the apps.

use std::fmt;

#[derive(Debug, PartialEq, Eq, uniffi::Error)]
#[uniffi(flat_error)]
pub enum ParchisteError {
    /// The parameters break a design rule; the message lists every reason.
    Build(String),
    /// The saved match cannot be read.
    Save(String),
}

impl fmt::Display for ParchisteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Build(msg) | Self::Save(msg) => f.write_str(msg),
        }
    }
}
