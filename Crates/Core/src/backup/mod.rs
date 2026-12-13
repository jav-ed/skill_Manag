//! Backups of what a run replaced or removed, and `undo`.

mod clock;
mod error;
mod file_entry;
mod pathjson;
mod store;
mod subject;
mod tree;
mod undo;
mod undo_file;
mod undo_vault;
mod vault_entry;

pub use clock::{describe as describe_run, now_utc};
pub use error::{BackupError, UndoError};
pub use store::{
    Backups, Change, Entry, Finished, KEEP_RUNS, LoadedEntry, LoadedRun, Run, RunKind,
};
pub use subject::Subject;
pub use undo::{Filter, Restored, UndoReport, Undone, undo};

#[cfg(test)]
mod apply_tests;
#[cfg(test)]
mod file_entry_tests;
#[cfg(test)]
mod remove_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod undo_tests;
