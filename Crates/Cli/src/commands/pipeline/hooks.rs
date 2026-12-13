//! What a command does around the write: the files and steps that travel with the skills in one confirmed run.

use crate::commands::list_edit::ListEdit;
use crate::output::{AgentRow, BridgeRow, SetupRow};
use crate::report::CliError;

/// The AGENTS.md that `init` writes into the new project, in the same confirmed run and backup run.
pub(in crate::commands) struct AgentsHook<'a> {
    /// What is planned for it, shown with the skills.
    pub(in crate::commands) planned: AgentRow,
    /// Where the text comes from, for the output.
    pub(in crate::commands) source: String,
    /// Writes it after the skills, into the run that kept what they replaced; the number is how many
    /// slots of that run the skills used.
    pub(in crate::commands) write:
        &'a dyn Fn(&skillmirror_core::backup::Run, usize) -> Option<AgentRow>,
}

/// What `init` sets up around the skills: the repository it makes before the first write, and the scaffold
/// that runs after the skills are in.
pub(in crate::commands) struct SetupHook<'a> {
    /// The steps, shown with the plan.
    pub(in crate::commands) planned: SetupRow,
    /// Runs the scaffold and says how it went; only called once skills were written.
    pub(in crate::commands) run: &'a dyn Fn(&SetupRow) -> SetupRow,
}

/// The skill list of the project, written in the same confirmed run and backup run as the skills: the names
/// `add` put into it, or the first list of a new project.
pub(in crate::commands) struct ListHook<'a> {
    pub(in crate::commands) edit: &'a ListEdit,
    /// `init` writes the list only when a skill was installed (a project that got nothing is taken back);
    /// `add` also writes it when every skill was there already, because the names are what changes.
    pub(in crate::commands) after_skills_only: bool,
}

/// What a command does around the write.
pub(in crate::commands) struct Hooks<'a> {
    /// Runs once, after the user agreed and before the first byte is written.
    pub(in crate::commands) before_write: &'a dyn Fn() -> Result<(), CliError>,
    /// Runs after a write that created or updated skill folders, with how many; what it returns is reported.
    pub(in crate::commands) after_write: &'a dyn Fn(usize) -> Vec<BridgeRow>,
    /// The AGENTS.md written along with the skills; only `init` has one.
    pub(in crate::commands) agents: Option<AgentsHook<'a>>,
    /// The repository and scaffold of a new project; only `init` has one.
    pub(in crate::commands) setup: Option<SetupHook<'a>>,
    /// The skill list; `add` in a project that has one, and `init`.
    pub(in crate::commands) list: Option<ListHook<'a>>,
}

impl Hooks<'_> {
    pub(in crate::commands) const NONE: Hooks<'static> = Hooks {
        before_write: &|| Ok(()),
        after_write: &|_| Vec::new(),
        agents: None,
        setup: None,
        list: None,
    };
}
