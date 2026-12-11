//! The desktop save: a RON file in the platform's data folder.
//!
//! Writes go to `save.ron.tmp` first and are then renamed over `save.ron`. A rename replaces
//! the file in one step, so a crash mid-write leaves the old save intact. Each write also holds
//! an exclusive lock on `save.ron.lock`, so two copies of the game can't interleave writes
//! (running two copies is otherwise unsupported: the last one to save wins).
use std::{
    fs, io,
    path::{Path, PathBuf},
};

use super::{Loaded, parse, to_ron};
use crate::progress::SaveData;

/// Where the save lives: `BEVY_BALL_SAVE` if set (handy for testing without touching the real
/// save), otherwise `save.ron` in the platform's data folder for bevy-ball.
pub fn save_path() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("BEVY_BALL_SAVE") {
        return Some(PathBuf::from(path));
    }
    let dirs = directories::ProjectDirs::from("", "", "bevy-ball")?;
    Some(dirs.data_dir().join("save.ron"))
}

/// `save.ron` → `save.ron.<suffix>`, in the same folder.
fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".");
    name.push(suffix);
    path.with_file_name(name)
}

/// Reads the save. A missing file is a fresh start. An unreadable one is renamed to
/// `save.ron.bad` (or `.bad.1`, `.bad.2`, ... so an older bad file survives too).
pub fn load_from(path: &Path) -> Loaded {
    let fresh = |notice: Option<String>, can_write| Loaded {
        data: SaveData::default(),
        notice,
        can_write,
    };
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return fresh(None, true),
        Err(e) => {
            return fresh(
                Some(format!(
                    "Couldn't read the save file ({e}); progress won't be saved this time."
                )),
                false,
            );
        }
    };
    let problem = match parse(&text) {
        Ok(data) => {
            return Loaded {
                data,
                notice: None,
                can_write: true,
            };
        }
        Err(problem) => problem,
    };
    let bad = (0..)
        .map(|n| match n {
            0 => sibling(path, "bad"),
            n => sibling(path, &format!("bad.{n}")),
        })
        .find(|candidate| !candidate.exists())
        .expect("some .bad name is free");
    let bad_name = bad.file_name().unwrap_or_default().to_string_lossy();
    match fs::rename(path, &bad) {
        Ok(()) => fresh(
            Some(format!(
                "Couldn't read the save file ({problem}); started fresh. \
                 The old file was kept as {bad_name}."
            )),
            true,
        ),
        Err(e) => fresh(
            Some(format!(
                "Couldn't read the save file ({problem}) or move it aside ({e}); \
                 progress won't be saved this time."
            )),
            false,
        ),
    }
}

/// Writes the save: lock, write `save.ron.tmp`, flush to disk, rename over `save.ron`, unlock.
pub fn store_to(path: &Path, data: &SaveData) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(sibling(path, "lock"))?;
    // Blocks until no other copy of the game is writing. Released when `lock` is dropped.
    lock.lock()?;
    let tmp = sibling(path, "tmp");
    let file = fs::File::create(&tmp)?;
    io::Write::write_all(&mut &file, to_ron(data).as_bytes())?;
    file.sync_all()?;
    drop(file);
    fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf, sync::mpsc, thread, time::Duration};

    use super::*;
    use crate::progress::SaveData;

    /// A fresh, empty folder for one test, and the save file path inside it.
    fn temp_save(test: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("bevy-ball-test-{test}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir.join("save.ron")
    }

    fn sample() -> SaveData {
        let mut data = SaveData::default();
        data.add_profile("Sam").unwrap();
        data
    }

    #[test]
    fn missing_file_starts_empty() {
        let loaded = load_from(&temp_save("missing"));
        assert_eq!(loaded.data, SaveData::default());
        assert_eq!(loaded.notice, None);
        assert!(loaded.can_write);
    }

    #[test]
    fn store_then_load_returns_the_same_data() {
        let path = temp_save("round-trip");
        store_to(&path, &sample()).unwrap();
        assert_eq!(load_from(&path).data, sample());
        assert!(
            !sibling(&path, "tmp").exists(),
            "temporary file left behind"
        );
    }

    #[test]
    fn unreadable_save_is_kept_aside() {
        let path = temp_save("unreadable");
        fs::write(&path, "not ron").unwrap();
        let loaded = load_from(&path);
        assert_eq!(loaded.data, SaveData::default());
        assert!(loaded.notice.unwrap().contains("save.ron.bad"));
        assert!(loaded.can_write);
        assert_eq!(
            fs::read_to_string(sibling(&path, "bad")).unwrap(),
            "not ron"
        );
        assert!(!path.exists());
    }

    #[test]
    fn second_bad_save_does_not_clobber_the_first() {
        let path = temp_save("two-bad");
        fs::write(&path, "first bad").unwrap();
        load_from(&path);
        fs::write(&path, "second bad").unwrap();
        let notice = load_from(&path).notice.unwrap();
        assert!(notice.contains("save.ron.bad.1"), "{notice}");
        assert_eq!(
            fs::read_to_string(sibling(&path, "bad")).unwrap(),
            "first bad"
        );
        assert_eq!(
            fs::read_to_string(sibling(&path, "bad.1")).unwrap(),
            "second bad"
        );
    }

    #[test]
    fn store_waits_for_the_lock() {
        let path = temp_save("lock");
        fs::write(sibling(&path, "lock"), "").unwrap();
        // Another "copy of the game" holds the lock...
        let held = fs::OpenOptions::new()
            .write(true)
            .open(sibling(&path, "lock"))
            .unwrap();
        held.lock().unwrap();
        // ...so a store on another thread must wait for it.
        let (done_tx, done_rx) = mpsc::channel();
        let store_path = path.clone();
        let writer = thread::spawn(move || {
            store_to(&store_path, &sample()).unwrap();
            done_tx.send(()).unwrap();
        });
        assert!(
            done_rx.recv_timeout(Duration::from_millis(300)).is_err(),
            "store didn't wait for the lock"
        );
        held.unlock().unwrap();
        done_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        writer.join().unwrap();
        assert_eq!(load_from(&path).data, sample());
    }
}
