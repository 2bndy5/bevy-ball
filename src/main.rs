//! bevy-ball: an original tilt-the-world ball-rolling game.
//!
//! `main` only assembles the [`App`]. Each feature lives in its own module as a Bevy
//! [`Plugin`], so reading the plugin list below is a quick tour of the game.
use bevy::prelude::*;

// Used by the ball systems in a later commit; until then the functions are only tested.
#[allow(dead_code)]
mod tilt;

fn main() {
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
    fn build(&self, _app: &mut App) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_builds() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, GamePlugin));
        app.update();
    }
}
