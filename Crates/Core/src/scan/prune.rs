//! Which directories the scan never enters.

use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

use super::ScanError;

/// Directory names that are never worth descending into: version control, dependency trees, build output, caches, Python environments.
pub const NOISE_DIRS: [&str; 18] = [
    ".git",
    "node_modules",
    "vendor",
    "dist",
    "build",
    "out",
    "target",
    ".next",
    ".nuxt",
    ".venv",
    "venv",
    // Whatever a Python environment is called, its packages land here; a package that ships a `.agents` folder is not a project.
    "site-packages",
    "__pycache__",
    ".tox",
    ".pytest_cache",
    ".cache",
    ".turbo",
    ".parcel-cache",
];

/// Workspace policy from the vault config. Technical noise stays in [`NOISE_DIRS`].
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ScanOptions {
    /// Directory names skipped wherever they occur.
    pub exclude_dirs: Vec<String>,
    /// Absolute paths, or paths relative to the scan root, skipped together with everything below them.
    pub exclude_paths: Vec<PathBuf>,
    /// Where a project's skill list lies, relative to the project. A project that has the file is found even
    /// when it has no `.agents/skills` yet (a fresh clone). `None`: projects are found by `.agents/skills` only.
    pub manifest_path: Option<PathBuf>,
}

/// [`ScanOptions`] resolved against one scan root, ready to test directories.
#[derive(Debug)]
pub(crate) struct ScanFilter {
    exclude_dirs: Vec<String>,
    exclude_paths: Vec<PathBuf>,
    manifest: Option<PathBuf>,
}

impl ScanFilter {
    /// `root` must be canonical.
    pub(crate) fn new(root: &Path, options: &ScanOptions) -> Result<Self, ScanError> {
        let mut exclude_paths = Vec::new();
        for entry in options
            .exclude_paths
            .iter()
            .filter(|p| !p.as_os_str().is_empty())
        {
            let joined = if entry.is_absolute() {
                entry.clone()
            } else {
                root.join(entry)
            };
            // Climbing above the filesystem root is caught on the text; the real path is then
            // resolved through symlinks, because the walker yields paths below the canonical root.
            if lexical_clean(&joined).is_none() {
                return Err(ScanError::ExcludePathEscapes {
                    entry: entry.clone(),
                });
            }
            match fs_err::canonicalize(&joined) {
                Ok(resolved) => exclude_paths.push(resolved),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    return Err(ScanError::ExcludePathMissing {
                        entry: entry.clone(),
                    });
                }
                Err(e) => return Err(e.into()),
            }
        }
        Ok(Self {
            exclude_dirs: options.exclude_dirs.clone(),
            exclude_paths,
            manifest: options.manifest_path.clone(),
        })
    }

    /// The project whose skill list `entry` leads to, if it does. The entry is the first part of the list's path
    /// below the project (`Project_Manag` for `Project_Manag/Docs/Setup/skillmirror.toml`, the file itself for a
    /// list in the project root); only on that name is the file looked for, so the walk pays one `stat` per such
    /// folder and nothing for the others.
    pub(crate) fn project_of_list(&self, entry: &ignore::DirEntry) -> Option<PathBuf> {
        let rel = self.manifest.as_ref()?;
        let first = rel.components().next()?.as_os_str();
        if entry.file_name() != first {
            return None;
        }
        let project = entry.path().parent()?;
        fs_err::metadata(project.join(rel))
            .is_ok_and(|meta| meta.is_file())
            .then(|| project.to_path_buf())
    }

    /// True when the directory `path` (named `name`) must not be entered.
    pub(crate) fn skips(&self, path: &Path, name: &OsStr) -> bool {
        name.to_str()
            .is_some_and(|n| NOISE_DIRS.contains(&n) || self.exclude_dirs.iter().any(|d| d == n))
            || self
                .exclude_paths
                .iter()
                .any(|excluded| path.starts_with(excluded))
    }
}

/// Resolves `.` and `..` lexically. `None` when `..` would climb above the root of the path.
fn lexical_clean(path: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                if !out.pop() {
                    return None;
                }
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    Some(out)
}
