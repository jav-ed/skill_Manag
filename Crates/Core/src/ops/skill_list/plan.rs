//! A change to the skill list of one project, worked out before anything is written, so a front end can
//! show it with the plan of the skills and write it into the same backup run afterwards.

use std::path::{Path, PathBuf};

use super::edit::{Added, Removed, add_to_list, remove_from_list};
use crate::backup::Run;
use crate::manifest::{self, Manifest, ManifestError, Saved};
use crate::ops::Selection;

/// What is to be written into the list of one project.
#[derive(Debug, Clone)]
pub struct ListEdit {
    project: PathBuf,
    rel: PathBuf,
    next: Manifest,
    /// The text of the file when the edit was worked out: the write refuses a file that is not this any more.
    before: Option<String>,
    /// One line per name that goes in, such as `skill seo`. Empty for the first list of a project that named
    /// nothing: the vault's mandatory skills come on their own and are not listed.
    pub added: Vec<String>,
    /// One line per name that goes out.
    pub removed: Vec<String>,
}

impl ListEdit {
    /// The names `add` puts into the list of an existing project. `None` when the project has no list (it is
    /// not managed by one) or the list holds every name already.
    pub fn for_add(
        project: &Path,
        rel: &Path,
        selection: &Selection,
    ) -> Result<Option<Self>, ManifestError> {
        let Some((list, text)) = manifest::load_with_text(project, rel)? else {
            return Ok(None);
        };
        let before = Some(text);
        let (next, added) = add_to_list(&list, selection)?;
        if added.is_empty() {
            return Ok(None);
        }
        Self::new(project, rel, next, before, lines_of(&added), Vec::new()).map(Some)
    }

    /// The first list of a new project: the names that were given (the mandatory skills come on their own and
    /// are not listed).
    pub fn for_init(
        project: &Path,
        rel: &Path,
        selection: &Selection,
    ) -> Result<Self, ManifestError> {
        let next = Manifest {
            skills: selection.skills.clone(),
            groups: selection.groups.clone(),
            profiles: selection.profiles.clone(),
            ..Manifest::default()
        };
        let added = Added {
            skills: next.skills.clone(),
            groups: next.groups.clone(),
            profiles: next.profiles.clone(),
        };
        // A new project has no list yet: a file that appears before the write is not overwritten.
        Self::new(project, rel, next, None, lines_of(&added), Vec::new())
    }

    /// The names `remove` takes out of the list of `project`: the edit (none when the project has no list or
    /// its list names none of them) and whether the project has a list at all. A skill that the list does not
    /// name may still be asked for by a group, a profile or the mandatory skills.
    pub fn for_remove(
        project: &Path,
        rel: &Path,
        names: &[String],
    ) -> Result<(Option<Self>, bool), ManifestError> {
        let Some((list, text)) = manifest::load_with_text(project, rel)? else {
            return Ok((None, false));
        };
        let before = Some(text);
        let mut next = list;
        let mut removed = Vec::new();
        for name in names {
            let (after, how) = remove_from_list(&next, name);
            match how {
                Removed::NotListed => continue,
                Removed::FromSkills => removed.push(format!("skill {name}")),
                Removed::FromLocal => removed.push(format!("local skill {name}")),
            }
            next = after;
        }
        if removed.is_empty() {
            return Ok((None, true));
        }
        Ok((
            Some(Self::new(project, rel, next, before, Vec::new(), removed)?),
            true,
        ))
    }

    fn new(
        project: &Path,
        rel: &Path,
        next: Manifest,
        before: Option<String>,
        added: Vec<String>,
        removed: Vec<String>,
    ) -> Result<Self, ManifestError> {
        next.validate().map_err(|message| ManifestError::Invalid {
            path: manifest::path_in(project, rel),
            message,
        })?;
        Ok(Self {
            project: project.to_path_buf(),
            rel: rel.to_path_buf(),
            next,
            before,
            added,
            removed,
        })
    }

    pub fn project(&self) -> &Path {
        &self.project
    }

    /// The list file, relative to the project.
    pub fn rel(&self) -> &Path {
        &self.rel
    }

    /// Writes the list into `run`, in the slot given. What the file was is kept there, so `undo` brings it back.
    pub fn write(&self, run: &Run, slot: usize) -> Result<Saved, ManifestError> {
        if manifest::read_raw(&self.project, &self.rel)? != self.before {
            return Err(ManifestError::Changed {
                path: manifest::path_in(&self.project, &self.rel),
            });
        }
        manifest::save_in_run(&self.project, &self.rel, &self.next, run, slot)
    }
}

fn lines_of(added: &Added) -> Vec<String> {
    let line = |kind: &str, names: &[String]| {
        names
            .iter()
            .map(move |n| format!("{kind} {n}"))
            .collect::<Vec<_>>()
    };
    let mut out = line("skill", &added.skills);
    out.extend(line("group", &added.groups));
    out.extend(line("profile", &added.profiles));
    out
}
