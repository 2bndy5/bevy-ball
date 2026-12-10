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
    /// Waiting for the level list to load. (A main menu will come after this later.)
    #[default]
    Loading,
    /// A mini-game is being played.
    Playing,
}

/// Which mini-game is being played. Only exists while [`AppState::Playing`].
#[derive(SubStates, Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[source(AppState = AppState::Playing)]
pub enum MiniGame {
    #[default]
    Original,
}

/// Registers the states.
pub struct StatePlugin;

impl Plugin for StatePlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<AppState>().add_sub_state::<MiniGame>();
    }
}
