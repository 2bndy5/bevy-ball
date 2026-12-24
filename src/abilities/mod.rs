//! What a ball can do besides roll: hop, and use what it picks up.
//!
//! Each ability is a component on the ball, so one ball can have it while another doesn't. The
//! mini-games decide *when* a player may use one; how it works is the same in all of them, and
//! nothing here knows which game is being played.
//!
//! - [`hop`]: off the ground, and once more in mid-air with a double hop.
use bevy::prelude::*;

pub mod hop;

pub struct AbilitiesPlugin;

impl Plugin for AbilitiesPlugin {
    fn build(&self, app: &mut App) {
        hop::build(app);
    }
}
