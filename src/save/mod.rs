//! Saving progress between launches.
//!
//! The game keeps everything it saves in one [`Save`] resource (a [`SaveData`]). Game code just
//! changes that resource; the [`SavePlugin`] notices the change (Bevy's change detection tracks
//! when a resource is borrowed mutably) and writes the whole thing out, at most once a frame,
//! in the `Last` schedule so every change made during the frame is included.
//!
//! The data is written as [RON](https://github.com/ron-rs/ron) text: on the desktop to a file
//! (see [`native`]), in the browser to `localStorage` (see [`web`]).
use bevy::prelude::*;
use ron::ser::PrettyConfig;

use crate::progress::{SAVE_VERSION, SaveData};

#[cfg(not(target_family = "wasm"))]
pub mod native;
#[cfg(target_family = "wasm")]
pub mod web;

/// Everything saved between launches. Change it and the [`SavePlugin`] writes it out.
#[derive(Resource, Debug, Default)]
pub struct Save(pub SaveData);

/// Present when loading had to set unreadable data aside; the menu shows it.
#[derive(Resource, Debug, Clone)]
pub struct SaveNotice(pub String);

/// What loading found.
#[derive(Debug)]
pub struct Loaded {
    pub data: SaveData,
    /// A message for the player when something was set aside.
    pub notice: Option<String>,
    /// `false` if the old data couldn't be moved out of the way. Then nothing is written this
    /// session, so the old data can't be overwritten.
    pub can_write: bool,
}

/// The save as RON text.
pub fn to_ron(data: &SaveData) -> String {
    ron::ser::to_string_pretty(data, PrettyConfig::default()).expect("save data serialises")
}

/// Reads RON text written by [`to_ron`]. Refuses saves from a newer version of the game.
pub fn parse(text: &str) -> Result<SaveData, String> {
    let data: SaveData = ron::from_str(text).map_err(|e| e.to_string())?;
    if data.version > SAVE_VERSION {
        return Err(format!(
            "save version {} is newer than this game understands ({SAVE_VERSION})",
            data.version
        ));
    }
    Ok(data)
}

/// Whether writing is allowed this session (see [`Loaded::can_write`]).
#[derive(Resource, Debug, Clone, Copy)]
struct SaveWritable(bool);

/// Loads the save at startup and writes it whenever [`Save`] changes.
///
/// Added by [`crate::run`] only: headless tests use `GamePlugin`'s empty [`Save`] and never
/// touch the real save.
pub struct SavePlugin;

impl Plugin for SavePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreStartup, load_save)
            .add_systems(Last, write_save);
    }
}

fn load_save(mut commands: Commands) {
    #[cfg(not(target_family = "wasm"))]
    let loaded = match native::save_path() {
        Some(path) => {
            info!("Save file: {}", path.display());
            native::load_from(&path)
        }
        None => Loaded {
            data: SaveData::default(),
            notice: Some("No folder to save in was found; progress won't be saved.".into()),
            can_write: false,
        },
    };
    #[cfg(target_family = "wasm")]
    let loaded = web::load();

    if let Some(notice) = loaded.notice {
        warn!("{notice}");
        commands.insert_resource(SaveNotice(notice));
    }
    commands.insert_resource(SaveWritable(loaded.can_write));
    commands.insert_resource(Save(loaded.data));
}

fn write_save(save: Res<Save>, writable: Option<Res<SaveWritable>>) {
    // Skip the frame the save was loaded (that "change" is just the load itself).
    if !save.is_changed() || save.is_added() || !writable.is_some_and(|w| w.0) {
        return;
    }
    #[cfg(not(target_family = "wasm"))]
    if let Some(path) = native::save_path()
        && let Err(e) = native::store_to(&path, &save.0)
    {
        warn!("Couldn't save to {}: {e}", path.display());
    }
    #[cfg(target_family = "wasm")]
    web::store(&save.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::progress::{SaveData, StarGoals};

    #[test]
    fn save_round_trips_through_ron() {
        let mut data = SaveData::default();
        data.add_profile("Sam").unwrap();
        data.add_profile("Kim").unwrap();
        let goals = StarGoals {
            coins: 3,
            time: 20.0,
            time_hard: 35.0,
        };
        data.record_win("original/01_first_roll.map", "Sam", goals, 36.5, 3);
        data.record_win("original/01_first_roll.map", "Kim", goals, 21.25, 2);
        assert_eq!(parse(&to_ron(&data)), Ok(data));
    }

    #[test]
    fn saves_from_before_putt_still_load() {
        let mut data = SaveData::default();
        data.add_profile("Sam").unwrap();
        let text = to_ron(&data);
        let start = text.find("    putt: (").expect("putt is saved");
        let old = format!("{})", &text[..start]);
        assert_eq!(parse(&old), Ok(data));
    }

    #[test]
    fn saves_with_a_time_limit_still_load() {
        // Saves from the previous build kept each level's time limit in its record; it now
        // comes from the level set, and the extra field is ignored.
        let mut data = SaveData::default();
        data.add_profile("Sam").unwrap();
        data.record_win(
            "original/01_first_roll.map",
            "Sam",
            StarGoals::default(),
            36.5,
            3,
        );
        let old = to_ron(&data).replace("per_profile:", "time_limit: Some(60.0), per_profile:");
        assert!(old.contains("time_limit"));
        assert_eq!(parse(&old), Ok(data));
    }

    #[test]
    fn newer_version_is_refused() {
        let text = to_ron(&SaveData::default()).replace("version: 1", "version: 2");
        assert!(text.contains("version: 2"));
        assert!(parse(&text).is_err());
    }
}
