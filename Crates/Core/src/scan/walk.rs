//! Parallel walk of the scan root that finds every `.agents/skills` directory.

use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};

use ignore::{WalkBuilder, WalkState};

use super::prune::ScanFilter;
use super::{ScanError, ScanIssue, ScanOptions};

pub(super) const AGENTS_DIR: &str = ".agents";
pub(super) const SKILLS_DIR: &str = "skills";

/// One `.agents/skills` directory and the project that owns it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillsDir {
    /// The parent of `.agents`.
    pub project: PathBuf,
    /// The `.agents/skills` directory itself.
    pub dir: PathBuf,
    /// Whether it exists. A project found by its skill list alone (a fresh clone) has none yet: `install` makes it.
    pub present: bool,
}

/// Result of one scan: the skills directories in walk order, plus everything that could not be read.
#[derive(Debug, Default)]
pub struct ScanReport {
    pub skills_dirs: Vec<SkillsDir>,
    pub issues: Vec<ScanIssue>,
}

/// A scan tells how far it has come once per this many directories.
const PROGRESS_STEP: usize = 256;

/// How far a scan has come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScanCounts {
    /// Folders looked at so far.
    pub directories: usize,
    /// `.agents/skills` directories found so far.
    pub projects: usize,
}

/// What the walker threads share to count and report.
struct Progress<'a> {
    directories: AtomicUsize,
    projects: AtomicUsize,
    report: &'a (dyn Fn(ScanCounts) + Sync),
}

impl Progress<'_> {
    fn directory(&self) {
        let seen = self.directories.fetch_add(1, Ordering::Relaxed) + 1;
        if seen.is_multiple_of(PROGRESS_STEP) {
            (self.report)(ScanCounts {
                directories: seen,
                projects: self.projects.load(Ordering::Relaxed),
            });
        }
    }
}

enum Found {
    Dir(SkillsDir),
    Issue(ScanIssue),
}

/// Walks `root` in parallel. Symlinks are never followed, noise and excluded directories are never entered,
/// and descent stops at the first `.agents/skills`. The result is sorted so it does not depend on thread timing.
pub fn scan(root: &Path, options: &ScanOptions) -> Result<ScanReport, ScanError> {
    scan_with_progress(root, options, &|_| ())
}

/// Like [`scan`], and `progress` hears from the walker threads (so it must be quick and thread safe) every
/// 256 folders.
pub fn scan_with_progress(
    root: &Path,
    options: &ScanOptions,
    progress: &(dyn Fn(ScanCounts) + Sync),
) -> Result<ScanReport, ScanError> {
    let meta = match fs_err::metadata(root) {
        Ok(meta) => meta,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(ScanError::RootMissing {
                path: root.to_path_buf(),
            });
        }
        Err(e) => return Err(e.into()),
    };
    if !meta.is_dir() {
        return Err(ScanError::RootNotADirectory {
            path: root.to_path_buf(),
        });
    }

    // Walk the real directory, so `..` and symlinks in the given root cannot disagree with `exclude_paths`.
    let root = fs_err::canonicalize(root)?;
    let root = root.as_path();
    let filter = Arc::new(ScanFilter::new(root, options)?);
    let (tx, rx) = mpsc::channel::<Found>();
    let prune = Arc::clone(&filter);
    let lists = Arc::clone(&filter);
    let progress = Progress {
        directories: AtomicUsize::new(0),
        projects: AtomicUsize::new(0),
        report: progress,
    };
    let progress = &progress;

    WalkBuilder::new(root)
        .standard_filters(false)
        .hidden(false)
        .follow_links(false)
        .filter_entry(move |entry| {
            let is_dir = entry.file_type().is_some_and(|t| t.is_dir());
            entry.depth() == 0 || !is_dir || !prune.skips(entry.path(), entry.file_name())
        })
        .build_parallel()
        .run(|| {
            let tx = tx.clone();
            let lists = Arc::clone(&lists);
            Box::new(move |result| visit(result, &tx, (root, &lists), progress))
        });
    drop(tx);

    let mut report = ScanReport::default();
    for found in rx {
        match found {
            Found::Dir(dir) => report.skills_dirs.push(dir),
            Found::Issue(issue) => report.issues.push(issue),
        }
    }
    // A project can be found twice, by its skills and by its list: the entry that has the folder wins.
    report
        .skills_dirs
        .sort_by(|a, b| a.dir.cmp(&b.dir).then(b.present.cmp(&a.present)));
    report
        .skills_dirs
        .dedup_by(|later, first| later.dir == first.dir);
    report.issues.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(report)
}

fn visit(
    result: Result<ignore::DirEntry, ignore::Error>,
    tx: &mpsc::Sender<Found>,
    (root, filter): (&Path, &ScanFilter),
    progress: &Progress<'_>,
) -> WalkState {
    // A failed send means the receiver is gone, so there is nobody left to scan for.
    let send = |found: Found| {
        if tx.send(found).is_ok() {
            WalkState::Continue
        } else {
            WalkState::Quit
        }
    };
    let entry = match result {
        Ok(entry) => entry,
        Err(error) => {
            // An error without a path is about the walk itself, so the scan root is the place to look.
            let path = error_path(&error).unwrap_or_else(|| root.to_path_buf());
            return send(Found::Issue(ScanIssue {
                path,
                message: error.to_string(),
            }));
        }
    };
    if let Some(project) = filter.project_of_list(&entry) {
        progress.projects.fetch_add(1, Ordering::Relaxed);
        let found = Found::Dir(SkillsDir {
            dir: project.join(AGENTS_DIR).join(SKILLS_DIR),
            project,
            present: false,
        });
        if !matches!(send(found), WalkState::Continue) {
            return WalkState::Quit;
        }
    }
    if !entry.file_type().is_some_and(|t| t.is_dir()) {
        return WalkState::Continue;
    }
    progress.directory();
    if entry.file_name() != SKILLS_DIR {
        return WalkState::Continue;
    }
    let Some(agents) = entry
        .path()
        .parent()
        .filter(|p| p.file_name().is_some_and(|n| n == AGENTS_DIR))
    else {
        return WalkState::Continue;
    };
    let Some(project) = agents.parent() else {
        return WalkState::Continue;
    };
    for issue in leftovers(agents) {
        if !matches!(send(Found::Issue(issue)), WalkState::Continue) {
            return WalkState::Quit;
        }
    }
    progress.projects.fetch_add(1, Ordering::Relaxed);
    let found = Found::Dir(SkillsDir {
        project: project.to_path_buf(),
        dir: entry.into_path(),
        present: true,
    });
    match send(found) {
        WalkState::Continue => WalkState::Skip,
        other => other,
    }
}

fn error_path(error: &ignore::Error) -> Option<PathBuf> {
    match error {
        ignore::Error::WithPath { path, .. } => Some(path.clone()),
        ignore::Error::WithDepth { err, .. } | ignore::Error::WithLineNumber { err, .. } => {
            error_path(err)
        }
        ignore::Error::Partial(errors) => errors.iter().find_map(error_path),
        _ => None,
    }
}

/// Folders an interrupted run leaves next to `skills`: a half-built copy or a half-removed skill.
/// The folder of a run that is still going (its process exists) is not a leftover, and a plain file that
/// happens to carry such a name is the user's.
fn leftovers(agents: &Path) -> Vec<ScanIssue> {
    let entries = match fs_err::read_dir(agents) {
        Ok(entries) => entries,
        Err(e) => {
            return vec![ScanIssue {
                path: agents.to_path_buf(),
                message: e.to_string(),
            }];
        }
    };
    let mut issues = Vec::new();
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => {
                issues.push(ScanIssue {
                    path: agents.to_path_buf(),
                    message: format!("cannot read an entry: {e}"),
                });
                continue;
            }
        };
        let name = entry.file_name();
        let Some(rest) = name
            .as_bytes()
            .strip_prefix(b".stage-")
            .or_else(|| name.as_bytes().strip_prefix(b".trash-"))
        else {
            continue;
        };
        let is_dir = match entry.file_type() {
            Ok(kind) => kind.is_dir(),
            // Unknown: report it rather than hide it.
            Err(_) => true,
        };
        if is_dir && !run_is_going(rest) {
            issues.push(ScanIssue {
                path: entry.path(),
                message: "left over from an interrupted run; remove it by hand".to_string(),
            });
        }
    }
    issues
}

/// The part of a stage or trash name after its prefix starts with the process id of the run that made it
/// (`<pid>-<time>-<index>`). Whether that process still exists decides if the run is going.
fn run_is_going(rest: &[u8]) -> bool {
    rest.split(|b| *b == b'-')
        .next()
        .and_then(|pid| std::str::from_utf8(pid).ok())
        .and_then(|pid| pid.parse::<u32>().ok())
        .is_some_and(|pid| Path::new("/proc").join(pid.to_string()).exists())
}
