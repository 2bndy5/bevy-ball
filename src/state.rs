//! The app's high-level states.
//!
//! Bevy [`States`] are global "modes" of the app. Systems can be limited to a state with
//! `.run_if(in_state(...))`, and setup/cleanup can run in the `OnEnter`/`OnExit` schedules. A
//! [`SubStates`] type only exists while its *source* state has a given value, which lets each
//! mini-game own its own phases without the rest of the app knowing about them.
use bevy::prelude::*;

/// What the app as a whole is doing.
#[derive(States, Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AppState {
    /// Waiting for the level lists to load.
    #[default]
    Loading,
    /// The menu: mini-games, levels, profiles, stats.
    Menu,
    /// A mini-game is being played.
    Playing,
}

/// Which menu screen is showing. Only exists while [`AppState::Menu`].
#[derive(SubStates, Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[source(AppState = AppState::Menu)]
pub enum MenuScreen {
    /// Pick a mini-game.
    #[default]
    Home,
    /// One mini-game's levels (which one: `crate::menu::MenuGame`).
    Game,
    /// Pick, add or delete a profile.
    Profiles,
    /// Stars, bests and top tens of one mini-game.
    Stats,
    /// Pick who plays the putt course, and on which controllers.
    Party,
}

/// Which mini-game is being played. Only exists while [`AppState::Playing`].
#[derive(SubStates, Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[source(AppState = AppState::Playing)]
pub enum MiniGame {
    #[default]
    Original,
    Putt,
}

/// Registers the states.
pub struct StatePlugin;

impl Plugin for StatePlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<AppState>()
            .add_sub_state::<MenuScreen>()
            .add_sub_state::<MiniGame>();
    }
}
