//! Reading and writing the skill list of a project. A write builds the file beside its target and swaps it in
//! with one rename, so a crash never leaves a half written list. An existing file keeps its comments.

use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use toml_edit::{Array, DocumentMut, Item, Value};

use super::{Manifest, ManifestError};
use crate::apply::{exchange, place_new};
use crate::backup::{Change, Run, Subject};
use crate::runid::run_id;

/// The file mode of a list this tool creates.
const NEW_MODE: u32 = 0o644;

/// What a [`save`] did to the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Saved {
    Created,
    Updated,
    Unchanged,
}

/// Where the list of `project` lies, given the vault's `manifest_path`.
pub fn path_in(project: &Path, rel: &Path) -> PathBuf {
    project.join(rel)
}

/// Reads the list of `project`. `Ok(None)` when there is no file: that project is not managed by a list.
pub fn load(project: &Path, rel: &Path) -> Result<Option<Manifest>, ManifestError> {
    Ok(load_with_text(project, rel)?.map(|(manifest, _)| manifest))
}

/// [`load`] and the text it read, so a front end can keep the text from the plan and compare it before it writes.
pub fn load_with_text(
    project: &Path,
    rel: &Path,
) -> Result<Option<(Manifest, String)>, ManifestError> {
    let path = path_in(project, rel);
    refuse_links(project, rel)?;
    let Some(text) = read_file(&path)? else {
        return Ok(None);
    };
    Manifest::parse(&text)
        .map(|manifest| Some((manifest, text)))
        .map_err(|message| ManifestError::Invalid { path, message })
}

/// The text of the list of `project` as it is on disk, `None` when there is no file. A front end keeps it
/// from the plan and compares before it writes, so an edit made in between is not lost.
pub fn read_raw(project: &Path, rel: &Path) -> Result<Option<String>, ManifestError> {
    refuse_links(project, rel)?;
    read_file(&path_in(project, rel))
}

/// Writes `manifest` to the list of `project`, creating the folders above it. A file that exists keeps its
/// comments and the order of its keys; only the lists change.
pub fn save(project: &Path, rel: &Path, manifest: &Manifest) -> Result<Saved, ManifestError> {
    let Some(next) = prepare(project, rel, manifest)? else {
        return Ok(Saved::Unchanged);
    };
    let path = path_in(project, rel);
    let parent = path.parent().unwrap_or(project);
    fs_err::create_dir_all(parent)?;
    let mode = mode_of(&path);
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(next.text.as_bytes())?;
    file.as_file()
        .set_permissions(std::fs::Permissions::from_mode(mode))?;
    file.persist(&path).map_err(|e| e.error)?;
    Ok(next.saved)
}

/// Like [`save`], inside a backup run: what the file was is kept in slot `index`, so `undo` can bring it back
/// (or remove the file again when the run made it). The new file is built beside the old one and swapped in
/// with one `renameat2`; if the backup cannot be made, the old file stays.
pub fn save_in_run(
    project: &Path,
    rel: &Path,
    manifest: &Manifest,
    run: &Run,
    index: usize,
) -> Result<Saved, ManifestError> {
    let Some(next) = prepare(project, rel, manifest)? else {
        return Ok(Saved::Unchanged);
    };
    let path = path_in(project, rel);
    let parent = path.parent().unwrap_or(project);
    fs_err::create_dir_all(parent)?;
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let token = run_id().unwrap_or_else(|_| "0".to_string());
    let stage = parent.join(format!(".{name}.stage-{token}-{index}"));
    write_stage(&stage, &next.text, mode_of(&path))?;
    let discard = |stage: &Path| drop(fs_err::remove_file(stage));
    if next.saved == Saved::Created {
        if let Err(cause) = run.record_created_at(index, project, Subject::Manifest, rel) {
            discard(&stage);
            return Err(cause.into());
        }
        if let Err(cause) = place_new(&stage, &path) {
            drop(run.forget(index));
            discard(&stage);
            return Err(cause.into());
        }
    } else {
        if let Err(cause) = exchange(&stage, &path) {
            discard(&stage);
            return Err(cause.into());
        }
        // After the exchange the stage path holds the previous file.
        if let Err(cause) = run.keep_of(
            index,
            project,
            Subject::Manifest,
            rel,
            Change::Updated,
            &stage,
        ) {
            // No backup, no update: the old file goes back.
            exchange(&stage, &path)?;
            discard(&stage);
            return Err(cause.into());
        }
    }
    Ok(next.saved)
}

/// What a save would write: `None` when the file already says it.
struct Next {
    text: String,
    saved: Saved,
}

fn prepare(project: &Path, rel: &Path, manifest: &Manifest) -> Result<Option<Next>, ManifestError> {
    let path = path_in(project, rel);
    manifest
        .validate()
        .map_err(|message| ManifestError::Invalid {
            path: path.clone(),
            message,
        })?;
    refuse_links(project, rel)?;
    let old = read_file(&path)?;
    let text = match &old {
        Some(text) => edited(text, manifest).map_err(|message| ManifestError::Invalid {
            path: path.clone(),
            message,
        })?,
        None => render(manifest),
    };
    if old.as_deref() == Some(text.as_str()) {
        return Ok(None);
    }
    let saved = if old.is_some() {
        Saved::Updated
    } else {
        Saved::Created
    };
    Ok(Some(Next { text, saved }))
}

/// The mode of the file when it exists, else the mode of a new list.
fn mode_of(path: &Path) -> u32 {
    match fs_err::metadata(path) {
        Ok(meta) => meta.permissions().mode() & 0o7777,
        Err(_) => NEW_MODE,
    }
}

/// Creates the stage file with this mode; it must not exist.
fn write_stage(stage: &Path, text: &str, mode: u32) -> Result<(), ManifestError> {
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(stage)?;
    let written = file
        .write_all(text.as_bytes())
        .and_then(|()| file.set_permissions(std::fs::Permissions::from_mode(mode)));
    if let Err(e) = written {
        drop(fs_err::remove_file(stage));
        return Err(e.into());
    }
    Ok(())
}

fn read_file(path: &Path) -> Result<Option<String>, ManifestError> {
    match fs_err::symlink_metadata(path) {
        Ok(meta) if meta.is_file() => Ok(Some(fs_err::read_to_string(path)?)),
        Ok(_) => Err(ManifestError::NotAFile {
            path: path.to_path_buf(),
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// The file and every folder between the project and it must not be links.
fn refuse_links(project: &Path, rel: &Path) -> Result<(), ManifestError> {
    let mut current = project.to_path_buf();
    for part in rel.components() {
        current.push(part);
        match fs_err::symlink_metadata(&current) {
            Ok(meta) if meta.file_type().is_symlink() => {
                return Err(ManifestError::Link { path: current });
            }
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}

/// A new file: a few comments that say what it is, then the keys.
fn render(manifest: &Manifest) -> String {
    format!(
        "# Skills this project needs. `skillmirror install` fetches them from the vault, the latest version.\n\
         # The vault's mandatory skills come on their own and are not listed. `add`, `remove` and `init` edit this file.\n\
         profiles = {}\n\
         groups = {}\n\
         skills = {}\n\
         # Skills that exist only in this project. They stay in git and are not fetched, replaced or removed.\n\
         local = {}\n",
        array(&manifest.profiles),
        array(&manifest.groups),
        array(&manifest.skills),
        array(&manifest.local)
    )
}

fn array(names: &[String]) -> String {
    let mut array = Array::new();
    for name in names {
        array.push(name.as_str());
    }
    array.fmt();
    Value::Array(array).to_string()
}

/// `text` with the lists of `manifest`, everything else (comments, order) as it was.
fn edited(text: &str, manifest: &Manifest) -> Result<String, String> {
    let mut doc: DocumentMut = text.parse().map_err(|e| format!("not valid TOML: {e}"))?;
    for (key, list) in [
        ("profiles", &manifest.profiles),
        ("groups", &manifest.groups),
        ("skills", &manifest.skills),
        ("local", &manifest.local),
    ] {
        set_list(&mut doc, key, list);
    }
    Ok(doc.to_string())
}

fn set_list(doc: &mut DocumentMut, key: &str, names: &[String]) {
    let mut fresh = Array::new();
    for name in names {
        fresh.push(name.as_str());
    }
    fresh.fmt();
    match doc.get_mut(key) {
        Some(Item::Value(old)) => {
            let decor = old.decor().clone();
            let mut value = Value::Array(fresh);
            *value.decor_mut() = decor;
            *old = value;
        }
        _ if names.is_empty() => {}
        _ => doc[key] = Item::Value(Value::Array(fresh)),
    }
}
