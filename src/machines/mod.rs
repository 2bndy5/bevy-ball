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
use avian3d::prelude::Collider;
use bevy::{
    gltf::{Gltf, GltfMesh, GltfNode},
    prelude::*,
};

pub mod river;
#[cfg(test)]
mod trials;
pub mod water_wheel;

/// Objects in a model whose names start with this are physics shapes.
const COLLISION_PREFIX: &str = "col_";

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
}
