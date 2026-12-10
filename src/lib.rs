//! bevy-ball: an original tilt-the-world ball-rolling game.
//!
//! The game is a library crate with a tiny binary (`main.rs`) that calls [`run`]. Being a
//! library lets other targets reuse it: Android builds load the game as a shared library, and
//! `pub` items here aren't flagged as unused while later features are still on their way.
//!
//! Each feature lives in its own module as a Bevy [`Plugin`], so reading [`GamePlugin`] is a
//! quick tour of the game.
use bevy::prelude::*;

pub mod input;
pub mod minigames;
pub mod state;
pub mod tilt;

use input::PlayerInputPlugin;
use state::StatePlugin;

/// Opens the game window and runs the game until it is closed.
pub fn run() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "bevy-ball".into(),
                // On the web, size the canvas to its parent element (see wasm/index.html).
                fit_canvas_to_parent: true,
                ..default()
            }),
            ..default()
        }))
        .add_plugins(GamePlugin)
        .run();
}

/// Everything that makes up the game, minus the platform plugins (window, rendering, audio).
///
/// Keeping this separate from `DefaultPlugins` lets tests build the game's logic headlessly
/// with `MinimalPlugins`.
pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((StatePlugin, PlayerInputPlugin));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_builds() {
        let mut app = App::new();
        // `MinimalPlugins` has no states plugin (`DefaultPlugins` does), so add it here.
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin, GamePlugin));
        app.update();
    }
}
