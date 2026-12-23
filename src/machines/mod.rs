//! Machines: parts of a level that move by themselves and push balls around.
//!
//! A machine's place in a level is a TrenchBroom entity (see [`crate::level::entities`]). Its
//! shape comes from a model made in Blender: `models/*.blend` is the original, and `nur models`
//! exports it to `assets/models/*.glb`, which the game loads. In a model, objects named `col_*`
//! are the physics shapes, simple and never drawn; everything else is only for show, so a
//! prettier model can't change how a machine plays.
//!
//! - [`glass`]: see-through blocks, for tunnels' lids.
//! - [`fade`]: makes a machine see-through while it hides the ball.
//! - [`river`]: water that floats balls, carries them along and pushes paddles.
//! - [`water_wheel`]: a wheel the river turns, which lifts balls.
//! - [`windmill`]: a tower with a gateway, and sails that sweep past it.
use avian3d::prelude::{AngularVelocity, Collider, Collisions};
use bevy::{
    ecs::system::SystemParam,
    gltf::{Gltf, GltfMesh, GltfNode},
    prelude::*,
    world_serialization::WorldAssetRoot,
};

use crate::{ball::BALL_RADIUS, minigames::putt::physics::Resting};
use river::{Rivers, submerged, water_at};
use water_wheel::Rotor;

pub mod fade;
pub mod glass;
pub mod river;
#[cfg(test)]
mod trials;
pub mod water_wheel;
pub mod windmill;

/// Objects in a model whose names start with this are physics shapes.
const COLLISION_PREFIX: &str = "col_";

/// A wheel turning slower than this (radians per second) has been stopped. The river turns it at
/// about 1.
const STOPPED: f32 = 0.1;

const WATER_WHEEL: &str = "models/water_wheel.glb";
const WINDMILL_TOWER: &str = "models/windmill_tower.glb";
const WINDMILL_SAILS: &str = "models/windmill_sails.glb";

/// Every machine's model. The menu doesn't open before they've loaded (see
/// `start_when_level_sets_load`), so a level never starts without its machines.
#[derive(Resource, Debug, Clone)]
pub struct MachineModels {
    pub water_wheel: Handle<Gltf>,
    pub windmill_tower: Handle<Gltf>,
    pub windmill_sails: Handle<Gltf>,
}

impl MachineModels {
    /// Starts loading every model.
    pub fn load(assets: &AssetServer) -> Self {
        Self {
            water_wheel: assets.load(WATER_WHEEL),
            windmill_tower: assets.load(WINDMILL_TOWER),
            windmill_sails: assets.load(WINDMILL_SAILS),
        }
    }

    /// Each model's file and handle.
    pub fn all(&self) -> impl Iterator<Item = (&'static str, &Handle<Gltf>)> {
        [
            (WATER_WHEEL, &self.water_wheel),
            (WINDMILL_TOWER, &self.windmill_tower),
            (WINDMILL_SAILS, &self.windmill_sails),
        ]
        .into_iter()
    }
}

/// A see-through copy of `material`, for a level or a model to use instead: other things may
/// share the original. `alpha` is from 0, invisible, to 1, solid.
///
/// By default a material's alpha is ignored. With [`AlphaMode::Blend`] what's behind shows
/// through; such things are drawn after all the solid ones, farthest first.
pub fn see_through(material: &StandardMaterial, alpha: f32) -> StandardMaterial {
    let mut copy = material.clone();
    copy.alpha_mode = AlphaMode::Blend;
    copy.base_color.set_alpha(alpha);
    copy
}

/// Everything needed to look inside a loaded model.
#[derive(SystemParam)]
pub struct ModelParts<'w> {
    gltfs: Res<'w, Assets<Gltf>>,
    nodes: Res<'w, Assets<GltfNode>>,
    gltf_meshes: Res<'w, Assets<GltfMesh>>,
    meshes: Res<'w, Assets<Mesh>>,
}

impl ModelParts<'_> {
    /// A model's physics shape, and the scene to show. `None` until it has loaded.
    pub fn get(&self, model: &Handle<Gltf>) -> Option<(Collider, Option<WorldAssetRoot>)> {
        let model = self.gltfs.get(model)?;
        let shape = collision_shape(model, &self.nodes, &self.gltf_meshes, &self.meshes)?;
        Some((shape, model.default_scene.clone().map(WorldAssetRoot)))
    }
}

/// Machines and their models. Needs the asset server and physics, so like
/// [`crate::level::LevelPlugin`] it isn't part of the headless [`crate::GamePlugin`].
pub struct MachinePlugin;

impl Plugin for MachinePlugin {
    fn build(&self, app: &mut App) {
        let models = MachineModels::load(app.world().resource::<AssetServer>());
        app.insert_resource(models);
        fade::build(app);
        glass::build(app);
        river::build(app);
        water_wheel::build(app);
        windmill::build(app);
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
        let models = app.world().resource::<MachineModels>().clone();
        update_until(&mut app, |app| {
            let assets = app.world().resource::<AssetServer>();
            models
                .all()
                .all(|(_, model)| assets.is_loaded_with_dependencies(model))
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
    fn windmill_models_have_their_shapes() {
        let app = machine_app();
        let world = app.world();
        let models = world.resource::<MachineModels>();
        let gltfs = world.resource::<Assets<Gltf>>();
        let nodes = world.resource::<Assets<GltfNode>>();
        let shape = |model: &Handle<Gltf>| {
            let model = gltfs.get(model).unwrap();
            collision_shape(model, nodes, world.resource(), world.resource()).expect("a shape")
        };
        let sails = gltfs.get(&models.windmill_sails).unwrap();
        let hulls = sails
            .nodes
            .iter()
            .filter(|node| nodes.get(*node).unwrap().name.starts_with(COLLISION_PREFIX));
        assert_eq!(hulls.count(), 4);
        let aabb = shape(&models.windmill_sails).aabb(Vec3::ZERO, Quat::IDENTITY, 0.0);
        let size = aabb.max - aabb.min;
        assert!((size.x - 3.8).abs() < 0.1, "{size}");
        assert!((size.y - 3.8).abs() < 0.1, "{size}");

        // A ball on the ground, 2 m below the axle, all the way through the gateway.
        let tower = shape(&models.windmill_tower);
        let hits = |x: f32, z: f32| {
            let at = Vec3::new(x, BALL_RADIUS + 0.01 - 2.0, z);
            tower.contains_point(Vec3::ZERO, Quat::IDENTITY, at)
                || tower.distance_to_point(Vec3::ZERO, Quat::IDENTITY, at, true) < BALL_RADIUS
        };
        for step in 0..=20 {
            let z = 0.3 - step as f32 * 0.14;
            assert!(!hits(0.0, z), "blocked at z {z}");
        }
        for x in [-0.9, 0.9] {
            assert!(hits(x, -1.0), "no wall at x {x}");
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
