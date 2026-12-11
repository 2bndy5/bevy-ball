//! bevy-ball's level entity types, as they appear in TrenchBroom.
//!
//! TrenchBroom (like Quake) describes entities with *classes*. bevy_trenchbroom maps each class
//! to a Bevy [`Component`]: the `#[point_class]` / `#[solid_class]` attributes derive what's
//! needed, the struct's fields become the entity's properties in the editor, and when a level
//! loads, each map entity becomes a Bevy entity with that component, fields filled in from the
//! map. The editor's entity definitions (the FGD file) are generated from these same types, so
//! there is exactly one place to change an entity type.
//!
//! - *Point* classes are a single position (with `base(Transform)`, they get the map entity's
//!   `origin` and `angle` as a [`Transform`]).
//! - *Solid* classes are made of brushes (convex shapes), which bevy_trenchbroom turns into
//!   meshes, and with `.convex_collider()` into an Avian collider on the entity.
//!
//! Scene hooks (`hooks(...)`) run while the level's *scene* is built, in a separate world, before
//! it is spawned into the game. Things that need our own assets (like the coin mesh) are added
//! later in the main world by observers instead; see [`super::LevelPlugin`].
use avian3d::prelude::*;
use bevy::prelude::*;
use bevy_trenchbroom::prelude::*;

/// The level's static geometry, and its settings.
#[solid_class(hooks(SceneHooks::new().convex_collider()))]
#[derive(Debug, Clone)]
pub struct Worldspawn {
    /// The level's name, shown when it starts.
    pub title: String,
    /// Seconds allowed to reach the goal.
    #[class(default = 60)]
    pub time_limit: f32,
    /// Coins needed before the goal opens.
    pub coins_required: u32,
    /// Star goal: collect at least this many coins (counting each coin's value).
    pub star_coins: u32,
    /// Star goal: finish with at least this many seconds left (the easier time star).
    pub star_time: f32,
    /// Star goal: finish with at least this many seconds left (the harder time star).
    pub star_time_hard: f32,
}

impl Default for Worldspawn {
    fn default() -> Self {
        Self {
            title: String::new(),
            time_limit: 60.0,
            coins_required: 0,
            star_coins: 0,
            star_time: 0.0,
            star_time_hard: 0.0,
        }
    }
}

impl Worldspawn {
    /// The level's three star goals.
    pub fn star_goals(&self) -> crate::progress::StarGoals {
        crate::progress::StarGoals {
            coins: self.star_coins,
            time: self.star_time,
            time_hard: self.star_time_hard,
        }
    }
}

/// Where the ball starts. Its angle sets which way the camera initially faces.
#[point_class(base(Transform), color(255 255 0), size(-8 -8 -8, 8 8 8))]
#[derive(Debug, Clone, Default)]
pub struct BallStart;

/// The goal: roll into it to finish the level. Locked until enough coins are collected.
#[solid_class(
    base(Visibility),
    hooks(SceneHooks::new().convex_collider().with(Sensor)),
)]
#[derive(Debug, Clone, Default)]
pub struct Goal;

/// A coin to collect.
#[point_class(base(Transform, Visibility), color(255 200 0), size(-12 -12 -12, 12 12 12))]
#[derive(Debug, Clone)]
pub struct Coin {
    /// How many coins this counts as.
    #[class(default = 1)]
    pub value: u32,
}

impl Default for Coin {
    fn default() -> Self {
        Self { value: 1 }
    }
}

/// Touching this means the ball fell off the level. Texture it with `trigger`; those faces are
/// removed when the level loads, so it's invisible in the game.
#[solid_class(hooks(SceneHooks::new().convex_collider().with(Sensor)))]
#[derive(Debug, Clone, Default)]
pub struct FallZone;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::progress::StarGoals;

    #[test]
    fn worldspawn_gives_its_star_goals() {
        let level = Worldspawn {
            star_coins: 4,
            star_time: 20.0,
            star_time_hard: 30.0,
            ..default()
        };
        assert_eq!(
            level.star_goals(),
            StarGoals {
                coins: 4,
                time: 20.0,
                time_hard: 30.0
            }
        );
    }
}
