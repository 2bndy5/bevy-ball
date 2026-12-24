//! What a ball can do besides roll: hop, and use what it picks up.
//!
//! Each ability is a component on the ball, so one ball can have it while another doesn't. The
//! mini-games decide *when* a player may use one; how it works is the same in all of them, and
//! nothing here knows which game is being played.
//!
//! - [`hop`]: off the ground, and once more in mid-air with a double hop.
//! - [`boost`]: a strong push for a moment.
//! - [`ribbon`]: the streak a boosted ball leaves.
//! - [`pickup`]: finding these in a level, holding one, and spending it.
use bevy::prelude::*;

use crate::input::CalibrationCountdown;

pub mod boost;
pub mod hop;
pub mod pickup;
pub mod ribbon;

pub struct AbilitiesPlugin;

impl Plugin for AbilitiesPlugin {
    fn build(&self, app: &mut App) {
        hop::build(app);
        boost::build(app);
        ribbon::build(app);
        pickup::build(app);
    }
}

/// A run condition: whether time stands still for balls, while players settle their phones.
pub fn paused(calibrating: Option<Res<CalibrationCountdown>>) -> bool {
    calibrating.is_some()
}
