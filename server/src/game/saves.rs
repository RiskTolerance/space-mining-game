//! The saved expedition: one slot, one JSON file. The game loop hands a
//! [`Save`] over after each step of the campaign, and a thread of its own
//! encodes and writes it, so no tick waits for the disk. Each write goes to a
//! file beside the save and takes its place in one rename, so a server that
//! stops half way leaves the last whole save.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tracing::{error, info, warn};

use super::campaign::{Campaign, CampaignError};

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

/// Reads the save at `path` and starts the writer for the ones to come.
///
/// A save that can't be read is set aside under another name, and the server
/// starts a new expedition. If the save can't even be moved, nothing is
/// written over it: the game then runs without saving.
pub fn open(path: PathBuf) -> (Option<Save>, Option<(Saver, Writer)>) {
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
                return (None, None);
            }
        },
    };
    let (queue, saves) = mpsc::channel();
    let write = move || write_saves(&path, &saves);
    match thread::Builder::new().name("saves".into()).spawn(write) {
        Ok(thread) => (save, Some((Saver { queue }, Writer { thread }))),
        Err(err) => {
            error!(%err, "couldn't start the save writer: this game won't be saved");
            (save, None)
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
fn write_saves(path: &Path, saves: &mpsc::Receiver<Save>) {
    while let Ok(save) = saves.recv() {
        let newest = saves.try_iter().last().unwrap_or(save);
        if let Err(err) = write(path, &newest.to_json()) {
            error!(path = %path.display(), %err, "couldn't save the expedition");
        }
    }
}

fn write(path: &Path, json: &str) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(".new");
    let new = path.with_file_name(name);
    let mut file = File::create(&new)?;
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
        Save { belt_seed, quota_scale: 1.0, campaign: Campaign::starting_at(StageId::MidBelt) }
    }

    #[test]
    fn the_last_save_handed_over_is_the_one_loaded() {
        let folder = folder("round-trip");
        let path = folder.join("deeper/campaign.json");
        let (none, saving) = open(path.clone());
        let (saver, writer) = saving.unwrap();
        assert_eq!(none, None, "there is nothing to load yet");
        for seed in 1..=20 {
            saver.save(sample(seed));
        }
        drop(saver);
        writer.finish();
        let (loaded, _saving) = open(path.clone());
        assert_eq!(loaded, Some(sample(20)));
        let files: Vec<_> = fs::read_dir(path.parent().unwrap()).unwrap().map(|f| f.unwrap().file_name()).collect();
        assert_eq!(files, ["campaign.json"], "nothing half-written is left behind");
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
            let (loaded, saving) = open(path.clone());
            assert_eq!(loaded, None, "{text:?}");
            let (saver, writer) = saving.expect("the new expedition is saved");
            saver.save(sample(2));
            drop(saver);
            writer.finish();
            assert_eq!(open(path.clone()).0, Some(sample(2)));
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
        let (loaded, saving) = open(folder.join("file/campaign.json"));
        assert!(loaded.is_none() && saving.is_none());
        fs::remove_dir_all(folder).unwrap();
    }
}
