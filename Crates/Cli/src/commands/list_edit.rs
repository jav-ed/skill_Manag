//! The skill list as `add`, `init` and `remove` write it: worked out before anything is written, shown with
//! the plan, and written into the same backup run as the skills. The edit itself is Core's (`ops::ListEdit`),
//! shared with the terminal interface; this adds the row the output shows.

use std::path::Path;

use skillmirror_core::backup::Run;
use skillmirror_core::ops::{self, Selection, Workspace};

use crate::output::ListRow;
use crate::report::CliError;

/// What is to be written into the list of one project.
pub(in crate::commands) struct ListEdit {
    edit: ops::ListEdit,
    pub(in crate::commands) planned: ListRow,
}

impl ListEdit {
    fn of(edit: ops::ListEdit) -> Self {
        let planned = ListRow::planned(
            edit.rel().display().to_string(),
            edit.added.clone(),
            edit.removed.clone(),
        );
        Self { edit, planned }
    }

    /// The names `add` puts into the list of an existing project. `None` when the project has no list (it is
    /// not managed by one) or the list holds every name already.
    pub(in crate::commands) fn for_add(
        workspace: &Workspace,
        project: &Path,
        selection: &Selection,
    ) -> Result<Option<Self>, CliError> {
        let rel = workspace.settings.manifest_path();
        Ok(ops::ListEdit::for_add(project, &rel, selection)?.map(Self::of))
    }

    /// The name `remove` takes out of the list of `project`: the edit (none when the project has no list or its
    /// list does not name the skill) and whether the project has a list at all.
    pub(in crate::commands) fn for_remove(
        rel: &Path,
        project: &Path,
        name: &str,
    ) -> Result<(Option<Self>, bool), CliError> {
        let (edit, has_list) = ops::ListEdit::for_remove(project, rel, &[name.to_string()])?;
        let edit = edit.map(|edit| {
            let mut this = Self::of(edit);
            this.planned = this.planned.in_project(project.display().to_string());
            this
        });
        Ok((edit, has_list))
    }

    /// The first list of a new project: what was named on the command line (the mandatory skills come on
    /// their own and are not listed).
    pub(in crate::commands) fn for_init(
        workspace: &Workspace,
        project: &Path,
        selection: &Selection,
    ) -> Result<Self, CliError> {
        let rel = workspace.settings.manifest_path();
        let mut this = Self::of(ops::ListEdit::for_init(project, &rel, selection)?);
        if this.planned.added.is_empty() {
            this.planned
                .added
                .push("an empty list: the vault's mandatory skills come on their own".to_string());
        }
        Ok(this)
    }

    /// Writes the list into `run`, in the slot given, and says how it went.
    pub(in crate::commands) fn write(&self, run: &Run, slot: usize) -> ListRow {
        match self.edit.write(run, slot) {
            Ok(_) => self.planned.done(),
            Err(e) => self
                .planned
                .failed(skillmirror_core::describe(&e).replace('\n', "; ")),
        }
    }
}
