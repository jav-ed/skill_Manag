//! Shared start-up of the commands that read the vault and scan the root.

use skillmirror_core::config::{Dirs, EnvOverrides, Flags, Settings};
use skillmirror_core::events::Event;
use skillmirror_core::manifest;
use skillmirror_core::ops::{self, Located, Scope, ScopeError, Selection, Workspace, resolve};
use skillmirror_core::scan::{ScanIssue, ScanReport, project_report};
use skillmirror_tui::Launch;

use crate::args::{Cli, ScopeArgs};
use crate::output::{self, Origin, ScanLine};
use crate::report::CliError;

pub(super) fn flags(cli: &Cli) -> Flags {
    Flags {
        vault: cli.vault.clone(),
        root: cli.root.clone(),
    }
}

/// Settings from flags, environment and files. Legacy variables and a legacy-only config are hard errors.
pub(super) fn load_settings(cli: &Cli) -> Result<Settings, CliError> {
    Ok(Settings::load(
        &flags(cli),
        &EnvOverrides::from_env()?,
        &Dirs::from_env()?,
    )?)
}

/// What the interactive interface needs, including a way to load the settings again after the setup
/// wizard changed them.
pub(super) fn launch(cli: &Cli) -> Result<Launch, CliError> {
    let dirs = Dirs::from_env()?;
    let env = EnvOverrides::from_env()?;
    let flags = flags(cli);
    let settings = Settings::load(&flags, &env, &dirs)?;
    let reload_dirs = dirs.clone();
    Ok(Launch {
        settings,
        dirs,
        cwd: std::env::current_dir()?,
        reload: Box::new(move || Settings::load(&flags, &env, &reload_dirs)),
    })
}

/// An opened vault and a finished scan.
pub(super) struct Context {
    pub(super) workspace: Workspace,
    pub(super) report: ScanReport,
}

/// Opens the vault and scans the root. A person at a terminal sees a live line while it runs, unless
/// `quiet` (the command prints JSON).
pub(super) fn open(cli: &Cli, quiet: bool) -> Result<Context, CliError> {
    open_for(cli, quiet, None)
}

/// Like `open`, but a named project is looked at alone: the root is not scanned, so it need not exist.
/// That is how a machine whose root differs from the one in the vault config (g12) still works inside a repo.
pub(super) fn open_for(
    cli: &Cli,
    quiet: bool,
    project: Option<&std::path::Path>,
) -> Result<Context, CliError> {
    let workspace = Workspace::open(load_settings(cli)?)?;
    if let Some(project) = project {
        let project = std::path::absolute(project)?;
        ops::check_existing(&project)?;
        let list = manifest::path_in(&project, &workspace.settings.manifest_path());
        let report = project_report(&project, list.exists())
            .ok_or(ScopeError::ProjectNotFound { path: project })?;
        return Ok(Context { workspace, report });
    }
    let line = ScanLine::start(quiet);
    let scanned = workspace.scan(&|event| line.hear(&event));
    line.clear();
    let report = scanned?;
    warn_unreadable(&report.issues);
    Ok(Context { workspace, report })
}

/// Tells the user what the scan found that needs a hand: unreadable folders, odd names, leftovers. It never hides them.
pub(super) fn warn_unreadable(issues: &[ScanIssue]) {
    const SHOWN: usize = 3;
    if issues.is_empty() {
        return;
    }
    output::warn_line(&format!("{} problems found while scanning:", issues.len()));
    for issue in issues.iter().take(SHOWN) {
        output::warn_line(&format!("  {}: {}", issue.path.display(), issue.message));
    }
    if issues.len() > SHOWN {
        output::warn_line(&format!("  and {} more", issues.len() - SHOWN));
    }
}

/// Scans the configured root with the live line, for the commands that do not open a whole workspace.
pub(super) fn scan_root(settings: &Settings, quiet: bool) -> Result<ScanReport, CliError> {
    let line = ScanLine::start(quiet);
    let scanned = skillmirror_core::scan::scan_with_progress(
        &settings.root()?.value,
        &settings.scan_options(),
        &|counts| {
            line.hear(&Event::ScanProgress {
                directories: counts.directories,
                projects: counts.projects,
            });
        },
    );
    line.clear();
    Ok(scanned?)
}

/// What the command line limits a command to. Names, folders and profiles must exist in the vault; a
/// project is checked against the scan later, where the scan is at hand.
pub(super) fn scope_of(workspace: &Workspace, args: &ScopeArgs) -> Result<Scope, CliError> {
    let selection = Selection {
        skills: args.skills.clone(),
        groups: args.groups.clone(),
        profiles: args.profiles.clone(),
    };
    let skills = if selection.is_empty() {
        None
    } else {
        Some(resolve(
            &workspace.vault,
            workspace.settings.config(),
            &selection,
        )?)
    };
    let project = args
        .project
        .as_deref()
        .map(std::path::absolute)
        .transpose()?;
    Ok(Scope { skills, project })
}

/// The project a command about local changes works on: the one named with `--project`, else the one
/// around the current folder (or the only one below it).
pub(super) fn local_project(
    workspace: &Workspace,
    named: Option<&std::path::Path>,
) -> Result<(std::path::PathBuf, Origin), CliError> {
    if let Some(dir) = named {
        let project = ops::project_at(&std::path::absolute(dir)?)?;
        return Ok((project, Origin::Named));
    }
    let here = std::env::current_dir()?;
    match ops::locate(&here, &workspace.settings.scan_options())? {
        Located::One { root, found } => Ok((root, found.into())),
        Located::Several(projects) => Err(CliError::usage(
            format!(
                "{} projects are below {}: {}",
                projects.len(),
                here.display(),
                projects
                    .iter()
                    .map(|p| p.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            "pass --project DIR to pick one, or start in it",
        )),
    }
}
