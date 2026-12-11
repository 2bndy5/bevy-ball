//! The "original" mini-game: tilt to the goal, collecting enough coins to open it, before the
//! clock runs out.
//!
//! The rules themselves are plain data in [`run`]; this module connects them to the game world:
//! collision messages from Avian become coins, goals and falls; a clock ticks; and when the
//! attempt ends, the [`OriginalPhase`] moves to [`OriginalPhase::Results`] until the player
//! retries or moves on.
use std::collections::HashSet;

use avian3d::prelude::*;
use bevy::prelude::*;
use bevy_trenchbroom::physics::SceneCollidersReady;

use crate::{
    ball::Ball,
    camera::PlayerCamera,
    input::CalibrationCountdown,
    level::{
        Coin, CurrentLevel, FallZone, Goal, LevelBounds, LevelRoot, LevelSet, LevelSets,
        Worldspawn, despawn_level, spawn_level,
    },
    menu::BackToMenu,
    progress::{StarGoals, WinReport, level_key},
    save::Save,
    state::MiniGame,
};

mod run;

pub use run::{FailReason, Outcome, RunState, fell_below};

/// How far below the level's lowest solid point the ball must drop to count as fallen, in
/// metres.
const FALL_MARGIN: f32 = 3.0;

/// Where a game of "original" is at.
///
/// A [`SubStates`] of [`MiniGame::Original`]: it only exists while "original" is being played,
/// and starts at its default ([`OriginalPhase::Running`]) each time "original" starts.
#[derive(SubStates, Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[source(MiniGame = MiniGame::Original)]
pub enum OriginalPhase {
    /// Rolling: the clock is running.
    #[default]
    Running,
    /// The attempt is over; showing how it went until the player retries or moves on.
    Results,
}

/// The attempt in progress. Inserted once a level's colliders are ready (so the clock doesn't
/// run while the level is still loading).
#[derive(Resource, Debug, Clone)]
pub struct Run(pub RunState);

/// The current level's title (from its `worldspawn`).
#[derive(Resource, Debug, Clone, Default)]
pub struct LevelTitle(pub String);

/// Ask to play the current level again.
#[derive(Event, Debug, Clone, Copy)]
pub struct RetryLevel;

/// Ask to play the next level (after the last one, back to level select).
#[derive(Event, Debug, Clone, Copy)]
pub struct NextLevel;

/// The current level's star goals (from its `worldspawn`).
#[derive(Resource, Debug, Clone, Copy)]
pub struct LevelGoals(pub StarGoals);

/// What the last win earned, for the results screen. Present only after a recorded win, until
/// the next attempt starts; its presence also stops a win being recorded twice.
#[derive(Resource, Debug, Clone)]
pub struct LastWin {
    pub report: WinReport,
    /// The level's save key (see [`level_key`]), to look up its top ten.
    pub level_key: String,
}

/// Marks the light that floats over a goal, red while locked and green once open.
#[derive(Component)]
struct GoalBeacon;

pub struct OriginalPlugin;

impl Plugin for OriginalPlugin {
    fn build(&self, app: &mut App) {
        app.add_sub_state::<OriginalPhase>()
            .add_observer(start_run)
            .add_observer(retry_level)
            .add_observer(next_level)
            .add_systems(
                Update,
                // `.chain()` runs these in order every frame: first apply what happened, then
                // the clock, so a goal on the last frame still wins (see `RunState`).
                (
                    handle_contacts,
                    check_fell_below,
                    // The grace period before calibrating costs no time.
                    tick_clock.run_if(not(resource_exists::<CalibrationCountdown>)),
                    finish_when_over,
                )
                    .chain()
                    .run_if(in_state(OriginalPhase::Running)),
            )
            .add_systems(
                Update,
                show_goal_lock.run_if(resource_exists_and_changed::<Run>),
            )
            .add_systems(
                Update,
                (
                    abandon_input.run_if(in_state(OriginalPhase::Running)),
                    results_input.run_if(in_state(OriginalPhase::Results)),
                ),
            )
            .add_systems(Update, pause_physics_while_calibrating)
            .add_systems(Update, note_time_limit.run_if(resource_added::<Run>))
            .add_systems(OnEnter(OriginalPhase::Results), record_win_once)
            .add_systems(OnExit(MiniGame::Original), leave_original);
    }
}

/// When a level is ready, start an attempt with its settings, and put a beacon over each goal.
fn start_run(
    ready: On<SceneCollidersReady>,
    level_roots: Query<(), With<LevelRoot>>,
    children: Query<&Children>,
    worldspawns: Query<&Worldspawn>,
    goals: Query<(&Collider, &GlobalTransform), With<Goal>>,
    mut next_phase: ResMut<NextState<OriginalPhase>>,
    mut commands: Commands,
) {
    let root = ready.scene_root_entity;
    if !level_roots.contains(root) {
        return;
    }
    let settings = children
        .iter_descendants(root)
        .find_map(|entity| worldspawns.get(entity).ok())
        .cloned()
        .unwrap_or_default();
    commands.insert_resource(Run(RunState::new(
        settings.time_limit,
        settings.coins_required,
    )));
    commands.insert_resource(LevelTitle(settings.title.clone()));
    commands.insert_resource(LevelGoals(settings.star_goals()));
    next_phase.set(OriginalPhase::Running);

    for goal in children.iter_descendants(root) {
        let Ok((collider, transform)) = goals.get(goal) else {
            continue;
        };
        let (_, rotation, translation) = transform.to_scale_rotation_translation();
        let aabb = collider.aabb(translation, rotation, 0.0);
        let top_centre = Vec3::new(
            (aabb.min.x + aabb.max.x) / 2.0,
            aabb.max.y + 0.5,
            (aabb.min.z + aabb.max.z) / 2.0,
        );
        // A child of the level root, so it goes away with the level.
        commands.entity(root).with_child((
            Name::new("Goal beacon"),
            GoalBeacon,
            PointLight {
                intensity: 60_000.0,
                range: 6.0,
                ..default()
            },
            Transform::from_translation(top_centre),
        ));
    }
}

/// Turns Avian's collision messages into coins, goals and falls.
///
/// Avian sends a [`CollisionStart`] message when two colliders start touching, if either has
/// `CollisionEventsEnabled` (the ball does). Messages are read with a [`MessageReader`], which
/// remembers what this system has already seen.
fn handle_contacts(
    mut contacts: MessageReader<CollisionStart>,
    balls: Query<(), With<Ball>>,
    coins: Query<&Coin>,
    goals: Query<(), With<Goal>>,
    fall_zones: Query<(), With<FallZone>>,
    run: Option<ResMut<Run>>,
    mut commands: Commands,
) {
    let Some(mut run) = run else {
        contacts.clear();
        return;
    };
    // Despawning goes through `Commands`, so it only happens after this system; remember which
    // coins we took this frame so a second contact message can't count one twice.
    let mut collected = HashSet::new();
    for contact in contacts.read() {
        let other = if balls.contains(contact.collider1) {
            contact.collider2
        } else if balls.contains(contact.collider2) {
            contact.collider1
        } else {
            continue;
        };
        if let Ok(coin) = coins.get(other) {
            if collected.insert(other) {
                run.0.collect(coin.value);
                commands.entity(other).despawn();
            }
        } else if goals.contains(other) {
            run.0.reach_goal();
        } else if fall_zones.contains(other) {
            run.0.fall();
        }
    }
}

/// A ball far below the level has fallen off, even where there's no `fall_zone`.
fn check_fell_below(
    bounds: Option<Res<LevelBounds>>,
    balls: Query<&Transform, With<Ball>>,
    run: Option<ResMut<Run>>,
) {
    let (Some(bounds), Some(mut run)) = (bounds, run) else {
        return;
    };
    if balls
        .iter()
        .any(|ball| fell_below(ball.translation.y, &bounds, FALL_MARGIN))
    {
        run.0.fall();
    }
}

fn tick_clock(time: Res<Time>, run: Option<ResMut<Run>>) {
    if let Some(mut run) = run {
        run.0.tick(time.delta_secs());
    }
}

/// Freezes the physics (so the ball) while players settle their phones before calibrating,
/// and lets it go again after. Avian steps the world with its own clock, `Time<Physics>`,
/// which can be paused on its own while the rest of the game (the countdown, the UI) runs.
fn pause_physics_while_calibrating(
    countdown: Option<Res<CalibrationCountdown>>,
    time: Option<ResMut<Time<Physics>>>,
) {
    let Some(mut time) = time else {
        return;
    };
    let calibrating = countdown.is_some();
    if calibrating && !time.is_paused() {
        time.pause();
    } else if !calibrating && time.is_paused() {
        time.unpause();
    }
}

fn finish_when_over(run: Option<Res<Run>>, mut next_phase: ResMut<NextState<OriginalPhase>>) {
    if let Some(outcome) = run.as_ref().and_then(|run| run.0.outcome()) {
        info!("Attempt over: {outcome:?}");
        next_phase.set(OriginalPhase::Results);
    }
}

/// Colours goal beacons by whether the goal is open.
fn show_goal_lock(run: Res<Run>, mut beacons: Query<&mut PointLight, With<GoalBeacon>>) {
    let color = if run.0.goal_unlocked() {
        Color::srgb(0.2, 1.0, 0.4)
    } else {
        Color::srgb(1.0, 0.25, 0.2)
    };
    for mut light in &mut beacons {
        light.color = color;
    }
}

/// The save key of the level being played (see [`level_key`]), once its set has loaded.
fn current_level_key(
    current: Option<&CurrentLevel>,
    sets: Option<&LevelSets>,
    set_assets: Option<&Assets<LevelSet>>,
) -> Option<String> {
    let (current, sets, set_assets) = (current?, sets?, set_assets?);
    let file = set_assets
        .get(sets.0.get(&current.mini_game)?)?
        .levels
        .get(current.index)?;
    Some(level_key(current.mini_game, file))
}

/// When an attempt starts, remembers the level's time limit in the save, so its records can
/// show time taken. Mostly for saves made before limits were kept; wins note it too.
fn note_time_limit(
    run: Res<Run>,
    current: Option<Res<CurrentLevel>>,
    sets: Option<Res<LevelSets>>,
    set_assets: Option<Res<Assets<LevelSet>>>,
    save: Option<ResMut<Save>>,
) {
    let (Some(mut save), Some(key)) = (
        save,
        current_level_key(current.as_deref(), sets.as_deref(), set_assets.as_deref()),
    ) else {
        return;
    };
    // Only mark the save changed (which rewrites the file) when something was filled in.
    if save
        .bypass_change_detection()
        .0
        .note_time_limit(&key, run.0.time_limit)
    {
        save.set_changed();
    }
}

/// On reaching the results screen after a win: save the stars, bests and top-ten entry for
/// the active profile, and keep the report for the results screen.
///
/// Runs on `OnEnter(OriginalPhase::Results)`, which can run again without a new win (e.g. if
/// the phase is set to `Results` twice), so an existing [`LastWin`] means "already recorded".
#[allow(clippy::too_many_arguments)]
pub fn record_win_once(
    run: Option<Res<Run>>,
    goals: Option<Res<LevelGoals>>,
    last_win: Option<Res<LastWin>>,
    current: Option<Res<CurrentLevel>>,
    sets: Option<Res<LevelSets>>,
    set_assets: Option<Res<Assets<LevelSet>>>,
    save: Option<ResMut<Save>>,
    mut commands: Commands,
) {
    let Some(mut save) = save else { return };
    if last_win.is_some() {
        return;
    }
    let Some(run) = run else { return };
    let Some(&Outcome::Won { time_left, coins }) = run.0.outcome() else {
        return;
    };
    let Some(profile) = save.0.active_profile.clone() else {
        info!("Won, but no profile is active, so nothing was recorded");
        return;
    };
    let Some(key) = current_level_key(current.as_deref(), sets.as_deref(), set_assets.as_deref())
    else {
        return;
    };
    let goals = goals.map(|goals| goals.0).unwrap_or_default();
    let report = save.0.record_win(&key, &profile, goals, time_left, coins);
    save.0.note_time_limit(&key, run.0.time_limit);
    commands.insert_resource(LastWin {
        report,
        level_key: key,
    });
}

/// Esc, or gamepad Start/Select: the player wants out.
fn wants_menu(keys: &Option<Res<ButtonInput<KeyCode>>>, gamepads: &Query<&Gamepad>) -> bool {
    keys.as_ref()
        .is_some_and(|keys| keys.just_pressed(KeyCode::Escape))
        || gamepads.iter().any(|pad| {
            pad.just_pressed(GamepadButton::Start) || pad.just_pressed(GamepadButton::Select)
        })
}

/// During a run: Esc / Start / Select abandons it (nothing is recorded) and opens the menu.
fn abandon_input(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    gamepads: Query<&Gamepad>,
    mut commands: Commands,
) {
    if wants_menu(&keys, &gamepads) {
        commands.trigger(BackToMenu);
    }
}

/// On the results screen: R / gamepad East retries, Esc / Start / Select opens the menu.
/// (Enter / gamepad South press the focused button, which starts on Next or Retry; see
/// [`crate::ui`].)
fn results_input(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    gamepads: Query<&Gamepad>,
    mut commands: Commands,
) {
    if wants_menu(&keys, &gamepads) {
        commands.trigger(BackToMenu);
    } else if keys
        .as_ref()
        .is_some_and(|keys| keys.just_pressed(KeyCode::KeyR))
        || gamepads
            .iter()
            .any(|pad| pad.just_pressed(GamepadButton::East))
    {
        commands.trigger(RetryLevel);
    }
}

/// Leaving "original" (back to the menu): remove the level, balls, cameras and the attempt.
fn leave_original(
    mut commands: Commands,
    roots: Query<Entity, With<LevelRoot>>,
    balls: Query<Entity, With<Ball>>,
    cameras: Query<Entity, With<PlayerCamera>>,
) {
    despawn_level(&mut commands, &roots);
    for entity in balls.iter().chain(&cameras) {
        commands.entity(entity).despawn();
    }
    commands.remove_resource::<Run>();
    commands.remove_resource::<LevelTitle>();
    commands.remove_resource::<LevelGoals>();
    commands.remove_resource::<LastWin>();
    commands.remove_resource::<CalibrationCountdown>();
}

/// Everything needed to swap the level being played.
#[allow(clippy::too_many_arguments)]
fn restart(
    commands: &mut Commands,
    asset_server: &AssetServer,
    sets: &LevelSets,
    set_assets: &Assets<LevelSet>,
    current: CurrentLevel,
    roots: &Query<Entity, With<LevelRoot>>,
    balls: &Query<Entity, With<Ball>>,
    next_phase: &mut NextState<OriginalPhase>,
) {
    despawn_level(commands, roots);
    for ball in balls {
        commands.entity(ball).despawn();
    }
    commands.remove_resource::<Run>();
    commands.remove_resource::<LevelTitle>();
    commands.remove_resource::<LastWin>();
    spawn_level(commands, asset_server, sets, set_assets, current);
    next_phase.set(OriginalPhase::Running);
}

#[allow(clippy::too_many_arguments)]
fn retry_level(
    _retry: On<RetryLevel>,
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    sets: Res<LevelSets>,
    set_assets: Res<Assets<LevelSet>>,
    current: Res<CurrentLevel>,
    roots: Query<Entity, With<LevelRoot>>,
    balls: Query<Entity, With<Ball>>,
    mut next_phase: ResMut<NextState<OriginalPhase>>,
) {
    restart(
        &mut commands,
        &asset_server,
        &sets,
        &set_assets,
        *current,
        &roots,
        &balls,
        &mut next_phase,
    );
}

#[allow(clippy::too_many_arguments)]
fn next_level(
    _next: On<NextLevel>,
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    sets: Res<LevelSets>,
    set_assets: Res<Assets<LevelSet>>,
    mut current: ResMut<CurrentLevel>,
    roots: Query<Entity, With<LevelRoot>>,
    balls: Query<Entity, With<Ball>>,
    mut next_phase: ResMut<NextState<OriginalPhase>>,
) {
    let count = sets
        .0
        .get(&current.mini_game)
        .and_then(|handle| set_assets.get(handle))
        .map_or(1, |set| set.levels.len());
    if current.index + 1 >= count {
        // That was the last level: back to level select.
        commands.trigger(BackToMenu);
        return;
    }
    current.index += 1;
    restart(
        &mut commands,
        &asset_server,
        &sets,
        &set_assets,
        *current,
        &roots,
        &balls,
        &mut next_phase,
    );
}

#[cfg(test)]
mod tests {
    use avian3d::prelude::{CollisionStart, Physics, PhysicsTime};
    use bevy::state::app::StatesPlugin;

    use super::*;
    use crate::{
        ball::Ball,
        input::CalibrationCountdown,
        level::{Coin, Goal},
        progress::StarGoals,
        save::Save,
        state::{AppState, StatePlugin},
    };

    /// A headless app playing "original", with a run in progress, one ball and no physics:
    /// tests send the contact messages physics would.
    fn app(coins_required: u32) -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, StatePlugin, OriginalPlugin))
            .add_message::<CollisionStart>();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Playing);
        app.update();
        app.insert_resource(Run(RunState::new(60.0, coins_required)));
        let player = app.world_mut().spawn_empty().id();
        let ball = app.world_mut().spawn(Ball { player }).id();
        (app, ball)
    }

    fn touch(app: &mut App, ball: Entity, other: Entity) {
        app.world_mut().write_message(CollisionStart {
            collider1: other,
            collider2: ball,
            body1: Some(other),
            body2: Some(ball),
        });
    }

    /// "original" with a two-level set loaded, playing level `index`.
    fn app_with_set(index: usize) -> App {
        use crate::{
            level::{CurrentLevel, LevelSet, LevelSets},
            minigames::MiniGameKind,
        };
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            StatesPlugin,
            AssetPlugin::default(),
            // Spawning a level loads its scene asset.
            bevy::world_serialization::WorldSerializationPlugin,
            crate::GamePlugin,
        ))
        .init_asset::<LevelSet>()
        .add_message::<CollisionStart>();
        let set = app
            .world_mut()
            .resource_mut::<Assets<LevelSet>>()
            .add(LevelSet {
                levels: vec!["a.map".into(), "b.map".into()],
            });
        let mut sets = LevelSets::default();
        sets.0.insert(MiniGameKind::Original, set);
        app.insert_resource(sets);
        app.insert_resource(CurrentLevel {
            mini_game: MiniGameKind::Original,
            index,
        });
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Playing);
        app.update();
        app
    }

    #[test]
    fn next_on_the_last_level_returns_to_level_select() {
        let mut app = app_with_set(1);
        app.world_mut().trigger(NextLevel);
        app.update();
        app.update();
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::Menu
        );

        let mut app = app_with_set(0);
        app.world_mut().trigger(NextLevel);
        app.update();
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::Playing
        );
        assert_eq!(
            app.world().resource::<crate::level::CurrentLevel>().index,
            1
        );
    }

    const GOALS: StarGoals = StarGoals {
        coins: 0,
        time: 10.0,
        time_hard: 50.0,
    };

    /// Playing level `a.map` of a two-level set with a run in progress, one ball, and (maybe)
    /// an active profile.
    fn app_recording(profile: Option<&str>) -> (App, Entity) {
        let mut app = app_with_set(0);
        if let Some(name) = profile {
            app.world_mut()
                .resource_mut::<Save>()
                .0
                .add_profile(name)
                .unwrap();
        }
        app.insert_resource(Run(RunState::new(60.0, 0)));
        app.insert_resource(LevelGoals(GOALS));
        let player = app.world_mut().spawn_empty().id();
        let ball = app.world_mut().spawn(Ball { player }).id();
        (app, ball)
    }

    fn win(app: &mut App, ball: Entity) {
        let goal = app.world_mut().spawn(Goal).id();
        touch(app, ball, goal);
        app.update();
        app.update();
        assert_eq!(
            *app.world().resource::<State<OriginalPhase>>().get(),
            OriginalPhase::Results
        );
    }

    fn top_ten_len(app: &App) -> usize {
        app.world()
            .resource::<Save>()
            .0
            .levels
            .get("original/a.map")
            .map_or(0, |level| level.top_ten.len())
    }

    #[test]
    fn win_is_recorded_once() {
        let (mut app, ball) = app_recording(Some("Sam"));
        win(&mut app, ball);
        assert_eq!(top_ten_len(&app), 1);
        for _ in 0..3 {
            app.update();
        }
        assert_eq!(top_ten_len(&app), 1);

        // Entering Results again without a new win records nothing more.
        app.world_mut()
            .resource_mut::<NextState<OriginalPhase>>()
            .set(OriginalPhase::Results);
        app.update();
        app.update();
        assert_eq!(top_ten_len(&app), 1);

        // Retry and Menu pressed on the same frame: still one entry, no panic.
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::KeyR);
        keys.press(KeyCode::Escape);
        app.insert_resource(keys);
        app.update();
        app.update();
        assert_eq!(top_ten_len(&app), 1);
    }

    #[test]
    fn a_first_win_keeps_the_time_limit() {
        let (mut app, ball) = app_recording(Some("Sam"));
        win(&mut app, ball);
        let level = &app.world().resource::<Save>().0.levels["original/a.map"];
        // `app_recording` runs a 60-second level.
        assert_eq!(level.time_limit, Some(60.0));
    }

    #[test]
    fn starting_a_level_fills_in_old_saves_time_limit() {
        let mut app = app_with_set(0);
        let mut save = app.world_mut().resource_mut::<Save>();
        save.0.add_profile("Sam").unwrap();
        save.0.record_win("original/a.map", "Sam", GOALS, 20.0, 0);
        app.insert_resource(Run(RunState::new(45.0, 0)));
        app.update();
        let level = &app.world().resource::<Save>().0.levels["original/a.map"];
        assert_eq!(level.time_limit, Some(45.0));
    }

    #[test]
    fn losing_records_nothing() {
        let (mut app, ball) = app_recording(Some("Sam"));
        let zone = app.world_mut().spawn(FallZone).id();
        touch(&mut app, ball, zone);
        app.update();
        app.update();
        assert!(app.world().resource::<Save>().0.levels.is_empty());
    }

    #[test]
    fn win_without_profile_records_nothing() {
        let (mut app, ball) = app_recording(None);
        win(&mut app, ball);
        assert!(app.world().resource::<Save>().0.levels.is_empty());
        assert!(!app.world().contains_resource::<LastWin>());
    }

    #[test]
    fn win_reports_new_stars() {
        let (mut app, ball) = app_recording(Some("Sam"));
        win(&mut app, ball);
        let report = app.world().resource::<LastWin>().report;
        // 60 s left at most (one or two frames used): coins (0 needed) and both time stars.
        assert_eq!(report.run_stars, [true, true, true]);
        assert_eq!(report.new_stars, [true, true, true]);
        assert_eq!(report.rank, Some(0));
    }

    #[test]
    fn coin_counts_once() {
        let (mut app, ball) = app(5);
        let coin = app.world_mut().spawn(Coin { value: 1 }).id();
        touch(&mut app, ball, coin);
        touch(&mut app, ball, coin);
        app.update();
        assert_eq!(app.world().resource::<Run>().0.coins, 1);
        assert!(app.world().get_entity(coin).is_err(), "coin is removed");
    }

    #[test]
    fn touching_open_goal_wins() {
        let (mut app, ball) = app(0);
        let goal = app.world_mut().spawn(Goal).id();
        touch(&mut app, ball, goal);
        app.update();
        assert!(matches!(
            app.world().resource::<Run>().0.outcome(),
            Some(Outcome::Won { .. })
        ));
        app.update();
        assert_eq!(
            *app.world().resource::<State<OriginalPhase>>().get(),
            OriginalPhase::Results
        );
    }

    fn countdown() -> CalibrationCountdown {
        CalibrationCountdown(Timer::from_seconds(4.0, TimerMode::Once))
    }

    #[test]
    fn calibrating_stops_the_clock_and_the_physics() {
        let (mut app, _) = app(0);
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_millis(100),
        ));
        app.init_resource::<Time<Physics>>();
        app.insert_resource(countdown());
        for _ in 0..5 {
            app.update();
        }
        assert_eq!(app.world().resource::<Run>().0.time_left, 60.0);
        assert!(app.world().resource::<Time<Physics>>().is_paused());

        app.world_mut().remove_resource::<CalibrationCountdown>();
        app.update();
        app.update();
        assert!(app.world().resource::<Run>().0.time_left < 60.0);
        assert!(!app.world().resource::<Time<Physics>>().is_paused());
    }

    #[test]
    fn leaving_the_game_ends_calibration() {
        let (mut app, _) = app(0);
        app.insert_resource(countdown());
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Menu);
        app.update();
        assert!(!app.world().contains_resource::<CalibrationCountdown>());
    }

    #[test]
    fn touching_fall_zone_fails() {
        let (mut app, ball) = app(0);
        let zone = app.world_mut().spawn(crate::level::FallZone).id();
        touch(&mut app, ball, zone);
        app.update();
        assert_eq!(
            app.world().resource::<Run>().0.outcome(),
            Some(&Outcome::Failed(FailReason::Fell))
        );
    }
}
