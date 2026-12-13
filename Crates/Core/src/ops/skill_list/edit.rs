//! Changing a project's skill list: what `add` and `remove` write into it.

use crate::manifest::{Manifest, ManifestError};
use crate::ops::Selection;

/// The names an `add` put into the list, that is, the ones it did not hold yet.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Added {
    pub skills: Vec<String>,
    pub groups: Vec<String>,
    pub profiles: Vec<String>,
}

impl Added {
    pub fn is_empty(&self) -> bool {
        self.skills.is_empty() && self.groups.is_empty() && self.profiles.is_empty()
    }
}

/// `manifest` with the skills, groups and profiles of `selection` added. A name the list holds already stays
/// where it is, so adding twice changes nothing. A skill that the list keeps as `local` is refused: the vault's
/// copy would replace the project's own.
pub fn add_to_list(
    manifest: &Manifest,
    selection: &Selection,
) -> Result<(Manifest, Added), ManifestError> {
    if let Some(name) = selection.skills.iter().find(|n| manifest.local.contains(n)) {
        return Err(ManifestError::IsLocal { name: name.clone() });
    }
    let mut next = manifest.clone();
    let added = Added {
        skills: append(&mut next.skills, &selection.skills),
        groups: append(&mut next.groups, &selection.groups),
        profiles: append(&mut next.profiles, &selection.profiles),
    };
    Ok((next, added))
}

/// Pushes the names the list does not hold, once each, and returns them.
fn append(list: &mut Vec<String>, names: &[String]) -> Vec<String> {
    let mut added = Vec::new();
    for name in names {
        if !list.contains(name) {
            list.push(name.clone());
            added.push(name.clone());
        }
    }
    added
}

/// Where a removed skill name was listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Removed {
    /// It was in `skills`.
    FromSkills,
    /// It was in `local`: the project's own skill is gone, so the name goes too.
    FromLocal,
    /// The list did not name it (it may still be wanted through a group, a profile or the mandatory skills).
    NotListed,
}

/// `manifest` without the skill `name`.
pub fn remove_from_list(manifest: &Manifest, name: &str) -> (Manifest, Removed) {
    let mut next = manifest.clone();
    let from = |list: &mut Vec<String>| {
        let before = list.len();
        list.retain(|n| n != name);
        list.len() != before
    };
    let how = if from(&mut next.skills) {
        Removed::FromSkills
    } else if from(&mut next.local) {
        Removed::FromLocal
    } else {
        Removed::NotListed
    };
    (next, how)
}
