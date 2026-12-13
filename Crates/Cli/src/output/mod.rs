//! The only place that writes to the terminal. Colour is decided by `anstream`: off for pipes and `NO_COLOR`.
#![allow(clippy::print_stdout, clippy::print_stderr)]

#[macro_use]
mod macros;
mod agents;
mod authoring;
mod backup;
mod bridge;
mod config;
mod human;
mod inspect;
mod json;
mod list;
mod lossy;
mod progress;
mod setup;
mod style;
mod view;
mod voice;

use std::io::{BufRead, IsTerminal, Write};

pub(crate) use agents::json::{
    AgentsRunJson, AgentsStatusJson, StatusCounts as AgentsStatusCounts,
};
pub(crate) use agents::seed::{AgentsSeedJson, render_agents_seed};
pub(crate) use agents::{
    AgentRow, Tense as AgentsTense, render_agents_line, render_agents_plan, render_agents_status,
    render_diffs,
};
pub(crate) use authoring::author::{
    AuthoredJson, Pointer, VaultInitJson, render_authored, render_vault_init,
};
pub(crate) use authoring::promote::{PromoteJson, render_promote_plan, render_promoted};
pub(crate) use backup::{
    HistoryJson, HistoryRow, UndoJson, UndoRow, UndoStatus, render_history, render_undo,
};
pub(crate) use bridge::{BridgeJson, BridgeRow, BridgeStatus, render_bridge_notes, render_bridges};
pub(crate) use config::{ConfigJson, MandatoryJson, render_config, render_mandatory};
pub(crate) use human::{
    render_installed, render_remove, render_rows, render_summary, render_vault,
};
pub(crate) use inspect::changes::{ChangesJson, Origin, render_changes};
pub(crate) use inspect::diff::{DiffJson, render_diff};
pub(crate) use inspect::doctor::{DoctorJson, render_doctor};
pub(crate) use inspect::info::{InfoJson, render_info};
pub(crate) use inspect::list_check::{ListCheckJson, render_list_check};
pub(crate) use inspect::status::{ProjectRow, StatusJson, StatusSummary, render_status};
pub(crate) use json::{ListJson, RemoveJson, RunJson, VaultJson};
pub(crate) use list::{ListRow, render_list};
pub(crate) use progress::ScanLine;
pub(crate) use setup::{SetupRow, render_setup};
pub(crate) use view::{InstalledRow, RemoveRow, RemoveStatus, Row, SkillRow, Summary, Tense};

/// Prints text to stdout.
pub(crate) fn print(text: &str) {
    anstream::print!("{text}");
}

/// Prints one line to stdout.
pub(crate) fn line(text: &str) {
    anstream::println!("{text}");
}

/// Prints text to stderr.
pub(crate) fn eprint(text: &str) {
    anstream::eprint!("{text}");
}

pub(crate) fn error_line(text: &str) {
    anstream::eprintln!(
        "{}error:{} {text}",
        style::ERROR.render(),
        style::ERROR.render_reset()
    );
}

pub(crate) fn hint_line(text: &str) {
    anstream::eprintln!(
        "{}hint:{} {text}",
        style::MUTED.render(),
        style::MUTED.render_reset()
    );
}

pub(crate) fn warn_line(text: &str) {
    anstream::eprintln!(
        "{}warning:{} {text}",
        style::WARNING.render(),
        style::WARNING.render_reset()
    );
}

/// Whether a person can answer a prompt.
pub(crate) fn can_prompt() -> bool {
    std::io::stdin().is_terminal()
}

/// Asks a yes or no question on stderr and reads the answer from stdin. Anything but `y` or `yes` is no.
pub(crate) fn confirm(question: &str) -> std::io::Result<bool> {
    anstream::eprint!("{question} [y/N] ");
    std::io::stderr().flush()?;
    let mut answer = String::new();
    std::io::stdin().lock().read_line(&mut answer)?;
    Ok(matches!(
        answer.trim().to_ascii_lowercase().as_str(),
        "y" | "yes"
    ))
}
