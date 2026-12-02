//! The Library's knowledge of a folder of files: every file and folder in
//! it, and, for the kinds Veer uses (pictures and levels so far), an ID
//! that stays the same however the file is renamed or moved, so a level
//! can point at a picture and still find it after.
//!
//! Each such file has a small sidecar beside it, `<file>.meta` (TOML: its
//! ID and a hash of its content). A file renamed or moved outside the
//! editor leaves its sidecar behind; the next look finds the file again by
//! its content and moves the sidecar after it. A copy that brought its
//! sidecar gets a new ID, the original keeping its own. Sidecars are never
//! deleted. The folder is looked at again every second (`rescan`), so
//! changes made outside the editor show up by themselves.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The extension of a sidecar.
pub(crate) const SIDECAR: &str = "meta";
/// The most files and folders looked at: a folder bigger than this is
/// listed in part.
pub(crate) const MOST_ENTRIES: usize = 20_000;
/// How deep folders are looked into.
const DEEPEST: usize = 24;
/// A sidecar's most bytes: anything longer isn't one.
const SIDECAR_MAX: u64 = 4 * 1024;
/// Files longer than this aren't hashed: they're found by name only.
const HASH_MAX: u64 = 256 << 20;

/// A file's ID: sixteen hexadecimal digits.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct AssetId(String);

impl AssetId {
    /// The ID as text, as a level keeps it.
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }

    /// `text` as an ID, if it is one.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        (text.len() == 16
            && text
                .chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()))
        .then(|| Self(text.to_string()))
    }

    /// A new ID no other file has: from the clock, a count and `salt`.
    fn new(salt: &Path, taken: &HashSet<AssetId>) -> Self {
        static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        loop {
            let mut hasher = Sha256::new();
            let nanos = SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos());
            hasher.update(nanos.to_le_bytes());
            hasher.update(
                COUNT
                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
                    .to_le_bytes(),
            );
            hasher.update(std::process::id().to_le_bytes());
            hasher.update(salt.to_string_lossy().as_bytes());
            let digest = hasher.finalize();
            let id = Self(digest.iter().take(8).map(|b| format!("{b:02x}")).collect());
            if !taken.contains(&id) {
                return id;
            }
        }
    }
}

/// What kind of file an entry is, by its extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Kind {
    Folder,
    /// A PNG picture.
    Picture,
    /// A level (`.vge`).
    Level,
    /// Anything else: listed, but without an ID.
    Other,
}

impl Kind {
    /// The kind of the file at `path`.
    pub(crate) fn of(path: &Path) -> Self {
        let extension = path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        match extension.as_str() {
            "png" => Self::Picture,
            e if e == crate::level_file::EXTENSION => Self::Level,
            _ => Self::Other,
        }
    }

    /// Whether files of this kind have IDs.
    pub(crate) fn has_id(self) -> bool {
        matches!(self, Self::Picture | Self::Level)
    }

    /// The kind as a word, under a tile.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Self::Folder => "Folder",
            Self::Picture => "Picture",
            Self::Level => "Level",
            Self::Other => "File",
        }
    }
}

/// One file or folder.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Entry {
    /// Its place in the Library's folder, with `/` between folders.
    pub(crate) path: String,
    pub(crate) kind: Kind,
    /// Its ID, for the kinds that have one.
    pub(crate) id: Option<AssetId>,
    /// Its size and when it last changed, to notice a change.
    pub(crate) size: u64,
    pub(crate) modified: Option<SystemTime>,
}

impl Entry {
    /// Its name, without the folders above it.
    pub(crate) fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }

    /// Its name without its extension.
    pub(crate) fn stem(&self) -> &str {
        let name = self.name();
        match name.rsplit_once('.') {
            Some((stem, _)) if !stem.is_empty() && self.kind != Kind::Folder => stem,
            _ => name,
        }
    }

    /// The folder it's in: empty for the top.
    pub(crate) fn folder(&self) -> &str {
        self.path.rsplit_once('/').map_or("", |(folder, _)| folder)
    }
}

/// What a look at the folder found had changed since the last.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Changes {
    pub(crate) added: Vec<String>,
    pub(crate) removed: Vec<String>,
    /// Files whose content changed: their IDs.
    pub(crate) changed: Vec<AssetId>,
    /// Files renamed or moved, from and to, keeping their IDs.
    pub(crate) moved: Vec<(String, String)>,
}

impl Changes {
    /// Whether nothing changed.
    pub(crate) fn is_empty(&self) -> bool {
        self.added.is_empty()
            && self.removed.is_empty()
            && self.changed.is_empty()
            && self.moved.is_empty()
    }
}

/// A sidecar's content.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Sidecar {
    id: String,
    #[serde(default)]
    hash: String,
}

/// Everything in one folder, by path and by ID.
#[derive(Debug)]
pub(crate) struct Library {
    root: PathBuf,
    entries: Vec<Entry>,
    by_id: HashMap<AssetId, usize>,
    /// Goes up by one each time something changes.
    revision: u64,
}

impl Library {
    /// The Library of the folder at `root`, looked at once.
    pub(crate) fn open(root: &Path) -> Self {
        let mut library = Self {
            root: root.to_path_buf(),
            entries: Vec::new(),
            by_id: HashMap::new(),
            revision: 0,
        };
        library.rescan();
        library
    }

    /// The folder it shows.
    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    /// Every file and folder: folders first, then by name, each folder's
    /// contents after it.
    pub(crate) fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Goes up whenever something changes.
    #[cfg(test)]
    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }

    /// The entry with `id`.
    pub(crate) fn get(&self, id: &AssetId) -> Option<&Entry> {
        self.by_id.get(id).and_then(|n| self.entries.get(*n))
    }

    /// The entry at `path`.
    pub(crate) fn at(&self, path: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.path == path)
    }

    /// Where on disk `entry` is.
    pub(crate) fn full_path(&self, entry: &Entry) -> PathBuf {
        let mut full = self.root.clone();
        for part in entry.path.split('/') {
            full.push(part);
        }
        full
    }

    /// What's directly in `folder` (empty for the top): folders first,
    /// then by name.
    pub(crate) fn inside<'a>(&'a self, folder: &'a str) -> impl Iterator<Item = &'a Entry> + 'a {
        self.entries.iter().filter(move |e| e.folder() == folder)
    }

    /// The pictures, by name, each with its ID.
    pub(crate) fn pictures(&self) -> impl Iterator<Item = &Entry> {
        self.entries
            .iter()
            .filter(|e| e.kind == Kind::Picture && e.id.is_some())
    }

    /// Looks at the folder again: what's new, gone, changed or moved since
    /// the last look. Sidecars are made for new files of the kinds with
    /// IDs, and follow files renamed outside.
    pub(crate) fn rescan(&mut self) -> Changes {
        let found = walk(&self.root);
        let before: HashMap<AssetId, Entry> = self
            .entries
            .iter()
            .filter_map(|e| Some((e.id.clone()?, e.clone())))
            .collect();
        let before_paths: HashSet<String> = self.entries.iter().map(|e| e.path.clone()).collect();
        let sidecars: HashSet<String> = found
            .iter()
            .filter(|f| is_sidecar(&f.path))
            .map(|f| f.path.clone())
            .collect();
        let mut entries: Vec<Entry> = Vec::new();
        let mut taken: HashSet<AssetId> = HashSet::new();
        let mut owners: HashMap<AssetId, String> = HashMap::new();
        let mut without: Vec<usize> = Vec::new();
        for file in found.into_iter().filter(|f| !is_sidecar(&f.path)) {
            let mut entry = file;
            if entry.kind.has_id() {
                let sidecar_path = format!("{}.{SIDECAR}", entry.path);
                let read = sidecars
                    .contains(&sidecar_path)
                    .then(|| read_sidecar(&self.root.join(&sidecar_path)))
                    .flatten();
                match read.and_then(|s| AssetId::parse(&s.id)) {
                    Some(id) if !taken.contains(&id) => {
                        taken.insert(id.clone());
                        owners.insert(id.clone(), entry.path.clone());
                        entry.id = Some(id);
                    }
                    Some(id) => {
                        // A copy brought its sidecar: whoever had the ID
                        // before keeps it.
                        let known_here = before.get(&id).is_some_and(|b| b.path == entry.path);
                        if known_here
                            && let Some(other) = owners.get(&id).cloned()
                            && let Some(n) = entries.iter().position(|e| e.path == other)
                        {
                            entries[n].id = None;
                            without.push(n);
                            owners.insert(id.clone(), entry.path.clone());
                            entry.id = Some(id);
                        } else {
                            without.push(entries.len());
                        }
                    }
                    None => without.push(entries.len()),
                }
            }
            entries.push(entry);
        }
        // Sidecars left without their file: the files may have moved.
        let mut orphans: Vec<(String, Sidecar)> = sidecars
            .iter()
            .filter(|s| {
                let file = s.trim_end_matches(&format!(".{SIDECAR}"));
                !entries.iter().any(|e| e.path == file)
            })
            .filter_map(|s| Some((s.clone(), read_sidecar(&self.root.join(s))?)))
            .filter(|(_, sidecar)| {
                AssetId::parse(&sidecar.id).is_some_and(|id| !taken.contains(&id))
            })
            .collect();
        let mut moved = Vec::new();
        for n in without {
            let Some(entry) = entries.get(n) else {
                continue;
            };
            let full = self.full_path(entry);
            let hash = hash_of(&full);
            let found = hash.as_ref().and_then(|hash| {
                orphans
                    .iter()
                    .position(|(_, s)| !s.hash.is_empty() && s.hash == *hash)
            });
            let id = match found {
                Some(o) => {
                    let (old_sidecar, sidecar) = orphans.remove(o);
                    let id =
                        AssetId::parse(&sidecar.id).unwrap_or_else(|| AssetId::new(&full, &taken));
                    let new_sidecar = format!("{}.{SIDECAR}", entry.path);
                    let _ =
                        std::fs::rename(self.root.join(&old_sidecar), self.root.join(&new_sidecar));
                    let from = old_sidecar
                        .trim_end_matches(&format!(".{SIDECAR}"))
                        .to_string();
                    moved.push((from, entry.path.clone()));
                    id
                }
                None => {
                    let id = AssetId::new(&full, &taken);
                    write_sidecar(
                        &self.root.join(format!("{}.{SIDECAR}", entry.path)),
                        &Sidecar {
                            id: id.as_str().to_string(),
                            hash: hash.unwrap_or_default(),
                        },
                    );
                    id
                }
            };
            taken.insert(id.clone());
            if let Some(entry) = entries.get_mut(n) {
                entry.id = Some(id);
            }
        }
        sort(&mut entries);
        let mut changes = Changes {
            moved,
            ..Changes::default()
        };
        for entry in &entries {
            match entry.id.as_ref().and_then(|id| before.get(id)) {
                Some(was) => {
                    if was.path != entry.path
                        && !changes.moved.iter().any(|(_, to)| *to == entry.path)
                    {
                        changes.moved.push((was.path.clone(), entry.path.clone()));
                    }
                    if was.size != entry.size || was.modified != entry.modified {
                        if let Some(id) = &entry.id {
                            changes.changed.push(id.clone());
                        }
                        self.refresh_hash(entry);
                    }
                }
                None if !before_paths.contains(&entry.path) => {
                    changes.added.push(entry.path.clone())
                }
                None => {}
            }
        }
        let now: HashSet<&str> = entries.iter().map(|e| e.path.as_str()).collect();
        for path in &before_paths {
            let moved_away = changes.moved.iter().any(|(from, _)| from == path);
            if !now.contains(path.as_str()) && !moved_away {
                changes.removed.push(path.clone());
            }
        }
        changes.removed.sort();
        self.by_id = entries
            .iter()
            .enumerate()
            .filter_map(|(n, e)| Some((e.id.clone()?, n)))
            .collect();
        self.entries = entries;
        if !changes.is_empty() {
            self.revision += 1;
        }
        changes
    }

    /// Writes `entry`'s content hash into its sidecar again, after its
    /// content changed, so a later rename outside still finds it.
    fn refresh_hash(&self, entry: &Entry) {
        let Some(id) = &entry.id else {
            return;
        };
        if let Some(hash) = hash_of(&self.full_path(entry)) {
            write_sidecar(
                &self.root.join(format!("{}.{SIDECAR}", entry.path)),
                &Sidecar {
                    id: id.as_str().to_string(),
                    hash,
                },
            );
        }
    }

    /// Renames the file or folder at `path` to `name` in the same folder,
    /// taking its sidecar along. Refuses a name that's empty, has a folder
    /// in it, or is taken.
    pub(crate) fn rename(&mut self, path: &str, name: &str) -> Result<String, String> {
        let name = name.trim();
        if !valid_name(name) {
            return Err(format!("\"{name}\" can't be a file's name"));
        }
        let entry = self.at(path).ok_or("it's not there any more")?.clone();
        let to = if entry.folder().is_empty() {
            name.to_string()
        } else {
            format!("{}/{name}", entry.folder())
        };
        if self.at(&to).is_some() || self.root.join(&to).exists() {
            return Err(format!("{name} is there already"));
        }
        let from_full = self.full_path(&entry);
        let to_full = self.root.join(&to);
        std::fs::rename(&from_full, &to_full).map_err(|e| e.to_string())?;
        if entry.kind.has_id() {
            let _ = std::fs::rename(
                self.root.join(format!("{path}.{SIDECAR}")),
                self.root.join(format!("{to}.{SIDECAR}")),
            );
        }
        self.rescan();
        Ok(to)
    }
}

/// Whether `name` works as a file's name on every system.
pub(crate) fn valid_name(name: &str) -> bool {
    const RESERVED: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];
    !name.is_empty()
        && name.len() <= 200
        && name != "."
        && name != ".."
        && !name.starts_with('.')
        && !name.ends_with('.')
        && !name.ends_with(' ')
        && !name.chars().any(|c| {
            matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control()
        })
        && !RESERVED.iter().any(|r| {
            name.split('.')
                .next()
                .is_some_and(|s| s.eq_ignore_ascii_case(r))
        })
        && !name.to_lowercase().ends_with(&format!(".{SIDECAR}"))
}

fn is_sidecar(path: &str) -> bool {
    path.ends_with(&format!(".{SIDECAR}"))
}

/// Folders first, then names, ignoring case.
fn sort(entries: &mut [Entry]) {
    entries.sort_by(|a, b| {
        (
            a.folder().to_lowercase(),
            a.kind != Kind::Folder,
            a.name().to_lowercase(),
        )
            .cmp(&(
                b.folder().to_lowercase(),
                b.kind != Kind::Folder,
                b.name().to_lowercase(),
            ))
    });
}

/// Every file and folder under `root`, as entries without IDs, at most
/// [`MOST_ENTRIES`], leaving out names starting with a dot and anything
/// that isn't an ordinary file or folder (links among them).
fn walk(root: &Path) -> Vec<Entry> {
    let mut found = Vec::new();
    let mut folders = vec![(root.to_path_buf(), String::new(), 0)];
    while let Some((folder, prefix, depth)) = folders.pop() {
        let Ok(list) = std::fs::read_dir(&folder) else {
            continue;
        };
        for item in list.flatten() {
            if found.len() >= MOST_ENTRIES {
                return found;
            }
            let name = item.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || name.contains('/') {
                continue;
            }
            let Ok(kind) = item.file_type() else {
                continue;
            };
            let path = if prefix.is_empty() {
                name.clone()
            } else {
                format!("{prefix}/{name}")
            };
            if kind.is_dir() {
                if depth < DEEPEST {
                    folders.push((item.path(), path.clone(), depth + 1));
                }
                found.push(Entry {
                    path,
                    kind: Kind::Folder,
                    id: None,
                    size: 0,
                    modified: None,
                });
            } else if kind.is_file() {
                let meta = item.metadata().ok();
                found.push(Entry {
                    kind: Kind::of(Path::new(&name)),
                    path,
                    id: None,
                    size: meta.as_ref().map_or(0, |m| m.len()),
                    modified: meta.and_then(|m| m.modified().ok()),
                });
            }
        }
    }
    found
}

/// The sidecar at `path`, if it reads as one.
fn read_sidecar(path: &Path) -> Option<Sidecar> {
    let file = std::fs::File::open(path).ok()?;
    let mut text = String::new();
    file.take(SIDECAR_MAX + 1).read_to_string(&mut text).ok()?;
    read_sidecar_text(&text)
}

/// A sidecar's text read, if it is one.
fn read_sidecar_text(text: &str) -> Option<Sidecar> {
    if text.len() as u64 > SIDECAR_MAX {
        return None;
    }
    let sidecar: Sidecar = toml::from_str(text).ok()?;
    AssetId::parse(&sidecar.id)?;
    Some(sidecar)
}

/// Writes `sidecar` to `path`: beside it first, then swapped in.
fn write_sidecar(path: &Path, sidecar: &Sidecar) {
    let Ok(text) = toml::to_string(sidecar) else {
        return;
    };
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".writing");
    let temporary = PathBuf::from(temporary);
    if std::fs::write(&temporary, text).is_ok() && std::fs::rename(&temporary, path).is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
}

/// The hash of the file at `path`'s content, as hexadecimal; none for a
/// file too big or that can't be read.
fn hash_of(path: &Path) -> Option<String> {
    let file = std::fs::File::open(path).ok()?;
    if file.metadata().ok()?.len() > HASH_MAX {
        return None;
    }
    let mut hasher = Sha256::new();
    let mut reader = std::io::BufReader::new(file.take(HASH_MAX));
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buffer).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    Some(
        hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
    )
}

#[cfg(test)]
#[path = "library_tests.rs"]
mod tests;
