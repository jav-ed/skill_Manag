//! The arguments of `install`.

use std::path::PathBuf;

use clap::Args;

use super::InstallFlags;

#[derive(Debug, Args)]
pub(crate) struct CheckArgs {
    /// The project to check (default: the current directory)
    #[arg(long, value_name = "DIR")]
    pub(crate) project: Option<PathBuf>,
    /// Print one JSON document instead of text
    #[arg(long)]
    pub(crate) json: bool,
}

#[derive(Debug, Args)]
pub(crate) struct InstallArgs {
    /// The project to install into (default: the current directory)
    #[arg(long, value_name = "DIR")]
    pub(crate) project: Option<PathBuf>,
    #[command(flatten)]
    pub(crate) flags: InstallFlags,
}

#[derive(Debug, Args)]
pub(crate) struct RefreshArgs {
    /// The project to install into (default: the current directory)
    #[arg(long, value_name = "DIR")]
    pub(crate) project: Option<PathBuf>,
    #[command(flatten)]
    pub(crate) flags: InstallFlags,
}
