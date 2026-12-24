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
use bevy_trenchbroom::{
    class::{ChoicesKey, QuakeClassPropertyType},
    fgd::FgdType,
    prelude::*,
};

/// The level's static geometry. (A level's rules, like its time limit and star goals, live in
/// its [`super::LevelSet`] entry, not in the map.)
#[solid_class(hooks(SceneHooks::new().convex_collider()))]
#[derive(Debug, Clone, Default)]
pub struct Worldspawn;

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

/// The bottom of a putt hole's cup: a ball that touches it is sunk. It sits below the green, so
/// a fast ball passes over it. Texture it with `trigger`.
#[solid_class(hooks(SceneHooks::new().convex_collider().with(Sensor)))]
#[derive(Debug, Clone, Default)]
pub struct Hole;

/// Solid blocks above where balls roll, such as a tunnel's lid. One turns see-through while it
/// hides the ball, but not while the ball is under it.
#[solid_class(base(Visibility), hooks(SceneHooks::new().convex_collider()))]
#[derive(Debug, Clone, Default)]
pub struct Cover;

/// Flowing water: balls float along on it, and it turns water wheels. Its surface is the top of
/// its (box-shaped) brush. Texture it with `water`.
#[solid_class(
    base(Visibility),
    hooks(SceneHooks::new().convex_collider().with(Sensor)),
)]
#[derive(Debug, Clone)]
pub struct River {
    /// Which way it flows, in degrees, as for a `ball_start`: 0 is along +X.
    #[class(default = 0.0)]
    pub angle: f32,
    /// How fast it flows, in metres per second.
    #[class(default = 1.6)]
    pub speed: f32,
}

impl Default for River {
    fn default() -> Self {
        Self {
            angle: 0.0,
            speed: 1.6,
        }
    }
}

impl River {
    /// The water's velocity, in Bevy's axes (the editor's +X is Bevy's -Z).
    pub fn flow(&self) -> Vec3 {
        Quat::from_rotation_y(self.angle.to_radians()) * Vec3::NEG_Z * self.speed
    }
}

/// A water wheel, placed by the middle of its axle. It needs a [`River`] under it, flowing the
/// way its angle points. See [`crate::machines::water_wheel`].
#[point_class(
    base(Transform, Visibility),
    model("models/water_wheel.glb"),
    color(120 80 40),
    size(-104 -32 -104, 104 32 104),
)]
#[derive(Debug, Clone, Default)]
pub struct WaterWheel;

/// A windmill, placed by its sails' axle, 128 units above the green. Balls go through the gateway
/// in its foot the way its angle points; the sails sweep past the near side. The floor inside is
/// the level's, and should fall towards the way out. See [`crate::machines::windmill`].
#[point_class(
    base(Transform, Visibility),
    model("models/windmill_tower.glb"),
    color(220 210 180),
    size(-8 -96 -128, 132 96 93),
)]
#[derive(Debug, Clone)]
pub struct Windmill {
    /// How fast the sails turn, in radians per second.
    #[class(default = 1.0)]
    pub speed: f32,
}

impl Default for Windmill {
    fn default() -> Self {
        Self { speed: 1.0 }
    }
}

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

/// What a [`Pickup`] gives.
#[derive(Reflect, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum PickupKind {
    #[default]
    DoubleHop,
    Boost,
}

/// How a kind is written in a map, and offered as a list of choices in the editor. (Deriving
/// `FgdType` would do this too, but name them `DoubleHop`, unlike everything else in a map.)
impl FgdType for PickupKind {
    const PROPERTY_TYPE: QuakeClassPropertyType = QuakeClassPropertyType::Choices(&[
        (ChoicesKey::String("double_hop"), "Double hop"),
        (ChoicesKey::String("boost"), "Boost"),
    ]);

    fn fgd_parse(input: &str) -> bevy_trenchbroom::anyhow::Result<Self> {
        match input {
            "double_hop" => Ok(Self::DoubleHop),
            "boost" => Ok(Self::Boost),
            _ => Err(bevy_trenchbroom::anyhow::anyhow!(
                "{input} isn't a kind of pickup: use double_hop or boost"
            )),
        }
    }

    fn fgd_to_string_unquoted(&self) -> String {
        match self {
            Self::DoubleHop => "double_hop",
            Self::Boost => "boost",
        }
        .into()
    }
}

/// An ability to pick up. A ball holds one at a time; it comes back a while after it's taken.
/// See [`crate::abilities::pickup`].
#[point_class(base(Transform, Visibility), color(80 200 255), size(-16 -16 -16, 16 16 16))]
#[derive(Debug, Clone, Default)]
pub struct Pickup {
    /// What it gives: `double_hop` or `boost`.
    pub kind: PickupKind,
}

/// Touching this means the ball fell off the level. Texture it with `trigger`; those faces are
/// removed when the level loads, so it's invisible in the game.
#[solid_class(hooks(SceneHooks::new().convex_collider().with(Sensor)))]
#[derive(Debug, Clone, Default)]
pub struct FallZone;
