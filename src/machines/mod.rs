//! Machines: parts of a level that move by themselves and push balls around.
//!
//! A machine's place in a level is a TrenchBroom entity (see [`crate::level::entities`]). Its
//! shape comes from a model made in Blender: `models/*.blend` is the original, and `nur models`
//! exports it to `assets/models/*.glb`, which the game loads. In a model, objects named `col_*`
//! are the physics shapes, simple and never drawn; everything else is only for show, so a
//! prettier model can't change how a machine plays.
//!
//! - [`river`]: water that floats balls, carries them along and pushes paddles.
//! - [`water_wheel`]: a wheel the river turns, which lifts balls.
use avian3d::prelude::{AngularVelocity, Collider, Collisions};
use bevy::{
    gltf::{Gltf, GltfMesh, GltfNode},
    prelude::*,
};

use crate::{ball::BALL_RADIUS, minigames::putt::physics::Resting};
use river::{Rivers, submerged, water_at};
use water_wheel::Rotor;

pub mod river;
#[cfg(test)]
mod trials;
pub mod water_wheel;

/// Objects in a model whose names start with this are physics shapes.
const COLLISION_PREFIX: &str = "col_";

/// A wheel turning slower than this (radians per second) has been stopped. The river turns it at
/// about 1.
const STOPPED: f32 = 0.1;

const WATER_WHEEL: &str = "models/water_wheel.glb";

/// Every machine's model. The menu doesn't open before they've loaded (see
/// `start_when_level_sets_load`), so a level never starts without its machines.
#[derive(Resource, Debug, Clone)]
pub struct MachineModels {
    pub water_wheel: Handle<Gltf>,
}

impl MachineModels {
    /// Each model's file and handle.
    pub fn all(&self) -> impl Iterator<Item = (&'static str, &Handle<Gltf>)> {
        [(WATER_WHEEL, &self.water_wheel)].into_iter()
    }
}

/// Machines and their models. Needs the asset server and physics, so like
/// [`crate::level::LevelPlugin`] it isn't part of the headless [`crate::GamePlugin`].
pub struct MachinePlugin;

impl Plugin for MachinePlugin {
    fn build(&self, app: &mut App) {
        let water_wheel = app.world().resource::<AssetServer>().load(WATER_WHEEL);
        app.insert_resource(MachineModels { water_wheel });
        river::build(app);
        water_wheel::build(app);
        app.add_systems(FixedUpdate, hold_balls);
    }
}

/// Notes which putt balls are in the water, or against a wheel they have stopped. One that comes
/// to rest there is pinned, so the player gets it back for free instead of having to putt it from
/// under the wheel. (Beside a wheel that still turns is as good a place as any.)
fn hold_balls(
    mut balls: Query<(Entity, &GlobalTransform, &mut Resting)>,
    rivers: Rivers,
    rotors: Query<&AngularVelocity, With<Rotor>>,
    contacts: Collisions,
) {
    for (ball, transform, mut resting) in &mut balls {
        let at = transform.translation();
        let wet =
            water_at(&rivers, at, BALL_RADIUS).is_some_and(|(_, top)| submerged(at.y, top) > 0.0);
        // A wheel's collider is the rotor itself, so it's one of the two bodies touching.
        let wedged = || {
            contacts
                .collisions_with(ball)
                .flat_map(|contact| [contact.body1, contact.body2])
                .flatten()
                .any(|body| rotors.get(body).is_ok_and(|spin| spin.length() < STOPPED))
        };
        resting.held = wet || wedged();
    }
}

/// The physics shape of a model: one convex hull for each of its `col_*` objects. `None` until
/// the model has loaded, or if it has no such objects.
pub fn collision_shape(
    model: &Gltf,
    nodes: &Assets<GltfNode>,
    gltf_meshes: &Assets<GltfMesh>,
    meshes: &Assets<Mesh>,
) -> Option<Collider> {
    let mut shapes = Vec::new();
    for node in &model.nodes {
        let node = nodes.get(node)?;
        if !node.name.starts_with(COLLISION_PREFIX) {
            continue;
        }
        // (A glTF mesh is a list of parts, one per material.)
        for part in &gltf_meshes.get(node.mesh.as_ref()?)?.primitives {
            let hull = Collider::convex_hull_from_mesh(meshes.get(&part.mesh)?)?;
            shapes.push((node.transform.translation, node.transform.rotation, hull));
        }
    }
    (!shapes.is_empty()).then(|| Collider::compound(shapes))
}

#[cfg(test)]
pub(crate) mod tests {
    use avian3d::prelude::SimpleCollider;
    use bevy::gltf::GltfPlugin;

    use super::*;
    use crate::ball::tests::physics_app_with;

    /// A headless world with physics and working machines, their models loaded.
    pub(crate) fn machine_app() -> App {
        let mut app = physics_app_with(|app| {
            app.add_plugins((
                bevy::image::ImagePlugin::default(),
                GltfPlugin::default(),
                MachinePlugin,
            ));
        });
        let model = app.world().resource::<MachineModels>().water_wheel.clone();
        update_until(&mut app, |app| {
            app.world()
                .resource::<AssetServer>()
                .is_loaded_with_dependencies(&model)
        });
        app
    }

    /// Updates until `done`: files load on other threads, so the number of updates varies.
    pub(crate) fn update_until(app: &mut App, done: impl Fn(&App) -> bool) {
        let started = std::time::Instant::now();
        while !done(app) {
            assert!(started.elapsed().as_secs() < 20, "took too long");
            app.update();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    #[test]
    fn the_wheel_model_has_its_collision_shapes() {
        let app = machine_app();
        let world = app.world();
        let nodes = world.resource::<Assets<GltfNode>>();
        let models = world.resource::<Assets<Gltf>>();
        let model = &world.resource::<MachineModels>().water_wheel;
        let model = models.get(model).unwrap();
        // 6 paddles, 6 lips, the drum and the side disc.
        let shapes = model
            .nodes
            .iter()
            .filter(|node| nodes.get(*node).unwrap().name.starts_with(COLLISION_PREFIX));
        assert_eq!(shapes.count(), 14);
        let shape = collision_shape(model, nodes, world.resource(), world.resource());
        let aabb = shape
            .expect("a shape")
            .aabb(Vec3::ZERO, Quat::IDENTITY, 0.0);
        let size = aabb.max - aabb.min;
        assert!((size.x - 3.2).abs() < 0.1, "{size}");
        assert!((size.y - 3.2).abs() < 0.1, "{size}");
    }

    /// Lets a ball go at `at`, waits for it to stop, and says what that counts as.
    fn stops(at: Vec3, level: impl FnOnce(&mut World)) -> Resting {
        use crate::{
            ball::{Ball, ball_bundle, tests::physics_app},
            minigames::putt::physics::{self, PuttBall, surface},
        };
        let mut app = physics_app();
        physics::build(&mut app);
        river::build(&mut app);
        app.add_systems(FixedUpdate, hold_balls);
        level(app.world_mut());
        let player = app.world_mut().spawn_empty().id();
        let ball = app
            .world_mut()
            .spawn((
                Ball { player },
                PuttBall { member: 0 },
                ball_bundle(BALL_RADIUS),
                Transform::from_translation(at),
            ))
            .insert(surface())
            .id();
        for _ in 0..240 {
            app.update();
        }
        *app.world().get::<Resting>(ball).unwrap()
    }

    /// Something solid whose top is at `top`.
    fn slab(top: f32) -> impl Bundle {
        use avian3d::prelude::RigidBody;
        (
            RigidBody::Static,
            Collider::cuboid(8.0, 1.0, 8.0),
            Transform::from_xyz(0.0, top - 0.5, 0.0),
        )
    }

    /// Still water, from y = -2 up to y = 0.
    fn pond() -> impl Bundle {
        use avian3d::prelude::{RigidBody, Sensor};
        (
            crate::level::River {
                angle: 0.0,
                speed: 0.0,
            },
            Sensor,
            RigidBody::Static,
            Collider::cuboid(8.0, 2.0, 8.0),
            Transform::from_xyz(0.0, -1.0, 0.0),
        )
    }

    #[test]
    fn a_ball_pinned_under_water_is_jammed() {
        // Between the bed and something just above it.
        let bed = -1.5;
        let resting = stops(Vec3::new(0.0, bed + BALL_RADIUS, 0.0), |world| {
            world.spawn(pond());
            world.spawn(slab(bed));
            world.spawn(slab(bed + 2.0 * BALL_RADIUS + 1.0));
        });
        assert!(resting.at_rest() && resting.jammed(), "{resting:?}");
    }

    #[test]
    fn a_ball_wedged_on_the_wheel_is_jammed() {
        let resting = stops(Vec3::new(0.0, BALL_RADIUS, 0.0), |world| {
            world.spawn((Rotor, slab(0.0)));
        });
        assert!(resting.at_rest() && resting.jammed(), "{resting:?}");
    }

    #[test]
    fn a_ball_beside_the_turning_wheel_can_be_played() {
        let resting = stops(Vec3::new(0.0, BALL_RADIUS, 0.0), |world| {
            // Turning under the middle of the ball, so it doesn't carry the ball off.
            world.spawn((Rotor, slab(0.0), AngularVelocity(Vec3::Y)));
        });
        assert!(resting.at_rest() && !resting.jammed(), "{resting:?}");
    }

    #[test]
    fn a_ball_on_the_bank_can_be_played() {
        // Over the river's edge, but dry.
        let resting = stops(Vec3::new(0.0, 0.3 + BALL_RADIUS, 0.0), |world| {
            world.spawn(pond());
            world.spawn(slab(0.3));
        });
        assert!(resting.at_rest() && !resting.jammed(), "{resting:?}");
    }
}
