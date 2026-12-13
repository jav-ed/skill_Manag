//! The skill list of one project: what it needs from the vault, and what only it has.

use std::collections::BTreeSet;
use std::path::{Component, Path};

use toml_edit::{DocumentMut, Value};

/// The keys of the file, in the order they are written.
const KEYS: [&str; 4] = ["profiles", "groups", "skills", "local"];

/// What a project asks of the vault. Missing keys mean empty, an unknown key is a hard error.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Manifest {
    /// Profiles of the vault config whose skills the project needs.
    pub profiles: Vec<String>,
    /// Vault folders (such as `web/seo`) whose skills the project needs.
    pub groups: Vec<String>,
    /// Skills by name.
    pub skills: Vec<String>,
    /// Skills only this project has. They stay in git and are not fetched, replaced or removed.
    pub local: Vec<String>,
}

impl Manifest {
    /// Reads the text of a skill list; `Err` carries what is wrong, naming the key.
    pub(super) fn parse(text: &str) -> Result<Self, String> {
        let doc: DocumentMut = text.parse().map_err(|e| format!("not valid TOML: {e}"))?;
        if let Some((key, _)) = doc.iter().find(|(key, _)| !KEYS.contains(key)) {
            return Err(format!("unknown key `{key}` (known: {})", KEYS.join(", ")));
        }
        let manifest = Self {
            profiles: names(&doc, "profiles")?,
            groups: names(&doc, "groups")?,
            skills: names(&doc, "skills")?,
            local: names(&doc, "local")?,
        };
        manifest.validate()?;
        Ok(manifest)
    }

    /// Plain names, groups that are folder paths, no repeats, and no skill that is both fetched and local.
    pub fn validate(&self) -> Result<(), String> {
        for (key, list) in [
            ("profiles", &self.profiles),
            ("skills", &self.skills),
            ("local", &self.local),
        ] {
            for name in list {
                if name.is_empty()
                    || name.contains('/')
                    || name.starts_with('.')
                    || name.contains('\0')
                {
                    return Err(format!("`{key}` entry {name:?} is not a plain name"));
                }
            }
        }
        for group in &self.groups {
            let plain = Path::new(group)
                .components()
                .all(|c| matches!(c, Component::Normal(_)));
            if group.is_empty() || !plain {
                return Err(format!(
                    "`groups` entry {group:?} is not a vault folder path"
                ));
            }
        }
        for (key, list) in [
            ("profiles", &self.profiles),
            ("groups", &self.groups),
            ("skills", &self.skills),
            ("local", &self.local),
        ] {
            let mut seen = BTreeSet::new();
            if let Some(twice) = list.iter().find(|name| !seen.insert(*name)) {
                return Err(format!("`{key}` lists {twice:?} twice"));
            }
        }
        if let Some(both) = self.local.iter().find(|name| self.skills.contains(name)) {
            return Err(format!(
                "{both:?} is in `skills` and in `local`: a skill is fetched from the vault or kept here, not both"
            ));
        }
        Ok(())
    }
}

fn names(doc: &DocumentMut, key: &str) -> Result<Vec<String>, String> {
    let Some(item) = doc.get(key) else {
        return Ok(Vec::new());
    };
    let Some(array) = item.as_array() else {
        return Err(format!("`{key}` must be a list of names"));
    };
    array
        .iter()
        .map(|value| match value {
            Value::String(text) => Ok(text.value().clone()),
            _ => Err(format!("`{key}` must hold only quoted names")),
        })
        .collect()
}
