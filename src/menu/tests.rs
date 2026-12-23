//! The menu's own tests, and the apps that other menu tests start from.
use bevy::{
    render::{RenderPlugin, settings::WgpuSettings},
    state::app::StatesPlugin,
};

use super::*;
use crate::{
    GamePlugin,
    ball::Ball,
    camera::PlayerCamera,
    icons::MOTION,
    level::{CurrentLevel, LevelEntry, LevelRoot, LevelRules, LevelSet, LevelSets},
    minigames::{
        MiniGameKind,
        original::{Run, RunState},
    },
    save::Save,
    state::{AppState, MiniGame},
    ui::with_icon,
};

/// A set of levels named after their files.
fn level_set(app: &mut App, levels: Vec<LevelEntry>) -> Handle<LevelSet> {
    app.world_mut()
        .resource_mut::<Assets<LevelSet>>()
        .add(LevelSet { levels })
}

/// The menu with these levels and putt holes (no putt set at all if there are none) and
/// profiles, the first one active. With `layout`, Bevy lays the UI out as in the real game,
/// though nothing is drawn.
pub(super) fn menu_app(layout: bool, levels: &[&str], holes: &[&str], profiles: &[&str]) -> App {
    let mut app = App::new();
    if layout {
        // Everything the game has except a window on screen, a graphics card, and sound.
        app.add_plugins(
            DefaultPlugins
                .set(RenderPlugin {
                    render_creation: WgpuSettings {
                        backends: None,
                        ..default()
                    }
                    .into(),
                    ..default()
                })
                .disable::<bevy::winit::WinitPlugin>()
                .disable::<bevy::audio::AudioPlugin>()
                .disable::<bevy::log::LogPlugin>(),
        )
        .add_plugins(crate::font::FontPlugin);
    } else {
        app.add_plugins((
            MinimalPlugins,
            StatesPlugin,
            AssetPlugin::default(),
            bevy::world_serialization::WorldSerializationPlugin,
        ));
    }
    app.add_plugins(GamePlugin)
        .init_asset::<LevelSet>()
        .add_message::<avian3d::prelude::CollisionStart>();
    let mut sets = LevelSets::default();
    let entries = levels.iter().map(|file| LevelEntry::test(file)).collect();
    sets.0
        .insert(MiniGameKind::Original, level_set(&mut app, entries));
    if !holes.is_empty() {
        let entries = holes
            .iter()
            .enumerate()
            .map(|(i, file)| LevelEntry {
                rules: LevelRules::Putt {
                    par: 2 + i.min(1) as u32,
                },
                ..LevelEntry::test(file)
            })
            .collect();
        sets.0
            .insert(MiniGameKind::Putt, level_set(&mut app, entries));
    }
    app.insert_resource(sets);
    {
        let mut save = app.world_mut().resource_mut::<Save>();
        for name in profiles {
            save.0.add_profile(name).unwrap();
        }
        save.0.active_profile = profiles.first().map(|name| name.to_string());
    }
    // The way the game opens the menu (see `open_menu`).
    app.world_mut()
        .run_system_cached(
            |save: Res<Save>,
             mut app_state: ResMut<NextState<AppState>>,
             mut screen: ResMut<NextState<MenuScreen>>| {
                open_menu(&save.0, &mut app_state, &mut screen, MenuScreen::Home);
            },
        )
        .unwrap();
    settle(&mut app);
    app
}

/// The menu, without layout, with a level set for "original" only.
pub(super) fn app_with_levels(levels: &[&str], profiles: &[&str]) -> App {
    menu_app(false, levels, &[], profiles)
}

/// [`app_with_levels`] plus a two-hole putt course (pars 2 and 3).
pub(super) fn app_with_putt(profiles: &[&str]) -> App {
    menu_app(false, &["a.map"], &["01_x.map", "02_y.map"], profiles)
}

/// Lets an event's state change happen, and what it spawns get its focus.
pub(super) fn settle(app: &mut App) {
    app.update();
    app.update();
}

pub(super) fn open_page(app: &mut App, kind: MiniGameKind) {
    app.world_mut().trigger(OpenGame(kind));
    settle(app);
}

pub(super) fn screen(app: &App) -> MenuScreen {
    *app.world().resource::<State<MenuScreen>>().get()
}

/// All the text inside an entity, a line each.
pub(super) fn texts_in(app: &App, entity: Entity) -> String {
    let mut lines = Vec::new();
    let mut open = vec![entity];
    while let Some(entity) = open.pop() {
        if let Some(text) = app.world().get::<Text>(entity) {
            lines.push(text.0.clone());
        }
        if let Some(children) = app.world().get::<Children>(entity) {
            open.extend(children.iter().rev());
        }
    }
    lines.join("\n")
}

#[test]
fn playing_a_level_starts_its_mini_game() {
    let mut app = app_with_levels(&["a.map"], &["Sam"]);
    for kind in [MiniGameKind::Putt, MiniGameKind::Original] {
        app.world_mut().trigger(PlayLevel(CurrentLevel {
            mini_game: kind,
            index: 0,
        }));
        app.update();
        assert_eq!(
            *app.world().resource::<State<MiniGame>>().get(),
            kind.state()
        );
        app.world_mut().trigger(BackToMenu);
        app.update();
    }
}

#[test]
fn menu_without_a_profile_never_shows_a_page() {
    let mut app = app(None);
    app.world_mut().trigger(PlayLevel(CurrentLevel {
        mini_game: MiniGameKind::Original,
        index: 0,
    }));
    app.update();
    app.world_mut().trigger(BackToMenu);
    app.update();
    // On the very frame the menu opens, it is already the profiles screen.
    assert_eq!(
        *app.world().resource::<State<MenuScreen>>().get(),
        MenuScreen::Profiles
    );
    assert!(
        app.world_mut()
            .query::<&game_page::LevelButton>()
            .iter(app.world())
            .next()
            .is_none()
    );
}

/// No text on screen draws a star with ASCII, as `[*]`, `[ ]` or `3*`.
pub(super) fn assert_no_ascii_stars(app: &mut App) {
    let mut texts = app.world_mut().query::<&Text>();
    for text in texts.iter(app.world()) {
        assert!(!text.contains("[ ]") && !text.contains('*'), "{:?}", text.0);
    }
}

#[test]
fn no_ascii_stars_in_the_menu() {
    let mut app = app_with_putt(&["Sam", "Al"]);
    assert_no_ascii_stars(&mut app);
    for kind in MiniGameKind::ALL {
        open_page(&mut app, kind);
        assert_no_ascii_stars(&mut app);
    }
    for screen in [MenuScreen::Stats, MenuScreen::Profiles, MenuScreen::Party] {
        app.world_mut().trigger(ShowScreen(screen));
        app.update();
        app.update();
        assert_no_ascii_stars(&mut app);
    }
}

#[test]
fn full_flow_records_one_win() {
    use avian3d::prelude::CollisionStart;
    use bevy::ui_widgets::Activate;

    use crate::{
        level::Goal,
        minigames::original::{LevelGoals, OriginalPhase},
        progress::StarGoals,
    };

    let mut app = app_with_levels(&["a.map", "b.map"], &[]);
    let press = |app: &mut App, entity: Entity| {
        app.world_mut().trigger(Activate { entity });
        app.update();
        app.update();
    };

    // No profile yet: the menu opens on Profiles. Quick add, which goes to Home.
    assert_eq!(screen(&app), MenuScreen::Profiles);
    let quick_add = app
        .world_mut()
        .query::<(Entity, &profiles::ProfileAction)>()
        .iter(app.world())
        .find(|(_, action)| **action == profiles::ProfileAction::QuickAdd)
        .map(|(entity, _)| entity)
        .unwrap();
    press(&mut app, quick_add);
    assert_eq!(screen(&app), MenuScreen::Home);

    // Play the first level.
    open_page(&mut app, MiniGameKind::Original);
    let first = app
        .world_mut()
        .query::<(Entity, &game_page::LevelButton)>()
        .iter(app.world())
        .find(|(_, button)| button.0.index == 0)
        .map(|(entity, _)| entity)
        .unwrap();
    press(&mut app, first);
    assert_eq!(
        *app.world().resource::<State<AppState>>().get(),
        AppState::Playing
    );

    // No real level loads in tests: stand in for it with a run, its goals and a ball.
    app.insert_resource(Run(RunState::new(60.0, 0)));
    app.insert_resource(LevelGoals(StarGoals {
        coins: 0,
        time: 10.0,
        time_hard: 50.0,
    }));
    let player = app.world_mut().spawn_empty().id();
    let ball = app.world_mut().spawn(Ball { player }).id();
    let goal = app.world_mut().spawn(Goal).id();
    app.world_mut().write_message(CollisionStart {
        collider1: goal,
        collider2: ball,
        body1: Some(goal),
        body2: Some(ball),
    });
    app.update();
    app.update();
    assert_eq!(
        *app.world().resource::<State<OriginalPhase>>().get(),
        OriginalPhase::Results
    );
    assert_no_ascii_stars(&mut app);

    // Back to the menu; exactly one top-ten entry was recorded.
    app.world_mut().trigger(BackToMenu);
    app.update();
    app.update();
    assert_eq!(
        *app.world().resource::<State<AppState>>().get(),
        AppState::Menu
    );
    let save = &app.world().resource::<Save>().0;
    assert_eq!(save.levels["original/a.map"].top_ten.len(), 1);
    assert_eq!(save.levels["original/a.map"].top_ten[0].profile, "Player 1");
}

/// Starts the first level from its page and stands in for it having loaded.
pub(super) fn playing(app: &mut App) {
    open_page(app, MiniGameKind::Original);
    let first = app
        .world_mut()
        .query::<(Entity, &game_page::LevelButton)>()
        .iter(app.world())
        .find(|(_, button)| button.0.index == 0)
        .map(|(entity, _)| entity)
        .unwrap();
    app.world_mut()
        .trigger(bevy::ui_widgets::Activate { entity: first });
    app.update();
    app.update();
    app.insert_resource(Run(RunState::new(60.0, 0)));
    app.update();
}

#[test]
fn hud_menu_button_returns_to_the_menu_without_recording() {
    let mut app = app_with_levels(&["a.map"], &["Ann"]);
    playing(&mut app);
    let menu = app
        .world_mut()
        .query_filtered::<Entity, With<crate::hud::HudMenuButton>>()
        .single(app.world())
        .expect("the HUD has a Menu button");
    app.world_mut()
        .trigger(bevy::ui_widgets::Activate { entity: menu });
    app.update();
    app.update();
    assert_eq!(
        *app.world().resource::<State<AppState>>().get(),
        AppState::Menu
    );
    assert!(app.world().resource::<Save>().0.levels.is_empty());
}

#[test]
fn gamepad_south_in_a_run_does_not_quit() {
    let mut app = app_with_levels(&["a.map"], &["Ann"]);
    playing(&mut app);
    let mut pad = Gamepad::default();
    pad.digital_mut().press(GamepadButton::South);
    app.world_mut().spawn(pad);
    app.update();
    app.update();
    assert_eq!(
        *app.world().resource::<State<AppState>>().get(),
        AppState::Playing
    );
}

fn motion_toggle(app: &mut App) -> Option<String> {
    let mut query = app
        .world_mut()
        .query_filtered::<&Text, With<game_page::MotionToggle>>();
    query.iter(app.world()).next().map(|text| text.0.clone())
}

/// Leaves the page and comes back, so it is rebuilt.
fn reopen_page(app: &mut App) {
    for screen in [MenuScreen::Stats, MenuScreen::Game] {
        app.world_mut().trigger(ShowScreen(screen));
        app.update();
        app.update();
    }
}

#[test]
fn motion_toggle_appears_only_with_a_sensor() {
    use crate::input::MotionReading;
    let mut app = app_with_levels(&["a.map"], &["Ann"]);
    open_page(&mut app, MiniGameKind::Original);
    assert_eq!(motion_toggle(&mut app), None);
    app.insert_resource(MotionReading {
        gravity: None,
        available: true,
        touch_screen: false,
        ..default()
    });
    reopen_page(&mut app);
    assert_eq!(
        motion_toggle(&mut app).as_deref(),
        Some(with_icon(MOTION, "Motion: Off").as_str())
    );
}

#[test]
fn putt_has_no_motion_toggle() {
    use crate::input::MotionReading;
    let mut app = app_with_putt(&["Ann"]);
    app.insert_resource(MotionReading {
        available: true,
        ..default()
    });
    open_page(&mut app, MiniGameKind::Putt);
    assert_eq!(motion_toggle(&mut app), None);
    open_page(&mut app, MiniGameKind::Original);
    assert!(motion_toggle(&mut app).is_some());
}

#[test]
fn motion_toggle_appears_when_sensors_do() {
    use crate::input::MotionReading;
    // On a phone, the first sensor reading can arrive after the page is already up.
    let mut app = app_with_levels(&["a.map"], &["Ann"]);
    open_page(&mut app, MiniGameKind::Original);
    assert_eq!(motion_toggle(&mut app), None);
    app.insert_resource(MotionReading {
        gravity: None,
        available: true,
        touch_screen: false,
        ..default()
    });
    app.update();
    app.update();
    let toggles = app
        .world_mut()
        .query_filtered::<(), With<game_page::MotionToggleButton>>()
        .iter(app.world())
        .count();
    assert_eq!(toggles, 1);
    // Later readings don't add more.
    app.world_mut()
        .resource_mut::<MotionReading>()
        .set_changed();
    app.update();
    app.update();
    let toggles = app
        .world_mut()
        .query_filtered::<(), With<game_page::MotionToggleButton>>()
        .iter(app.world())
        .count();
    assert_eq!(toggles, 1);
}

#[test]
fn motion_toggle_flips_the_choice() {
    use crate::input::{MotionChoice, MotionReading};
    let mut app = app_with_levels(&["a.map"], &["Ann"]);
    open_page(&mut app, MiniGameKind::Original);
    app.insert_resource(MotionReading {
        gravity: None,
        available: true,
        touch_screen: true,
        ..default()
    });
    reopen_page(&mut app);
    assert_eq!(
        motion_toggle(&mut app).as_deref(),
        Some(with_icon(MOTION, "Motion: On").as_str())
    );
    let toggle = app
        .world_mut()
        .query_filtered::<Entity, With<game_page::MotionToggleButton>>()
        .single(app.world())
        .unwrap();
    app.world_mut()
        .trigger(bevy::ui_widgets::Activate { entity: toggle });
    app.update();
    assert_eq!(*app.world().resource::<MotionChoice>(), MotionChoice::Off);
    assert_eq!(
        motion_toggle(&mut app).as_deref(),
        Some(with_icon(MOTION, "Motion: Off").as_str())
    );
    app.world_mut()
        .trigger(bevy::ui_widgets::Activate { entity: toggle });
    app.update();
    assert_eq!(*app.world().resource::<MotionChoice>(), MotionChoice::On);
    assert_eq!(
        motion_toggle(&mut app).as_deref(),
        Some(with_icon(MOTION, "Motion: On").as_str())
    );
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
    // The way the game opens the menu (see `open_menu`).
    app.world_mut()
        .run_system_cached(
            |save: Res<Save>,
             mut app_state: ResMut<NextState<AppState>>,
             mut screen: ResMut<NextState<MenuScreen>>| {
                open_menu(&save.0, &mut app_state, &mut screen, MenuScreen::Home);
            },
        )
        .unwrap();
    app.update();
    app.update();
    app
}

#[test]
fn menu_opens_on_profiles_without_an_active_profile() {
    assert_eq!(screen(&app(None)), MenuScreen::Profiles);
}

#[test]
fn menu_opens_on_home_with_one() {
    assert_eq!(screen(&app(Some("Sam"))), MenuScreen::Home);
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
