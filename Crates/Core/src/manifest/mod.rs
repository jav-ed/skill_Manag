//! The file that lists the skills a project needs. It lies at `manifest_path` of the vault config, is tracked
//! by the project's git, and is written only by this tool. A project that has it is managed by it: its skills
//! are installed from the vault, not tracked. A project without it is not managed by a list yet.

mod error;
mod io;
mod model;

pub use error::ManifestError;
pub use io::{Saved, load, load_with_text, path_in, read_raw, save, save_in_run};
pub use model::Manifest;

#[cfg(test)]
mod backup_tests;
#[cfg(test)]
mod tests;
