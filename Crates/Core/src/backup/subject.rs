//! What a backup entry is about: a skill folder, one file of a project, or a skill folder of the vault.

use serde::{Deserialize, Serialize};

/// What an entry is about.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Subject {
    /// A skill folder, saved as a tree. Notes written before AGENTS.md existed have no subject: this.
    #[default]
    Skill,
    /// The project's AGENTS.md, saved as one file; the entry's `skill` holds its file name.
    Agents,
    /// The file that lists a project's skills, saved as one file; the entry's `skill` holds its path relative
    /// to the project.
    Manifest,
    /// A skill folder of the vault, saved as a tree. The entry's `project` is the vault folder the skill
    /// lies in (its group), so the skill is `project/skill`.
    VaultSkill,
}

impl Subject {
    // Serde calls the `skip_serializing_if` function with a reference, whatever the type is.
    #[allow(clippy::trivially_copy_pass_by_ref)]
    pub(super) fn is_skill(&self) -> bool {
        *self == Self::Skill
    }
}
