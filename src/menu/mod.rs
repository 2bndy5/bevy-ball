//! The menu between loading and playing: profiles, level select and stats.
//!
//! The menu is [`AppState::Menu`]; which screen shows is the [`MenuScreen`] sub-state. Each
//! screen spawns its UI on `OnEnter(MenuScreen::X)` with `DespawnOnExit(MenuScreen::X)`, so
//! switching screens is just setting the state. Buttons trigger the events below; observers
//! turn those into state changes, so the same event works from a button, a key, or a test.
use bevy::prelude::*;

pub mod level_select;
pub mod profiles;
pub mod stats;

use crate::{
    level::CurrentLevel,
    save::Save,
    state::{AppState, MenuScreen},
};

/// Play a level: sets [`CurrentLevel`] and starts playing.
#[derive(Event, Debug, Clone, Copy)]
pub struct PlayLevel(pub CurrentLevel);

/// Leave whatever is being played and go back to the menu. Nothing about the attempt is saved.
#[derive(Event, Debug, Clone, Copy, Default)]
pub struct BackToMenu;

/// Switch menu screens.
#[derive(Event, Debug, Clone, Copy)]
pub struct ShowScreen(pub MenuScreen);

/// The camera that draws the menu (and the loading screen). Bevy UI needs a camera to render
/// to; while playing, the player's 3D camera does that job instead.
#[derive(Component)]
pub struct MenuCamera;

pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(play_level)
            .add_observer(back_to_menu)
            .add_observer(show_screen)
            .add_systems(OnEnter(AppState::Loading), spawn_camera(AppState::Loading))
            .add_systems(
                OnEnter(AppState::Menu),
                (spawn_camera(AppState::Menu), choose_screen),
            )
            .add_systems(Update, menu_back.run_if(in_state(AppState::Menu)));
        level_select::build(app);
        profiles::build(app);
        stats::build(app);
    }
}

/// A system that spawns a [`MenuCamera`] that lives as long as `state` does.
fn spawn_camera(state: AppState) -> impl Fn(Commands) {
    move |mut commands: Commands| {
        commands.spawn((
            Name::new("Menu camera"),
            MenuCamera,
            Camera2d,
            DespawnOnExit(state),
        ));
    }
}

/// With no profile picked yet, the menu opens on the profiles screen.
pub fn choose_screen(save: Res<Save>, mut next: ResMut<NextState<MenuScreen>>) {
    if save.0.active_profile.is_none() {
        next.set(MenuScreen::Profiles);
    }
}

fn play_level(play: On<PlayLevel>, mut commands: Commands, mut next: ResMut<NextState<AppState>>) {
    commands.insert_resource(play.0);
    next.set(AppState::Playing);
}

fn back_to_menu(_: On<BackToMenu>, mut next: ResMut<NextState<AppState>>) {
    next.set(AppState::Menu);
}

fn show_screen(show: On<ShowScreen>, mut next: ResMut<NextState<MenuScreen>>) {
    next.set(show.0);
}

/// Esc / gamepad East goes back a screen. The profiles screen can only go back once a profile
/// is picked.
fn menu_back(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    gamepads: Query<&Gamepad>,
    screen: Res<State<MenuScreen>>,
    save: Res<Save>,
    mut next: ResMut<NextState<MenuScreen>>,
) {
    let back = keys.is_some_and(|keys| keys.just_pressed(KeyCode::Escape))
        || gamepads
            .iter()
            .any(|pad| pad.just_pressed(GamepadButton::East));
    if !back {
        return;
    }
    // (The stats screen handles its own Back: it may close a top ten first.)
    if *screen.get() == MenuScreen::Profiles && save.0.active_profile.is_some() {
        next.set(MenuScreen::LevelSelect);
    }
}

/// A screen's root: a full-window column, centred, removed when the screen closes.
pub fn screen_root(screen: MenuScreen) -> impl Bundle {
    (
        Name::new(format!("{screen:?} screen")),
        DespawnOnExit(screen),
        Node {
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            row_gap: px(16),
            ..default()
        },
        BackgroundColor(Color::srgb(0.08, 0.09, 0.12)),
    )
}

#[cfg(test)]
mod tests {
    use bevy::state::app::StatesPlugin;

    use super::*;
    use crate::{
        GamePlugin,
        ball::Ball,
        camera::PlayerCamera,
        level::{CurrentLevel, LevelRoot},
        minigames::{
            MiniGameKind,
            original::{Run, RunState},
        },
        save::Save,
        state::{AppState, MiniGame},
    };

    /// The menu with a level set of `levels` for "original" and the given profiles (the
    /// first one active).
    pub(super) fn app_with_levels(levels: &[&str], profiles: &[&str]) -> App {
        use crate::level::{LevelSet, LevelSets};
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            StatesPlugin,
            AssetPlugin::default(),
            bevy::world_serialization::WorldSerializationPlugin,
            GamePlugin,
        ))
        .init_asset::<LevelSet>()
        .add_message::<avian3d::prelude::CollisionStart>();
        let set = app
            .world_mut()
            .resource_mut::<Assets<LevelSet>>()
            .add(LevelSet {
                levels: levels.iter().map(|file| file.to_string()).collect(),
            });
        let mut sets = LevelSets::default();
        sets.0.insert(MiniGameKind::Original, set);
        app.insert_resource(sets);
        {
            let mut save = app.world_mut().resource_mut::<Save>();
            for name in profiles {
                save.0.add_profile(name).unwrap();
            }
            save.0.active_profile = profiles.first().map(|name| name.to_string());
        }
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Menu);
        app.update();
        app.update();
        app
    }

    pub(super) fn app(active_profile: Option<&str>) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, GamePlugin))
            // No physics in tests; register the contact messages it would send.
            .add_message::<avian3d::prelude::CollisionStart>();
        if let Some(name) = active_profile {
            app.world_mut()
                .resource_mut::<Save>()
                .0
                .add_profile(name)
                .unwrap();
        }
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Menu);
        app.update();
        app.update();
        app
    }

    fn screen(app: &App) -> MenuScreen {
        *app.world().resource::<State<MenuScreen>>().get()
    }

    #[test]
    fn menu_opens_on_profiles_without_an_active_profile() {
        assert_eq!(screen(&app(None)), MenuScreen::Profiles);
    }

    #[test]
    fn menu_opens_on_level_select_with_one() {
        assert_eq!(screen(&app(Some("Sam"))), MenuScreen::LevelSelect);
    }

    #[test]
    fn play_level_then_back_to_menu_cleans_up() {
        let mut app = app(Some("Sam"));
        app.world_mut().trigger(PlayLevel(CurrentLevel {
            mini_game: MiniGameKind::Original,
            index: 0,
        }));
        app.update();
        app.update();
        assert_eq!(
            *app.world().resource::<State<MiniGame>>().get(),
            MiniGame::Original
        );
        let player = app.world_mut().spawn_empty().id();
        app.world_mut().spawn(LevelRoot);
        app.world_mut().spawn(Ball { player });
        app.world_mut().spawn(PlayerCamera {
            player,
            yaw: 0.0,
            distance: 4.0,
            height: 2.2,
            focus: Vec3::ZERO,
            shown_tilt: Vec2::ZERO,
        });
        app.insert_resource(Run(RunState::new(60.0, 0)));

        app.world_mut().trigger(BackToMenu);
        app.update();
        app.update();
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::Menu
        );
        let world = app.world_mut();
        assert_eq!(world.query::<&LevelRoot>().iter(world).count(), 0);
        assert_eq!(world.query::<&Ball>().iter(world).count(), 0);
        assert_eq!(world.query::<&PlayerCamera>().iter(world).count(), 0);
        assert!(!world.contains_resource::<Run>());
    }
}
