//! The water wheel: it turns freely on its axle, driven only by the river, and its sloping
//! buckets lift a ball and let it roll out sideways at the top.
use std::f32::consts::FRAC_PI_2;

use avian3d::prelude::*;
use bevy::{
    gltf::{Gltf, GltfMesh, GltfNode},
    prelude::*,
    world_serialization::{WorldAssetRoot, WorldInstanceReady},
};

use super::{COLLISION_PREFIX, MachineModels, collision_shape, river::Paddles};
use crate::level::WaterWheel;

/// The part that turns. It's a child of its [`WaterWheel`], which is the axle it hangs on.
#[derive(Component, Debug)]
pub struct Rotor;

/// How dense the wheel is, for its weight (water is about 1 on this scale).
const DENSITY: f32 = 0.35;
/// How fast it turns before the river takes over, in radians per second: about its usual speed,
/// so the first ball meets a working wheel.
const START_SPIN: f32 = 0.7;

pub fn build(app: &mut App) {
    app.add_systems(Update, hang_wheels)
        .add_observer(drop_collision_shapes);
}

/// Hangs a turning wheel on each new [`WaterWheel`].
///
/// A [`RevoluteJoint`] is a hinge: it holds two bodies together at a point and lets them turn
/// about one axis only. One is the axle, the [`WaterWheel`] itself, which never moves. The other
/// is the [`Rotor`]. Both rotor and joint are children of the axle, so removing the level
/// removes the lot.
#[allow(clippy::type_complexity)]
fn hang_wheels(
    axles: Query<(Entity, &GlobalTransform), (With<WaterWheel>, Without<RigidBody>)>,
    models: Res<MachineModels>,
    gltfs: Res<Assets<Gltf>>,
    nodes: Res<Assets<GltfNode>>,
    gltf_meshes: Res<Assets<GltfMesh>>,
    meshes: Res<Assets<Mesh>>,
    mut commands: Commands,
) {
    for (axle, at) in &axles {
        let Some(model) = gltfs.get(&models.water_wheel) else {
            continue;
        };
        let Some(shape) = collision_shape(model, &nodes, &gltf_meshes, &meshes) else {
            continue;
        };
        // In the model the wheel faces along +Z and its bottom moves towards +X. In the editor,
        // an angle of 0 points along Bevy's -Z.
        let facing = Quat::from_rotation_y(FRAC_PI_2);
        let spin = at.rotation() * facing * Vec3::Z * START_SPIN;
        let mut rotor = commands.spawn((
            Name::new("Wheel"),
            Rotor,
            RigidBody::Dynamic,
            shape,
            ColliderDensity(DENSITY),
            Friction::new(0.3),
            AngularDamping(0.1),
            AngularVelocity(spin),
            Paddles {
                count: 6,
                reach: &[0.8, 1.0, 1.2, 1.4, 1.6],
            },
            Transform::from_rotation(facing),
            Visibility::default(),
            TransformInterpolation,
            ChildOf(axle),
        ));
        if let Some(look) = &model.default_scene {
            rotor.with_child(WorldAssetRoot(look.clone()));
        }
        let rotor = rotor.id();
        commands.entity(axle).insert(RigidBody::Static);
        commands.spawn((
            RevoluteJoint::new(axle, rotor)
                .with_local_basis1(facing)
                .with_hinge_axis(Vec3::Z),
            ChildOf(axle),
        ));
    }
}

/// The model's `col_*` objects are physics shapes, not something to see.
fn drop_collision_shapes(
    ready: On<WorldInstanceReady>,
    children: Query<&Children>,
    names: Query<&Name>,
    mut commands: Commands,
) {
    for part in children.iter_descendants(ready.entity) {
        if names
            .get(part)
            .is_ok_and(|name| name.starts_with(COLLISION_PREFIX))
        {
            // (`try_`: a shape's own mesh child may already have gone with it.)
            commands.entity(part).try_despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        level::{LevelRoot, River},
        machines::tests::{machine_app, update_until},
    };

    /// A wheel at `angle` (degrees) in a level, over a river flowing the same way.
    fn app(angle: f32) -> (App, Entity, Entity) {
        let mut app = machine_app();
        let turn = Quat::from_rotation_y(angle.to_radians());
        let level = app
            .world_mut()
            .spawn((LevelRoot, Transform::default(), Visibility::default()))
            .id();
        app.world_mut().spawn((
            WaterWheel,
            Transform::from_xyz(3.0, 1.05, -2.0).with_rotation(turn),
            ChildOf(level),
        ));
        app.world_mut().spawn((
            River { angle, speed: 1.6 },
            Sensor,
            RigidBody::Static,
            Collider::cuboid(20.0, 0.7, 20.0),
            Transform::from_xyz(3.0, -0.35, -2.0),
            ChildOf(level),
        ));
        for _ in 0..3 {
            app.update();
        }
        let rotor = rotors(&mut app);
        assert_eq!(rotor.len(), 1, "one turning wheel");
        (app, level, rotor[0])
    }

    fn rotors(app: &mut App) -> Vec<Entity> {
        let mut rotors = app.world_mut().query_filtered::<Entity, With<Rotor>>();
        rotors.iter(app.world()).collect()
    }

    #[test]
    fn a_wheel_only_turns_about_its_axle() {
        for angle in [0.0, 90.0] {
            let (mut app, _, rotor) = app(angle);
            for _ in 0..20 * 60 {
                app.update();
            }
            let world = app.world();
            let at = world.get::<GlobalTransform>(rotor).unwrap();
            assert!(at.translation().distance(Vec3::new(3.0, 1.05, -2.0)) < 0.01);
            // Across the flow, and level.
            let flow = River { angle, speed: 1.0 }.flow();
            let axle = flow.cross(Vec3::Y);
            let tilt = (at.rotation() * Vec3::Z).angle_between(axle);
            assert!(tilt < 1f32.to_radians(), "{tilt}");
            let spin = world.get::<AngularVelocity>(rotor).unwrap().0;
            let bottom = spin.cross(Vec3::NEG_Y * 1.6);
            assert!(bottom.dot(flow) > 0.3, "{bottom} with a flow of {flow}");
        }
    }

    #[test]
    fn a_wheel_goes_away_with_its_level() {
        let (mut app, level, _) = app(0.0);
        app.world_mut().entity_mut(level).despawn();
        for _ in 0..10 {
            app.update();
        }
        assert!(rotors(&mut app).is_empty());
        let mut left = app
            .world_mut()
            .query_filtered::<Entity, Or<(With<RevoluteJoint>, With<WaterWheel>)>>();
        assert_eq!(left.iter(app.world()).count(), 0);
    }

    #[test]
    fn collision_shapes_are_not_drawn() {
        let (mut app, _, rotor) = app(0.0);
        let mut looks = app
            .world_mut()
            .query_filtered::<&ChildOf, With<WorldAssetRoot>>();
        assert!(looks.iter(app.world()).any(|parent| parent.0 == rotor));
        // The scene spawns over the next few updates.
        let names = |app: &App| -> Vec<String> {
            let world = app.world();
            let mut found = Vec::new();
            let mut todo = vec![rotor];
            while let Some(entity) = todo.pop() {
                found.extend(world.get::<Name>(entity).map(|name| name.to_string()));
                todo.extend(world.get::<Children>(entity).into_iter().flatten());
            }
            found
        };
        update_until(&mut app, |app| {
            names(app).iter().any(|name| name.starts_with("Spoke"))
        });
        app.update();
        let shapes: Vec<String> = names(&app)
            .into_iter()
            .filter(|name| name.starts_with("col_"))
            .collect();
        assert!(shapes.is_empty(), "{shapes:?}");
    }
}
