//! Failures while reading or writing the file that lists a project's skills.

use std::path::PathBuf;

use crate::Hint;
use crate::apply::ApplyError;
use crate::backup::BackupError;

#[derive(Debug, thiserror::Error)]
pub enum ManifestError {
    #[error("invalid skill list {path}: {message}")]
    Invalid { path: PathBuf, message: String },
    #[error("{project} has no skill list at {path}")]
    Missing { project: PathBuf, path: PathBuf },
    #[error("{path} is a link, and the skill list is not read or written through a link")]
    Link { path: PathBuf },
    #[error(
        "{name:?} is a local skill of this project (listed under `local`): the vault's copy is not installed over it"
    )]
    IsLocal { name: String },
    #[error("{path} changed after the plan was made, so the plan is not written over it")]
    Changed { path: PathBuf },
    #[error("{path} is not a file")]
    NotAFile { path: PathBuf },
    #[error("{0}")]
    Apply(#[from] ApplyError),
    #[error("{0}")]
    Backup(#[from] BackupError),
    #[error("{0}")]
    Io(#[from] std::io::Error),
}

impl Hint for ManifestError {
    fn hint(&self) -> Option<String> {
        match self {
            Self::Invalid { .. } => Some(
                "fix the file by hand: it holds the keys profiles, groups, skills, local (lists of names)"
                    .to_string(),
            ),
            Self::Missing { .. } => Some(
                "`skillmirror add <skill>` or `skillmirror init` writes the list, or write the file by hand"
                    .to_string(),
            ),
            Self::IsLocal { .. } => Some(
                "take the name out of `local` in the list first, or name another skill".to_string(),
            ),
            Self::Changed { .. } => Some("run the command again: it reads the file as it is now".to_string()),
            Self::Link { .. } => Some("replace the link with the real file or folder".to_string()),
            _ => None,
        }
    }
}
