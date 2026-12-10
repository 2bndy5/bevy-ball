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
pub mod level;
pub mod minigames;
pub mod state;
pub mod tilt;

use avian3d::prelude::*;
use input::PlayerInputPlugin;
use level::LevelPlugin;
use state::StatePlugin;

/// The command-line flag that writes TrenchBroom's game config for bevy-ball, then exits.
pub const WRITE_TRENCHBROOM_CONFIG_FLAG: &str = "--write-trenchbroom-config";

/// Opens the game window and runs the game until it is closed.
pub fn run() {
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "bevy-ball".into(),
            // On the web, size the canvas to its parent element (see wasm/index.html).
            fit_canvas_to_parent: true,
            ..default()
        }),
        ..default()
    }))
    // Avian's physics; it steps in Bevy's fixed-timestep schedules.
    .add_plugins(PhysicsPlugins::default())
    .add_plugins((LevelPlugin, GamePlugin))
    .add_systems(Startup, spawn_overview_camera);

    #[cfg(not(target_family = "wasm"))]
    if std::env::args().any(|arg| arg == WRITE_TRENCHBROOM_CONFIG_FLAG) {
        use bevy_trenchbroom::config::WriteTrenchBroomConfigOnStartPlugin;
        // Write TrenchBroom's game config (entity definitions, textures folder, scale) into
        // TrenchBroom's user folder, then quit. Run via `nur trenchbroom`.
        app.add_systems(
            Startup,
            (
                WriteTrenchBroomConfigOnStartPlugin::write,
                |mut exit: MessageWriter<AppExit>| {
                    exit.write(AppExit::Success);
                },
            )
                .chain(),
        );
    }

    #[cfg(not(target_family = "wasm"))]
    if let Ok(path) = std::env::var("BEVY_BALL_SCREENSHOT") {
        app.insert_resource(dev::ScreenshotThenExit {
            path,
            after_secs: std::env::var("BEVY_BALL_SCREENSHOT_AFTER")
                .ok()
                .and_then(|secs| secs.parse().ok())
                .unwrap_or(5.0),
            taken: false,
        })
        .add_systems(Update, dev::screenshot_then_exit);
    }

    app.run();
}

/// Development helpers.
#[cfg(not(target_family = "wasm"))]
mod dev {
    use bevy::{
        prelude::*,
        render::view::screenshot::{Screenshot, save_to_disk},
    };

    /// With `BEVY_BALL_SCREENSHOT=<file.png>` set, the game saves a screenshot after a few
    /// seconds (`BEVY_BALL_SCREENSHOT_AFTER`, default 5) and quits. Handy for checking visuals
    /// from scripts and CI-like runs.
    #[derive(Resource)]
    pub struct ScreenshotThenExit {
        pub path: String,
        pub after_secs: f32,
        pub taken: bool,
    }

    pub fn screenshot_then_exit(
        time: Res<Time>,
        mut state: ResMut<ScreenshotThenExit>,
        mut commands: Commands,
        mut exit: MessageWriter<AppExit>,
    ) {
        let elapsed = time.elapsed_secs();
        if !state.taken && elapsed >= state.after_secs {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(state.path.clone()));
            state.taken = true;
        } else if state.taken && elapsed >= state.after_secs + 1.0 {
            exit.write(AppExit::Success);
        }
    }
}

/// A fixed camera looking down the first level, with a sun.
// TODO(task 5): replaced by the chase camera.
fn spawn_overview_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(0.0, 6.0, 3.0).looking_at(Vec3::new(0.0, 0.0, -5.0), Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight {
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(4.0, 10.0, 2.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

/// The game's logic, minus platform and content plugins (window, rendering, physics, levels).
///
/// Keeping this separate lets tests build the game's logic headlessly with `MinimalPlugins`.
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
