//! Error plumbing shared by the engine: a "what to do next" hint and the top-level error.

use crate::agents::AgentsError;
use crate::apply::ApplyError;
use crate::backup::BackupError;
use crate::config::ConfigError;
use crate::manifest::ManifestError;
use crate::ops::{
    AuthorError, LocalError, MandatoryError, ProjectError, PromoteError, RemoveError, ScopeError,
    SelectError, VaultInitError,
};
use crate::plan::PlanError;
use crate::scan::ScanError;
use crate::vault::VaultError;

/// An optional second line telling the user what to do about an error. Front ends print it under the message.
pub trait Hint {
    fn hint(&self) -> Option<String>;
}

/// Every failure the engine can report. Each variant keeps its module's own error type.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Config(#[from] ConfigError),
    #[error(transparent)]
    Vault(#[from] VaultError),
    #[error(transparent)]
    Scan(#[from] ScanError),
    #[error(transparent)]
    Plan(#[from] PlanError),
    #[error(transparent)]
    Apply(#[from] ApplyError),
    #[error(transparent)]
    Backup(#[from] BackupError),
    #[error(transparent)]
    Remove(#[from] RemoveError),
    #[error(transparent)]
    Project(#[from] ProjectError),
    #[error(transparent)]
    Select(#[from] SelectError),
    #[error(transparent)]
    Scope(#[from] ScopeError),
    #[error(transparent)]
    Author(#[from] AuthorError),
    #[error(transparent)]
    VaultInit(#[from] VaultInitError),
    #[error(transparent)]
    Mandatory(#[from] MandatoryError),
    #[error(transparent)]
    Agents(#[from] AgentsError),
    #[error(transparent)]
    Local(#[from] LocalError),
    #[error(transparent)]
    Promote(#[from] PromoteError),
    #[error(transparent)]
    Manifest(#[from] ManifestError),
}

impl Hint for Error {
    fn hint(&self) -> Option<String> {
        match self {
            Self::Config(e) => e.hint(),
            Self::Vault(e) => e.hint(),
            Self::Scan(e) => e.hint(),
            Self::Plan(e) => e.hint(),
            Self::Apply(e) => e.hint(),
            Self::Backup(e) => e.hint(),
            Self::Remove(e) => e.hint(),
            Self::Project(e) => e.hint(),
            Self::Select(e) => e.hint(),
            Self::Scope(e) => e.hint(),
            Self::Author(e) => e.hint(),
            Self::VaultInit(e) => e.hint(),
            Self::Mandatory(e) => e.hint(),
            Self::Agents(e) => e.hint(),
            Self::Local(e) => e.hint(),
            Self::Promote(e) => e.hint(),
            Self::Manifest(e) => e.hint(),
        }
    }
}

/// The message and, when the error has one, its hint on a second line.
pub fn describe<E: std::fmt::Display + Hint>(error: &E) -> String {
    match error.hint() {
        Some(hint) => format!("{error}\n{hint}"),
        None => error.to_string(),
    }
}

pub type Result<T> = std::result::Result<T, Error>;
