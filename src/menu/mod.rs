//! The menu between loading and playing: Home, a page per mini-game, stats and profiles.
//!
//! The menu is [`AppState::Menu`]; which screen shows is the [`MenuScreen`] sub-state. Each
//! screen spawns its UI on `OnEnter(MenuScreen::X)` with `DespawnOnExit(MenuScreen::X)`, so
//! switching screens is just setting the state. Buttons trigger the events below; observers
//! turn those into state changes, so the same event works from a button, a key, or a test.
use bevy::prelude::*;

pub mod frame;
pub mod game_page;
pub mod home;
pub mod party;
pub mod profiles;
pub mod stats;

use crate::{
    level::{CurrentLevel, LevelEntry, LevelSet, LevelSets},
    minigames::{MiniGameKind, putt::PuttCourse},
    progress::SaveData,
    save::Save,
    state::{AppState, MenuScreen, MiniGame},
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

/// Open a mini-game's page.
#[derive(Event, Debug, Clone, Copy)]
pub struct OpenGame(pub MiniGameKind);

/// Go up one level: the arrow in the header, Esc, or gamepad East.
#[derive(Event, Debug, Clone, Copy, Default)]
pub struct Back;

/// Which mini-game the page and the stats screen show.
#[derive(Resource, Debug, Default)]
pub struct MenuGame(pub MiniGameKind);

/// What to focus on the next Home or mini-game page, once.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ReturnFocus {
    /// The screen's usual first button.
    #[default]
    Default,
    Card(MiniGameKind),
    Level(CurrentLevel),
    /// "Play the course".
    Course,
}

/// The screen that the profiles screen goes back to: the one it was opened from.
#[derive(Resource, Debug, Default)]
pub struct ProfilesReturn(pub MenuScreen);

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
            .add_observer(open_game)
            .add_observer(go_back)
            .init_resource::<MenuGame>()
            .init_resource::<ReturnFocus>()
            .init_resource::<ProfilesReturn>()
            .add_systems(OnEnter(AppState::Loading), spawn_camera(AppState::Loading))
            .add_systems(OnEnter(AppState::Menu), spawn_camera(AppState::Menu))
            .add_systems(Update, back_keys.run_if(in_state(AppState::Menu)));
        home::build(app);
        game_page::build(app);
        party::build(app);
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

/// Opens the menu on `screen`, or on the profiles screen if no profile is picked yet.
///
/// Use this wherever the game goes to the menu. It picks the screen in the same breath as the
/// state change, so the menu opens directly on it: a sub-state created while its `NextState`
/// is already set starts on that value. (Picking it later, in `OnEnter(AppState::Menu)`,
/// would build another screen first and switch a frame later.)
pub fn open_menu(
    save: &SaveData,
    app_state: &mut NextState<AppState>,
    next: &mut NextState<MenuScreen>,
    screen: MenuScreen,
) {
    app_state.set(AppState::Menu);
    next.set(if save.active_profile.is_none() {
        MenuScreen::Profiles
    } else {
        screen
    });
}

fn play_level(
    play: On<PlayLevel>,
    mut commands: Commands,
    mut next: ResMut<NextState<AppState>>,
    mut mini_game: ResMut<NextState<MiniGame>>,
) {
    commands.insert_resource(play.0);
    next.set(AppState::Playing);
    // Like the menu's screen in `open_menu`: `MiniGame` starts on this value.
    mini_game.set(play.0.mini_game.state());
}

/// Esc, or gamepad Start/Select: a player wants out of the game and into the menu.
pub fn wants_menu(keys: &Option<Res<ButtonInput<KeyCode>>>, gamepads: &Query<&Gamepad>) -> bool {
    keys.as_ref()
        .is_some_and(|keys| keys.just_pressed(KeyCode::Escape))
        || gamepads.iter().any(|pad| {
            pad.just_pressed(GamepadButton::Start) || pad.just_pressed(GamepadButton::Select)
        })
}

/// Leaving a game opens its page, with focus on what was just played.
#[allow(clippy::too_many_arguments)]
fn back_to_menu(
    _: On<BackToMenu>,
    save: Res<Save>,
    played: Option<Res<CurrentLevel>>,
    course: Option<Res<PuttCourse>>,
    mut game: ResMut<MenuGame>,
    mut focus: ResMut<ReturnFocus>,
    mut profiles_return: ResMut<ProfilesReturn>,
    mut app_state: ResMut<NextState<AppState>>,
    mut screen: ResMut<NextState<MenuScreen>>,
) {
    if let Some(played) = played {
        game.0 = played.mini_game;
        *focus = if course.is_some() {
            ReturnFocus::Course
        } else {
            ReturnFocus::Level(*played)
        };
    }
    profiles_return.0 = MenuScreen::Home;
    open_menu(&save.0, &mut app_state, &mut screen, MenuScreen::Game);
}

fn show_screen(
    show: On<ShowScreen>,
    screen: Option<Res<State<MenuScreen>>>,
    mut profiles_return: ResMut<ProfilesReturn>,
    mut next: ResMut<NextState<MenuScreen>>,
) {
    if show.0 == MenuScreen::Profiles
        && let Some(from) = screen
        && *from.get() != MenuScreen::Profiles
    {
        profiles_return.0 = *from.get();
    }
    next.set(show.0);
}

fn open_game(
    open: On<OpenGame>,
    mut game: ResMut<MenuGame>,
    mut next: ResMut<NextState<MenuScreen>>,
) {
    game.0 = open.0;
    next.set(MenuScreen::Game);
}

/// Esc / gamepad East means [`Back`], as the arrow in the header does.
fn back_keys(
    mut keys: Option<ResMut<ButtonInput<KeyCode>>>,
    gamepads: Query<&Gamepad>,
    party: Res<party::PartySetup>,
    mut commands: Commands,
) {
    // `clear_just_pressed` also uses the press up, so that it doesn't answer the party screen's
    // question about controllers as well. There, any *gamepad* button is an answer.
    let escape = keys
        .as_mut()
        .is_some_and(|keys| keys.clear_just_pressed(KeyCode::Escape));
    let east = !party.asking()
        && gamepads
            .iter()
            .any(|pad| pad.just_pressed(GamepadButton::East));
    if escape || east {
        commands.trigger(Back);
    }
}

/// Goes up one level: out of whatever is open on this screen, else to the screen above.
#[allow(clippy::too_many_arguments)]
fn go_back(
    _: On<Back>,
    screen: Option<Res<State<MenuScreen>>>,
    save: Res<Save>,
    pending_delete: Res<profiles::PendingDelete>,
    stats: Res<stats::StatsView>,
    mut party: ResMut<party::PartySetup>,
    game: Res<MenuGame>,
    profiles_return: Res<ProfilesReturn>,
    mut focus: ResMut<ReturnFocus>,
    mut next: ResMut<NextState<MenuScreen>>,
    mut commands: Commands,
) {
    let Some(screen) = screen else {
        return;
    };
    match screen.get() {
        // The top.
        MenuScreen::Home => {}
        MenuScreen::Game => {
            *focus = ReturnFocus::Card(game.0);
            next.set(MenuScreen::Home);
        }
        MenuScreen::Stats if stats.top_ten_open() => {
            commands.trigger(stats::StatsAction::CloseTopTen);
        }
        MenuScreen::Party if party.asking() => party.stop_asking(),
        MenuScreen::Stats | MenuScreen::Party => next.set(MenuScreen::Game),
        // "No" to "delete this profile?" (focus goes back to the Delete button).
        MenuScreen::Profiles if pending_delete.0.is_some() => {
            commands.trigger(profiles::ProfileAction::ConfirmDelete(false));
        }
        // There's no way on without a profile.
        MenuScreen::Profiles if save.0.active_profile.is_none() => {}
        MenuScreen::Profiles => next.set(profiles_return.0),
    }
}

/// A mini-game's levels, in order; none if its set isn't there.
fn levels_of<'a>(
    kind: MiniGameKind,
    sets: Option<&LevelSets>,
    set_assets: Option<&'a Assets<LevelSet>>,
) -> &'a [LevelEntry] {
    sets.and_then(|sets| set_assets?.get(sets.0.get(&kind)?))
        .map_or(&[], |set| &set.levels)
}

#[cfg(test)]
mod layout_tests;
#[cfg(test)]
mod nav_tests;
#[cfg(test)]
pub(crate) mod tests;
