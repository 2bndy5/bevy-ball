//! The browser save: the same RON text, kept in `localStorage` under `bevy-ball/save`.
//!
//! `localStorage` is a small key-value store each website gets; it survives page reloads.
//! One `setItem` call replaces a value whole, so no lock or temporary copy is needed.
use super::{Loaded, parse, to_ron};
use crate::progress::SaveData;

const KEY: &str = "bevy-ball/save";

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

/// Reads the save. Unreadable data is copied to `bevy-ball/save.bad` (or `.bad.1`, ...)
/// before starting fresh.
pub fn load() -> Loaded {
    let Some(storage) = storage() else {
        return Loaded {
            data: SaveData::default(),
            notice: Some("This browser has no storage for saves; progress won't be saved.".into()),
            can_write: false,
        };
    };
    let Some(text) = storage.get_item(KEY).ok().flatten() else {
        return Loaded {
            data: SaveData::default(),
            notice: None,
            can_write: true,
        };
    };
    match parse(&text) {
        Ok(data) => Loaded {
            data,
            notice: None,
            can_write: true,
        },
        Err(problem) => {
            let bad = (0..)
                .map(|n| match n {
                    0 => format!("{KEY}.bad"),
                    n => format!("{KEY}.bad.{n}"),
                })
                .find(|key| storage.get_item(key).ok().flatten().is_none())
                .expect("some .bad key is free");
            let kept = storage.set_item(&bad, &text).is_ok();
            Loaded {
                data: SaveData::default(),
                notice: Some(if kept {
                    format!(
                        "Couldn't read the saved progress ({problem}); started fresh. The old data was kept as {bad}."
                    )
                } else {
                    format!(
                        "Couldn't read the saved progress ({problem}); progress won't be saved this time."
                    )
                }),
                can_write: kept,
            }
        }
    }
}

/// Writes the save.
pub fn store(data: &SaveData) {
    if let Some(storage) = storage()
        && storage.set_item(KEY, &to_ron(data)).is_err()
    {
        bevy::log::warn!("Couldn't save progress to localStorage");
    }
}
