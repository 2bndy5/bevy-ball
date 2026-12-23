//! The putt mini-game: aim, putt, and sink the ball in as few strokes as you can, taking turns.
//!
//! The rules of a round are plain data in [`round`]; the rest connects them to the game world.
use bevy::prelude::*;

use crate::{
    level::{LevelRoot, despawn_level},
    menu::{BackToMenu, wants_menu},
    state::MiniGame,
};

pub mod round;

pub struct PuttPlugin;

impl Plugin for PuttPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, quit.run_if(in_state(MiniGame::Putt)))
            .add_systems(OnExit(MiniGame::Putt), leave_putt);
    }
}

/// Esc / Start / Select abandons the round and opens the menu.
fn quit(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    gamepads: Query<&Gamepad>,
    mut commands: Commands,
) {
    if wants_menu(&keys, &gamepads) {
        commands.trigger(BackToMenu);
    }
}

fn leave_putt(mut commands: Commands, roots: Query<Entity, With<LevelRoot>>) {
    despawn_level(&mut commands, &roots);
}
