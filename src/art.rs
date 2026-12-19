//! Pictures and sounds that the painter makes, and where they are kept.
//!
//! A page only names a picture. The painter begins at once, and whoever asks for the file waits until it is there.
//! What a name stands for is kept next to it, so it can be painted again when somebody emptied the folder.

use crate::{
    mint::{locked, Answer, Helper},
    painter::Job,
};
use serde_json::json;
use std::{
    cmp::Reverse,
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering},
        Arc, Mutex,
    },
    time::{Duration, SystemTime},
};
use tokio::{sync::watch, time::timeout};

/// Mint keeps a picture for a month, so nobody asks for older ones.
const OLD: Duration = Duration::from_secs(40 * 24 * 3600);
/// What may be kept of pictures in all, and after how many new ones somebody looks whether it is more.
const MOST: u64 = 256 << 20;
const LOOK: u32 = 100;

type Busy = Arc<Mutex<HashMap<String, watch::Receiver<Option<bool>>>>>;

pub struct Art {
    folder: PathBuf,
    pub painter: Arc<Helper>,
    busy: Busy,
    /// The last picture of something that was ready, such as somebody's bed, for while the painter is away.
    last: Mutex<HashMap<String, String>>,
    /// The painter has made something.
    pub made: Arc<AtomicBool>,
    painted: Arc<AtomicU32>,
}

impl Art {
    pub fn new(folder: PathBuf, painter: Arc<Helper>) -> Self {
        Self { folder, painter, busy: Busy::default(), last: Mutex::default(), made: Arc::default(), painted: Arc::default() }
    }

    /// `art/flower/….png` for a page, and begins to paint it. `of` names what it shows.
    /// None if it can't be there, because the painter is away and nothing of it was painted before.
    pub fn picture(&self, of: &str, job: &Job) -> Option<String> {
        let name = job.name();
        let there = self.folder.join(&name).exists();
        if !there && self.painter.stopped() {
            return locked(&self.last).get(of).cloned();
        }
        if !there {
            self.begin(&name, job);
        }
        let picture = format!("art/{name}");
        let mut last = locked(&self.last);
        if last.len() > 5000 {
            last.clear();
        }
        last.insert(of.into(), picture.clone());
        Some(picture)
    }

    /// Makes it some time soon, for later.
    pub fn prepare(&self, job: &Job) {
        let name = job.name();
        if !self.folder.join(&name).exists() {
            drop(self.begin(&name, job));
        }
    }

    fn begin(&self, name: &str, job: &Job) -> watch::Receiver<Option<bool>> {
        let mut busy = locked(&self.busy);
        if let Some(there) = busy.get(name) {
            return there.clone();
        }
        let (tell, told) = watch::channel(None);
        busy.insert(name.into(), told.clone());
        let to = self.folder.join(name);
        let words = to.with_extension("json");
        let ask = json!({"job": job, "to": to});
        let (painter, busy, name, done, job) = (self.painter.clone(), self.busy.clone(), name.to_owned(), self.made.clone(), job.clone());
        let (painted, folder) = (self.painted.clone(), self.folder.clone());
        tokio::spawn(async move {
            if let (Some(folder), Ok(text)) = (words.parent(), serde_json::to_vec(&job)) {
                drop(fs::create_dir_all(folder).and_then(|()| fs::write(&words, text)));
            }
            // Once more, for a painter that stopped in the middle.
            let made = painter.ask(ask.clone()).await.is_ok() || painter.ask(ask).await.is_ok();
            locked(&busy).remove(&name);
            tell.send_replace(Some(made));
            if made {
                done.store(true, Ordering::Relaxed);
                if painted.fetch_add(1, Ordering::Relaxed) % LOOK == LOOK - 1 {
                    drop(tokio::task::spawn_blocking(move || tidy(&folder, MOST)).await);
                }
            }
        });
        told
    }

    /// A file by its name, such as `flower/0123456789abcdef.png`.
    pub async fn file(&self, name: &str) -> Answer {
        let Some((kind, job)) = self.known(name) else { return Answer::Gone };
        let file = self.folder.join(name);
        if !file.exists() {
            let told = locked(&self.busy).get(name).cloned();
            let mut told = match (told, job) {
                (Some(told), _) => told,
                (None, Some(job)) => self.begin(name, &job),
                (None, None) => return Answer::Gone,
            };
            // Mint waits 15 seconds for a picture and longer for a song.
            let patience = Duration::from_secs(if kind == "audio/wav" { 45 } else { 13 });
            let made = timeout(patience, told.wait_for(Option::is_some)).await;
            if !made.is_ok_and(|made| made.is_ok_and(|made| *made == Some(true))) {
                return Answer::Failed;
            }
        }
        match tokio::fs::read(&file).await {
            Ok(bytes) => Answer::File(kind, bytes),
            Err(_) => Answer::Failed,
        }
    }

    /// Its type and, if somebody named it once, what it shows.
    fn known(&self, name: &str) -> Option<(&'static str, Option<Job>)> {
        let (folder, file) = name.split_once('/')?;
        let (sum, ending) = file.split_once('.')?;
        let kind = match (folder, ending) {
            ("bed" | "flower" | "bouquet" | "cover", "png") => "image/png",
            ("sound", "wav") => "audio/wav",
            _ => return None,
        };
        if sum.len() != 16 || !sum.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let words = fs::read(self.folder.join(folder).join(format!("{sum}.json"))).ok();
        let job = words.and_then(|words| serde_json::from_slice::<Job>(&words).ok()).filter(|job| job.name() == name);
        Some((kind, job))
    }

    /// For a file that everybody may ask for at any time, such as a cover.
    pub async fn make(&self, job: &Job) -> Answer {
        self.prepare(job);
        self.file(&job.name()).await
    }

    pub fn tidy(&self) {
        tidy(&self.folder, MOST);
    }
}

/// Throws away what nobody looked at for a long time, and the oldest of what is too much. Covers and sounds stay.
fn tidy(folder: &Path, most: u64) {
    let mut files = Vec::new();
    for folder in ["bed", "flower", "bouquet"].map(|name| folder.join(name)) {
        for file in fs::read_dir(folder).into_iter().flatten().flatten() {
            let Ok(about) = file.metadata() else { continue };
            files.push((about.modified().unwrap_or(SystemTime::UNIX_EPOCH), about.len(), file.path()));
        }
    }
    files.sort_by_key(|(then, ..)| Reverse(*then));
    let mut size = 0;
    for (then, bytes, file) in files {
        size += bytes;
        if size > most || SystemTime::now().duration_since(then).is_ok_and(|age| age > OLD) {
            drop(fs::remove_file(file));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_never_fill_the_disk() {
        let folder = std::env::temp_dir().join(format!("song-garden-art-{}", std::process::id()));
        drop(fs::remove_dir_all(&folder));
        let make = |name: &str, days: u64| {
            let file = folder.join(name);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(&file, [0; 100]).unwrap();
            fs::File::open(&file).unwrap().set_modified(SystemTime::now() - Duration::from_secs(days * 24 * 3600)).unwrap();
        };
        for (name, days) in [("flower/new.png", 0), ("bed/newer.png", 1), ("bouquet/older.png", 2), ("flower/old.png", 41), ("cover/album.png", 90)] {
            make(name, days);
        }
        let left = || ["flower/new.png", "bed/newer.png", "bouquet/older.png", "flower/old.png", "cover/album.png"].map(|name| folder.join(name).exists());
        tidy(&folder, 1000);
        assert_eq!(left(), [true, true, true, false, true]);
        tidy(&folder, 250);
        assert_eq!(left(), [true, true, false, false, true]);
        drop(fs::remove_dir_all(&folder));
    }
}
