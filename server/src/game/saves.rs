//! The saved expedition: one slot, one JSON file. The game loop hands a
//! [`Save`] over after each step of the campaign, and a thread of its own
//! encodes and writes it, so no tick waits for the disk. Each write goes to a
//! file beside the save and takes its place in one rename, so a server that
//! stops half way leaves the last whole save. A write that fails is tried
//! again until it works or a newer save replaces it.
//!
//! One server at a time plays an expedition: from reading the save until the
//! last write, the server holds a lock on a second file beside the save.

use std::fs::{self, File, TryLockError};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::bail;
use serde::{Deserialize, Serialize};
use tracing::{error, info, warn};

use super::campaign::{Campaign, CampaignError};
use crate::protocol::{Seat, SeatToken};

/// How long a starting server waits for the one before it to let go of the save.
const LOCK_PATIENCE: Duration = Duration::from_secs(5);
/// How long the writer waits before it tries a failed save again.
const RETRY_AFTER: Duration = Duration::from_secs(5);

/// An expedition as the file holds it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Save {
    /// Lays out the belt of the stop under way, or in the shop of the next.
    pub belt_seed: u64,
    /// The `QUOTA_SCALE` the expedition began with. Every amount in the
    /// campaign is on it, so the expedition keeps it.
    pub quota_scale: f64,
    pub campaign: Campaign,
    /// Where each player sat last, the one who joined last at the end.
    #[serde(default)]
    pub crew: Vec<Place>,
}

/// The seat of a player, kept so that they get the seat back after a lost
/// connection, a reload or a restart of the server.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Place {
    pub token: SeatToken,
    /// Tug number.
    pub tug: u32,
    pub seat: Seat,
    pub slot: u32,
}

impl Save {
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("a save is plain data")
    }

    pub fn from_json(json: &str) -> Result<Self, CampaignError> {
        let save: Save = serde_json::from_str(json).map_err(|e| CampaignError::BadSave(e.to_string()))?;
        if !(save.quota_scale.is_finite() && save.quota_scale > 0.0) {
            return Err(CampaignError::BadSave(format!("quota scale {}", save.quota_scale)));
        }
        Ok(Save { campaign: save.campaign.of_this_version()?, ..save })
    }
}

/// Where the game loop leaves its saves. Dropping it ends the writer.
pub struct Saver {
    queue: mpsc::Sender<Save>,
}

impl Saver {
    pub fn save(&self, save: Save) {
        if self.queue.send(save).is_err() {
            error!("the save writer has stopped; the expedition isn't being saved");
        }
    }
}

/// The thread that writes the saves.
pub struct Writer {
    thread: JoinHandle<()>,
}

impl Writer {
    /// Waits until every save handed over is on disk. Drop the [`Saver`] first.
    pub fn finish(self) {
        if self.thread.join().is_err() {
            error!("the save writer panicked");
        }
    }
}

/// The expedition a file held, and the writer that will replace it. No writer
/// means that this game won't be saved.
pub type Opened = (Option<Save>, Option<(Saver, Writer)>);

/// Reads the save at `path` and starts the writer for the ones to come. Fails
/// if another server is playing the expedition saved there.
///
/// A save that can't be read is set aside under another name, and the server
/// starts a new expedition. If the save can't even be moved, nothing is
/// written over it: the game then runs without saving.
pub fn open(path: PathBuf) -> anyhow::Result<Opened> {
    open_with(path, LOCK_PATIENCE, RETRY_AFTER)
}

fn open_with(path: PathBuf, patience: Duration, retry_after: Duration) -> anyhow::Result<Opened> {
    let lock = lock(&path, patience)?;
    let save = match read(&path) {
        Ok(Some(save)) => {
            info!(path = %path.display(), "expedition loaded");
            Some(save)
        }
        Ok(None) => {
            info!(path = %path.display(), "no saved expedition; starting a new one");
            None
        }
        Err(reason) => match set_aside(&path) {
            Ok(aside) => {
                warn!(path = %path.display(), aside = %aside.display(), reason, "couldn't read the saved expedition: set it aside and starting a new one");
                None
            }
            Err(err) => {
                error!(path = %path.display(), reason, %err, "couldn't read the saved expedition nor set it aside: this game won't be saved");
                return Ok((None, None));
            }
        },
    };
    let (queue, saves) = mpsc::channel();
    let write = move || {
        // The thread's end lets go of the save, once everything is written.
        let _lock = lock;
        write_saves(&path, &saves, retry_after);
    };
    Ok(match thread::Builder::new().name("saves".into()).spawn(write) {
        Ok(thread) => (save, Some((Saver { queue }, Writer { thread }))),
        Err(err) => {
            error!(%err, "couldn't start the save writer: this game won't be saved");
            (save, None)
        }
    })
}

/// Locks the file beside the save at `path`, waiting up to `patience` for a
/// server that is stopping. The lock lasts as long as the returned file is
/// open, so a server that crashes lets go too. The lock file itself stays.
///
/// Returns `None` where no lock can be had, as in a folder that can't be
/// written or on a disk without locks: the server then plays without one.
fn lock(path: &Path, patience: Duration) -> anyhow::Result<Option<File>> {
    let unlocked = |err: io::Error| {
        warn!(path = %path.display(), %err, "couldn't lock the saved expedition: make sure no other server uses it");
        Ok(None)
    };
    let file = match create(&beside(path, ".lock")) {
        Ok(file) => file,
        Err(err) => return unlocked(err),
    };
    let deadline = Instant::now() + patience;
    let mut waiting = false;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Some(file)),
            Err(TryLockError::Error(err)) => return unlocked(err),
            Err(TryLockError::WouldBlock) if Instant::now() >= deadline => bail!(
                "another server is playing the expedition saved in {}. Stop that server, or set CAMPAIGN_SAVE to \
                 another file for this one",
                std::path::absolute(path).unwrap_or_else(|_| path.into()).display()
            ),
            Err(TryLockError::WouldBlock) => {
                if !waiting {
                    info!(path = %path.display(), "another server holds the saved expedition; waiting for it to stop");
                }
                waiting = true;
                thread::sleep(Duration::from_millis(50));
            }
        }
    }
}

/// The save at `path`, `None` if there is no file, or why it can't be read.
fn read(path: &Path) -> Result<Option<Save>, String> {
    match fs::read_to_string(path) {
        Ok(json) => Save::from_json(&json).map(Some).map_err(|err| match err {
            CampaignError::BadSave(reason) => reason,
            other => format!("{other:?}"),
        }),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err.to_string()),
    }
}

/// Renames the file at `path` to a name no file has yet, and returns that name.
fn set_aside(path: &Path) -> io::Result<PathBuf> {
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let aside = (0..)
        .map(|n| if n == 0 { String::new() } else { format!("-{n}") })
        .map(|again| path.with_file_name(format!("{stem}.unreadable-{seconds}{again}.json")))
        .find(|aside| !aside.exists())
        .expect("some name is free");
    fs::rename(path, &aside)?;
    Ok(aside)
}

/// Writes each save as it comes, skipping any that a newer one has overtaken.
/// A save that can't be written is kept and tried again every `retry_after`,
/// and once more when the server stops.
fn write_saves(path: &Path, saves: &mpsc::Receiver<Save>, retry_after: Duration) {
    let mut unsaved: Option<Save> = None;
    loop {
        let next = match unsaved {
            None => saves.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(_) => saves.recv_timeout(retry_after),
        };
        let stopping = next == Err(RecvTimeoutError::Disconnected);
        let failing = unsaved.is_some();
        let Some(newest) = saves.try_iter().last().or(next.ok()).or(unsaved.take()) else { return };
        match write(path, &newest.to_json()) {
            Ok(()) if failing => info!(path = %path.display(), "the expedition is saved again"),
            Ok(()) => {}
            Err(err) => {
                if stopping {
                    error!(path = %path.display(), %err, "couldn't save the expedition's last changes: they are lost");
                } else if !failing {
                    error!(path = %path.display(), %err, "couldn't save the expedition: trying again until it works");
                }
                unsaved = Some(newest);
            }
        }
        if stopping {
            return;
        }
    }
}

/// The file beside `path` with `ending` added to its name.
fn beside(path: &Path, ending: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(ending);
    path.with_file_name(name)
}

/// Creates the file at `path`, and its folder if there is none.
fn create(path: &Path) -> io::Result<File> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    File::create(path)
}

fn write(path: &Path, json: &str) -> io::Result<()> {
    let new = beside(path, ".new");
    let mut file = create(&new)?;
    file.write_all(json.as_bytes())?;
    file.sync_all()?;
    fs::rename(&new, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::campaign::StageId;

    /// A folder of the test's own, emptied first.
    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("space-sim-saves-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    fn sample(belt_seed: u64) -> Save {
        Save { belt_seed, quota_scale: 1.0, campaign: Campaign::starting_at(StageId::MidBelt), crew: Vec::new() }
    }

    #[test]
    fn the_last_save_handed_over_is_the_one_loaded() {
        let folder = folder("round-trip");
        let path = folder.join("deeper/campaign.json");
        let (none, saving) = open(path.clone()).unwrap();
        let (saver, writer) = saving.unwrap();
        assert_eq!(none, None, "there is nothing to load yet");
        for seed in 1..=20 {
            saver.save(sample(seed));
        }
        drop(saver);
        writer.finish();
        let (loaded, _saving) = open(path.clone()).unwrap();
        assert_eq!(loaded, Some(sample(20)));
        let mut files: Vec<_> = fs::read_dir(path.parent().unwrap()).unwrap().map(|f| f.unwrap().file_name()).collect();
        files.sort();
        assert_eq!(files, ["campaign.json", "campaign.json.lock"], "nothing half-written is left behind");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_save_that_cant_be_read_is_set_aside_and_never_lost() {
        let folder = folder("unreadable");
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join("campaign.json");
        let version = |n: u32| sample(1).to_json().replace("\"version\": 4", &format!("\"version\": {n}"));
        let (older, newer) = (version(3), version(5));
        assert!(older != newer);
        for (i, text) in ["{ half a sa", "", "null", &older, &newer].into_iter().enumerate() {
            fs::write(&path, text).unwrap();
            let (loaded, saving) = open(path.clone()).unwrap();
            assert_eq!(loaded, None, "{text:?}");
            let (saver, writer) = saving.expect("the new expedition is saved");
            saver.save(sample(2));
            drop(saver);
            writer.finish();
            assert_eq!(open(path.clone()).unwrap().0, Some(sample(2)));
            let aside: Vec<PathBuf> = fs::read_dir(&folder).unwrap().map(|f| f.unwrap().path()).collect();
            let kept = aside.iter().filter(|p| p.to_string_lossy().contains("campaign.unreadable-")).count();
            assert_eq!(kept, i + 1, "each is kept under its own name: {aside:?}");
            assert!(aside.iter().any(|p| fs::read_to_string(p).unwrap() == text));
        }
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_save_that_cant_be_moved_is_never_written_over() {
        // A path whose parent is a file can be neither read nor renamed.
        let folder = folder("stuck");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("file"), "").unwrap();
        let (loaded, saving) = open(folder.join("file/campaign.json")).unwrap();
        assert!(loaded.is_none() && saving.is_none());
        fs::remove_dir_all(folder).unwrap();
    }

    /// Waits up to ten seconds for the save at `path` to be `save`.
    fn comes_to_hold(path: &Path, save: &Save) -> bool {
        (0..1000).any(|_| {
            thread::sleep(Duration::from_millis(10));
            read(path).is_ok_and(|held| held.as_ref() == Some(save))
        })
    }

    #[test]
    fn only_one_server_at_a_time_plays_an_expedition() {
        let folder = folder("two-servers");
        let path = folder.join("campaign.json");
        let (_, saving) = open(path.clone()).unwrap();
        let (saver, writer) = saving.unwrap();
        saver.save(sample(1));

        let refused = open_with(path.clone(), Duration::from_millis(100), RETRY_AFTER);
        let message = refused.err().expect("the save is taken").to_string();
        assert!(message.contains(path.to_str().unwrap()) && message.contains("CAMPAIGN_SAVE"), "{message}");

        // One that restarts waits for the server before it, and has its last save.
        let stopping = thread::spawn(move || {
            thread::sleep(Duration::from_millis(200));
            saver.save(sample(2));
            drop(saver);
            writer.finish();
        });
        let (loaded, saving) = open(path.clone()).unwrap();
        assert_eq!(loaded, Some(sample(2)));
        stopping.join().unwrap();
        drop(saving);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_save_that_fails_is_written_once_the_disk_allows() {
        let folder = folder("retry");
        let path = folder.join("campaign.json");
        // A folder where the new file should go stops every write.
        let block = beside(&path, ".new");
        let (_, saving) = open_with(path.clone(), LOCK_PATIENCE, Duration::from_millis(20)).unwrap();
        let (saver, writer) = saving.unwrap();
        fs::create_dir_all(&block).unwrap();
        saver.save(sample(1));
        saver.save(sample(2));
        thread::sleep(Duration::from_millis(200));
        assert_eq!(read(&path), Ok(None));
        fs::remove_dir(&block).unwrap();
        assert!(comes_to_hold(&path, &sample(2)), "nothing new was saved meanwhile");

        // A server that stops tries once more, however long it would have waited.
        drop(saver);
        writer.finish();
        let (_, saving) = open_with(path.clone(), LOCK_PATIENCE, Duration::from_secs(3600)).unwrap();
        let (saver, writer) = saving.unwrap();
        fs::create_dir_all(&block).unwrap();
        saver.save(sample(3));
        thread::sleep(Duration::from_millis(200));
        fs::remove_dir(&block).unwrap();
        drop(saver);
        writer.finish();
        assert_eq!(read(&path), Ok(Some(sample(3))));
        fs::remove_dir_all(folder).unwrap();
    }
}
