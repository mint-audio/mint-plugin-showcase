//! What stays when the plugin stops: a file for each member, and one for everything that is nobody's own.
//! Each file is written next to the old one and then renamed, so it is whole at any moment, also for a backup.

use crate::{
    garden::{Garden, Gate, Weather},
    mint::Troubles,
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    fs, io,
    path::{Path, PathBuf},
};

/// A tick on the checklist isn't written again for a minute.
const SOON: i64 = 60_000;

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Shared {
    pub weather: Weather,
    pub gate: Gate,
    /// The checklist: what worked, and when it did last.
    pub checks: BTreeMap<String, i64>,
    /// What administrators chose last, as a sum: it only matters whether it changed.
    pub server: Option<String>,
}

pub struct Store {
    /// None: an older Mint gave no folder for data, so nothing is kept.
    folder: Option<PathBuf>,
    gardens: HashMap<String, Garden>,
    pub shared: Shared,
    troubles: Troubles,
}

/// Mint's ids for members, and nothing that could be a path.
fn usable(id: &str) -> bool {
    (1..=80).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn read<T: DeserializeOwned>(file: &Path) -> io::Result<T> {
    serde_json::from_slice(&fs::read(file)?).map_err(Into::into)
}

fn write<T: Serialize>(file: &Path, value: &T) -> io::Result<()> {
    let half = file.with_extension("new");
    let mut out = fs::File::create(&half)?;
    io::Write::write_all(&mut out, &serde_json::to_vec(value)?)?;
    out.sync_all()?;
    fs::rename(&half, file)
}

impl Store {
    pub fn open(folder: Option<PathBuf>, troubles: Troubles) -> io::Result<Self> {
        let mut store = Self { folder, gardens: HashMap::new(), shared: Shared::default(), troubles };
        let Some(folder) = store.folder.clone() else { return Ok(store) };
        fs::create_dir_all(folder.join("gardens"))?;
        for entry in fs::read_dir(folder.join("gardens"))? {
            let file = entry?.path();
            let Some(id) = file.file_stem().and_then(|id| id.to_str()).filter(|id| usable(id)) else { continue };
            match file.extension().and_then(|ending| ending.to_str()) {
                Some("json") => {
                    if let Some(garden) = store.whole(&file) {
                        store.gardens.insert(id.to_owned(), garden);
                    }
                }
                // Half of something that was never finished. The old one is whole.
                Some("new") => drop(fs::remove_file(&file)),
                _ => {}
            }
        }
        if folder.join("shared.json").exists() {
            store.shared = store.whole(&folder.join("shared.json")).unwrap_or_default();
        }
        Ok(store)
    }

    /// A file that can't be read is put aside, so that somebody can still look at it.
    fn whole<T: DeserializeOwned>(&self, file: &Path) -> Option<T> {
        match read(file) {
            Ok(value) => Some(value),
            Err(error) => {
                let aside = file.with_extension("broken");
                drop(fs::rename(file, &aside));
                self.troubles.record(format!("A file with a garden can’t be read: {error}. It is kept as {}.", aside.display()));
                None
            }
        }
    }

    fn keep<T: Serialize>(&self, name: &str, value: &T) -> bool {
        let Some(folder) = &self.folder else { return false };
        let done = write(&folder.join(name), value);
        if let Err(error) = &done {
            self.troubles.record(format!("The gardens can’t be saved: {error}."));
        }
        done.is_ok()
    }

    /// A member's garden. Nothing is written for somebody who only looks.
    pub fn garden(&mut self, id: &str) -> &mut Garden {
        // For screenshots: `demo` leaves a garden here for whoever comes first.
        if usable(id) && !self.gardens.contains_key(id) {
            let ready = self.folder.as_ref().map(|folder| folder.join("demo.json")).filter(|file| file.exists());
            let garden = ready.and_then(|file| read(&file).ok().inspect(|_| drop(fs::remove_file(&file)))).unwrap_or_default();
            self.gardens.insert(id.to_owned(), garden);
        }
        self.gardens.entry(id.to_owned()).or_default()
    }

    pub fn known(&self, id: &str) -> Option<&Garden> {
        self.gardens.get(id)
    }

    pub fn all(&self) -> impl Iterator<Item = (&str, &Garden)> {
        self.gardens.iter().map(|(id, garden)| (id.as_str(), garden))
    }

    pub fn ids(&self) -> Vec<String> {
        self.gardens.keys().cloned().collect()
    }

    pub fn save(&mut self, id: &str, now: i64) {
        let saved = usable(id) && self.gardens.get(id).is_some_and(|garden| self.keep(&format!("gardens/{id}.json"), garden));
        if saved {
            self.mark("data:saved", now);
        }
    }

    pub fn save_shared(&self) {
        self.keep("shared.json", &self.shared);
    }

    /// Notes that something has really worked.
    pub fn mark(&mut self, check: &str, now: i64) {
        let known = self.shared.checks.get(check).copied();
        if known.is_none_or(|known| now - known >= SOON || now < known) {
            self.shared.checks.insert(check.into(), now);
            self.save_shared();
        }
    }

    /// Leaves no trace of a member, in no file.
    pub fn forget(&mut self, id: &str, now: i64) {
        self.gardens.remove(id);
        if let Some(folder) = self.folder.as_ref().filter(|_| usable(id)) {
            for ending in ["json", "new", "broken"] {
                drop(fs::remove_file(folder.join(format!("gardens/{id}.{ending}"))));
            }
        }
        for other in self.ids() {
            if self.garden(&other).forget(id) {
                self.save(&other, now);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        clock::moment,
        garden::{Rules, Song, Water},
    };

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("song-garden-{name}-{}", std::process::id()));
            drop(fs::remove_dir_all(&folder));
            Self(folder)
        }

        fn open(&self) -> Store {
            Store::open(Some(self.0.clone()), Troubles::default()).unwrap()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            drop(fs::remove_dir_all(&self.0));
        }
    }

    fn song(id: &str) -> Song {
        Song { id: id.into(), title: id.into(), ..Song::default() }
    }

    #[test]
    fn a_garden_is_there_again_after_a_start() {
        let folder = Folder::new("again");
        let mut store = folder.open();
        store.garden("m_a").sow(&song("x"), &Rules::default(), moment(5)).unwrap();
        store.save("m_a", 5);
        store.garden("m_looks_only");
        let again = folder.open();
        assert_eq!(again.known("m_a"), store.known("m_a"));
        assert!(again.known("m_looks_only").is_none());
        assert_eq!(again.shared.checks["data:saved"], 5);
    }

    #[test]
    fn broken_and_unfinished_files_take_nothing_else_down() {
        let folder = Folder::new("broken");
        let mut store = folder.open();
        for id in ["m_a", "m_b"] {
            store.garden(id).sow(&song("x"), &Rules::default(), moment(5)).unwrap();
            store.save(id, 5);
        }
        let gardens = folder.0.join("gardens");
        fs::write(gardens.join("m_a.json"), "{\"plants\": [").unwrap();
        fs::write(gardens.join("m_b.new"), "{").unwrap();
        fs::write(folder.0.join("shared.json"), "").unwrap();
        let again = folder.open();
        assert!(again.known("m_a").is_none() && again.known("m_b").is_some());
        assert!(gardens.join("m_a.broken").exists() && !gardens.join("m_b.new").exists());
        assert_eq!(again.shared, Shared::default());
    }

    #[test]
    fn an_id_is_never_a_path() {
        let folder = Folder::new("path");
        let mut store = folder.open();
        for id in ["../out", "a/b", "", "a.b"] {
            store.garden(id).sow(&song("x"), &Rules::default(), moment(5)).unwrap();
            store.save(id, 5);
        }
        assert!(!folder.0.join("out.json").exists());
        assert_eq!(fs::read_dir(folder.0.join("gardens")).unwrap().count(), 0);
    }

    #[test]
    fn who_leaves_is_gone_from_every_file() {
        let folder = Folder::new("gone");
        let mut store = folder.open();
        for id in ["m_ada", "m_bo"] {
            let garden = store.garden(id);
            garden.name = Some(id.replace("m_", "name of "));
            garden.sow(&song("x"), &Rules::default(), moment(5)).unwrap();
            store.save(id, 5);
        }
        store.garden("m_bo").water("p1", &Rules::default(), moment(5), Water::Helped("m_ada")).unwrap();
        store.save("m_bo", 5);
        store.forget("m_ada", 6);
        let text: String = ["gardens/m_bo.json", "shared.json"].iter().map(|name| fs::read_to_string(folder.0.join(name)).unwrap()).collect();
        assert!(!text.contains("ada") && !folder.0.join("gardens/m_ada.json").exists());
    }
}
