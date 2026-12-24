//! bevy-ball: an original tilt-the-world ball-rolling game.
//!
//! The game is a library crate with a tiny binary (`main.rs`) that calls [`run`]. Being a
//! library lets other targets reuse it: Android builds load the game as a shared library, and
//! `pub` items here aren't flagged as unused while later features are still on their way.
//!
//! Each feature lives in its own module as a Bevy [`Plugin`], so reading [`GamePlugin`] is a
//! quick tour of the game.
use bevy::prelude::*;

pub mod abilities;
pub mod action_hud;
pub mod actions;
pub mod ball;
pub mod camera;
pub mod font;
pub mod hud;
pub mod icons;
pub mod input;
pub mod level;
pub mod machines;
pub mod menu;
pub mod minigames;
pub mod motion;
pub mod party;
pub mod progress;
pub mod save;
pub mod state;
pub mod tilt;
pub mod ui;

use avian3d::prelude::*;
use ball::BallPlugin;
use camera::CameraPlugin;
use hud::HudPlugin;
use input::PlayerInputPlugin;
use level::LevelPlugin;
use minigames::{original::OriginalPlugin, putt::PuttPlugin};
use state::StatePlugin;
use tilt::TiltPlugin;

/// The command-line flag that writes TrenchBroom's game config for bevy-ball, then exits.
pub const WRITE_TRENCHBROOM_CONFIG_FLAG: &str = "--write-trenchbroom-config";

/// Opens the game window and runs the game until it is closed.
pub fn run() {
    // (Only the desktop-only `BEVY_BALL_WINDOW` switch below changes it.)
    #[cfg_attr(target_family = "wasm", allow(unused_mut))]
    let mut window = Window {
        title: "bevy-ball".into(),
        // On the web, size the canvas to its parent element (see wasm/index.html).
        fit_canvas_to_parent: true,
        ..default()
    };
    // For development: `BEVY_BALL_WINDOW=1280x400` sets the window size (e.g. to check how
    // the results screen copes with a short window).
    #[cfg(not(target_family = "wasm"))]
    if let Some((width, height)) = std::env::var("BEVY_BALL_WINDOW")
        .ok()
        .and_then(|size| dev::parse_size(&size))
    {
        window.resolution = (width, height).into();
    }
    #[cfg_attr(target_family = "wasm", allow(unused_mut))]
    let mut asset_plugin = AssetPlugin::default();
    #[cfg(not(target_family = "wasm"))]
    if let (Ok(exe), Ok(work_dir)) = (std::env::current_exe(), std::env::current_dir())
        && let Some(exe_dir) = exe.parent()
    {
        let env_root_set = std::env::var_os("BEVY_ASSET_ROOT").is_some()
            || std::env::var_os("CARGO_MANIFEST_DIR").is_some();
        if let Some(folder) = asset_folder_fallback(exe_dir, &work_dir, env_root_set) {
            // An absolute path replaces Bevy's base folder rather than joining onto it.
            asset_plugin.file_path = folder.to_string_lossy().into_owned();
        }
    }
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(window),
                ..default()
            })
            .set(asset_plugin),
    )
    // Avian's physics; it steps in Bevy's fixed-timestep schedules. The hooks smooth the seams
    // between floor blocks for rolling balls (see `BallContactHooks`).
    .add_plugins(PhysicsPlugins::default().with_collision_hooks::<ball::BallContactHooks>())
    .add_plugins((
        font::FontPlugin,
        LevelPlugin,
        machines::MachinePlugin,
        save::SavePlugin,
        GamePlugin,
        ball::ball_assets_plugin,
    ))
    .add_systems(Startup, spawn_sun);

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

    #[cfg(not(target_family = "wasm"))]
    if let Some(tilt) = std::env::var("BEVY_BALL_DEV_TILT")
        .ok()
        .and_then(|v| dev::parse_tilt(&v))
    {
        app.insert_resource(dev::ForcedTilt(tilt))
            .add_systems(PreUpdate, dev::force_tilt.after(input::read_player_input));
    }

    // For development: `BEVY_BALL_DEV_SCREEN=stats` (see `dev::parse_screen` for the others)
    // opens the menu on that screen, the first time only.
    #[cfg(not(target_family = "wasm"))]
    if let Some((screen, kind)) = std::env::var("BEVY_BALL_DEV_SCREEN")
        .ok()
        .and_then(|name| dev::parse_screen(&name))
    {
        app.insert_resource(menu::MenuGame(kind)).add_systems(
            OnEnter(state::AppState::Menu),
            move |mut done: Local<bool>, mut next: ResMut<NextState<state::MenuScreen>>| {
                if !*done {
                    *done = true;
                    next.set(screen);
                }
            },
        );
    }

    app.run();
}

/// Where to load assets from when Bevy's own choice would miss them.
///
/// Bevy looks in `BEVY_ASSET_ROOT`, else `CARGO_MANIFEST_DIR` (set by `cargo run`), else the
/// folder holding the executable; never the working folder. Release builds ship `assets/`
/// beside the executable, but a dev build started outside cargo (say, from Steam, to use its
/// controller support) lives in `target/debug/` with no assets there. In that case, if the
/// working folder has an `assets/` folder, use it.
#[cfg(not(target_family = "wasm"))]
fn asset_folder_fallback(
    exe_dir: &std::path::Path,
    work_dir: &std::path::Path,
    env_root_set: bool,
) -> Option<std::path::PathBuf> {
    let candidate = work_dir.join("assets");
    (!env_root_set && !exe_dir.join("assets").is_dir() && candidate.is_dir()).then_some(candidate)
}

/// Development helpers.
#[cfg(not(target_family = "wasm"))]
mod dev {
    use bevy::{
        prelude::*,
        render::view::screenshot::{Screenshot, save_to_disk},
    };

    use crate::{minigames::MiniGameKind, state::MenuScreen};

    /// With `BEVY_BALL_SCREENSHOT=<file.png>` set, the game saves a screenshot after a few
    /// seconds (`BEVY_BALL_SCREENSHOT_AFTER`, default 5) and quits. Handy for checking visuals
    /// from scripts and CI-like runs.
    #[derive(Resource)]
    pub struct ScreenshotThenExit {
        pub path: String,
        pub after_secs: f32,
        pub taken: bool,
    }

    /// With `BEVY_BALL_DEV_TILT=x,y` set, player 0's tilt is held at that value, for checking
    /// how the ball and camera respond without touching the controls.
    #[derive(Resource)]
    pub struct ForcedTilt(pub Vec2);

    /// The menu screen a `BEVY_BALL_DEV_SCREEN` value names, and the mini-game it's for.
    pub fn parse_screen(value: &str) -> Option<(MenuScreen, MiniGameKind)> {
        match value {
            "home" => Some((MenuScreen::Home, MiniGameKind::Original)),
            "original" => Some((MenuScreen::Game, MiniGameKind::Original)),
            "putt" => Some((MenuScreen::Game, MiniGameKind::Putt)),
            "stats" => Some((MenuScreen::Stats, MiniGameKind::Original)),
            "profiles" => Some((MenuScreen::Profiles, MiniGameKind::Original)),
            "party" => Some((MenuScreen::Party, MiniGameKind::Putt)),
            _ => None,
        }
    }

    /// `"1280x400"` → `(1280, 400)`.
    pub fn parse_size(value: &str) -> Option<(u32, u32)> {
        let (width, height) = value.split_once('x')?;
        Some((width.trim().parse().ok()?, height.trim().parse().ok()?))
    }

    pub fn parse_tilt(value: &str) -> Option<Vec2> {
        let (x, y) = value.split_once(',')?;
        Some(Vec2::new(x.trim().parse().ok()?, y.trim().parse().ok()?))
    }

    pub fn force_tilt(forced: Res<ForcedTilt>, mut inputs: Query<&mut crate::input::TiltInput>) {
        for mut input in &mut inputs {
            input.tilt = forced.0;
        }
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

/// Sunlight, with shadows (they help judge where the ball is).
fn spawn_sun(mut commands: Commands) {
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
        app.add_plugins((
            StatePlugin,
            PlayerInputPlugin,
            actions::ActionsPlugin,
            TiltPlugin,
            BallPlugin,
            abilities::AbilitiesPlugin,
            CameraPlugin,
            OriginalPlugin,
            PuttPlugin,
            HudPlugin,
            action_hud::ActionHudPlugin,
            ui::UiPlugin,
            menu::MenuPlugin,
        ))
        // An empty save; `SavePlugin` (desktop/web only) replaces it with the stored one.
        .init_resource::<save::Save>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn assets_fall_back_to_the_working_folder() {
        let root = std::env::temp_dir().join("bevy-ball-test-asset-folder");
        let _ = std::fs::remove_dir_all(&root);
        let exe_dir = root.join("target/debug");
        let work_dir = root.join("project");
        std::fs::create_dir_all(&exe_dir).unwrap();
        std::fs::create_dir_all(work_dir.join("assets")).unwrap();

        // Launched from outside cargo (e.g. Steam), assets only in the working folder: use it.
        assert_eq!(
            asset_folder_fallback(&exe_dir, &work_dir, false),
            Some(work_dir.join("assets"))
        );
        // `BEVY_ASSET_ROOT` or `cargo run` (`CARGO_MANIFEST_DIR`) set: leave it to Bevy.
        assert_eq!(asset_folder_fallback(&exe_dir, &work_dir, true), None);
        // Assets next to the exe (a release build): leave it to Bevy.
        std::fs::create_dir_all(exe_dir.join("assets")).unwrap();
        assert_eq!(asset_folder_fallback(&exe_dir, &work_dir, false), None);
        // Nowhere to be found: nothing better to offer.
        std::fs::remove_dir_all(work_dir.join("assets")).unwrap();
        std::fs::remove_dir_all(exe_dir.join("assets")).unwrap();
        assert_eq!(asset_folder_fallback(&exe_dir, &work_dir, false), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn dev_screens_have_names() {
        use minigames::MiniGameKind::{Original, Putt};
        use state::MenuScreen;
        for (name, screen) in [
            ("home", (MenuScreen::Home, Original)),
            ("original", (MenuScreen::Game, Original)),
            ("putt", (MenuScreen::Game, Putt)),
            ("stats", (MenuScreen::Stats, Original)),
            ("profiles", (MenuScreen::Profiles, Original)),
            ("party", (MenuScreen::Party, Putt)),
        ] {
            assert_eq!(dev::parse_screen(name), Some(screen), "{name}");
        }
        assert_eq!(dev::parse_screen("levels"), None);
    }

    #[test]
    fn app_builds() {
        let mut app = App::new();
        // `MinimalPlugins` has no states plugin (`DefaultPlugins` does), so add it here.
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin, GamePlugin));
        app.update();
    }
}
