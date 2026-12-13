//! Backup entries about one file of a project: its AGENTS.md or its skill list. The entry's `skill` holds the
//! path of the file relative to the project, so `undo` finds it again.

use std::path::Path;

use super::BackupError;
use super::Subject;
use super::store::{Change, Entry, FILE_SLOT, Run};
use super::tree::move_file;
use crate::agents::FILE_NAME;

impl Run {
    /// Notes that the AGENTS.md is about to be created, so `undo` can remove it. Call before creating it.
    pub(crate) fn record_created_file(
        &self,
        index: usize,
        project: &Path,
    ) -> Result<(), BackupError> {
        self.record_created_at(index, project, Subject::Agents, Path::new(FILE_NAME))
    }

    /// Moves `old`, the AGENTS.md the run just replaced or removed, into the store.
    pub(crate) fn keep_file(
        &self,
        index: usize,
        project: &Path,
        change: Change,
        old: &Path,
    ) -> Result<Option<std::io::Error>, BackupError> {
        self.keep_of(
            index,
            project,
            Subject::Agents,
            Path::new(FILE_NAME),
            change,
            old,
        )
    }

    /// Notes that the file `rel` of the project is about to be created, so `undo` can remove it.
    pub(crate) fn record_created_at(
        &self,
        index: usize,
        project: &Path,
        subject: Subject,
        rel: &Path,
    ) -> Result<(), BackupError> {
        self.write_file_note(index, project, Change::Created, subject, rel)
    }

    /// Moves `old`, the file the run just replaced or removed, into the store.
    ///
    /// On `Err` nothing was stored and `old` is untouched. `Ok(Some(error))` means it is stored but `old`
    /// could not be removed afterwards (only possible across filesystems).
    pub(crate) fn keep_of(
        &self,
        index: usize,
        project: &Path,
        subject: Subject,
        rel: &Path,
        change: Change,
        old: &Path,
    ) -> Result<Option<std::io::Error>, BackupError> {
        self.write_file_note(index, project, change, subject, rel)?;
        let slot = self.dir.join(index.to_string());
        match move_file(old, &slot.join(FILE_SLOT)) {
            Ok(left) => Ok(left),
            Err(cause) => {
                drop(self.forget(index));
                Err(cause.into())
            }
        }
    }

    fn write_file_note(
        &self,
        index: usize,
        project: &Path,
        change: Change,
        subject: Subject,
        rel: &Path,
    ) -> Result<(), BackupError> {
        self.write_note(
            index,
            &Entry {
                kind: self.kind(),
                project: project.to_path_buf(),
                skill: rel.to_string_lossy().into_owned(),
                change,
                subject,
            },
        )
    }
}
