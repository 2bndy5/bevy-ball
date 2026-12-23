//! Makes a machine see-through while it's between the camera and the ball.
//!
//! A ball behind the windmill, or in one of the water wheel's buckets, would be hidden just when
//! it's most fun to watch.
use std::collections::HashMap;

use avian3d::prelude::{SpatialQuery, SpatialQueryFilter};
use bevy::prelude::*;

use super::see_through;
use crate::{ball::BALL_RADIUS, camera::PlayerCamera, level::Cover};

/// How much of a machine still shows when it's in the way: 0 is nothing, 1 is all of it.
const FADED_ALPHA: f32 = 0.1;
/// How long fading out or back in takes, in seconds.
const FADE_SECS: f32 = 0.3;
const MAX_HITS: u32 = 16;
/// How far above a ball to look for a cover, in metres.
const COVER_REACH: f32 = 1.5;

/// A machine that fades when it hides the ball. Everything under it in the hierarchy fades, and
/// any collider under it counts as being in the way.
#[derive(Component, Debug, Default)]
pub struct Fades {
    /// From 0, solid, to 1, faded.
    faded: f32,
    /// What it looks like while it isn't solid. Empty otherwise.
    parts: Vec<Part>,
}

/// One mesh of a faded machine, with the material to give back.
#[derive(Debug)]
struct Part {
    mesh: Entity,
    solid: Handle<StandardMaterial>,
    faded: Handle<StandardMaterial>,
}

pub fn build(app: &mut App) {
    app.add_systems(Update, (dress_covers, fade).chain());
}

fn dress_covers(mut commands: Commands, covers: Query<Entity, (With<Cover>, Without<Fades>)>) {
    for cover in &covers {
        commands.entity(cover).insert(Fades::default());
    }
}

/// Finds what's in the way with a *ray cast*: Avian lists the colliders along the line from the
/// camera to the ball.
///
/// Models share their materials, so changing one would fade every windmill. A machine gets its
/// own copies while it fades, and the shared ones back afterwards: solid things that share a
/// material are the quickest to draw.
#[allow(clippy::too_many_arguments)]
fn fade(
    time: Res<Time>,
    space: SpatialQuery,
    cameras: Query<(&PlayerCamera, &Transform)>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    covers: Query<(), With<Cover>>,
    mut machines: Query<(Entity, &mut Fades)>,
    mut meshes: Query<&mut MeshMaterial3d<StandardMaterial>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let Some(mut materials) = materials else {
        return;
    };
    let mut in_the_way = Vec::new();
    for (camera, eye) in &cameras {
        let line = camera.focus - eye.translation;
        let Ok(direction) = Dir3::new(line) else {
            continue;
        };
        let reach = (line.length() - BALL_RADIUS).max(0.0);
        let anything = SpatialQueryFilter::default();
        // A ball inside a tunnel is meant to be hidden: its cover stays solid.
        let above: Vec<Entity> = space
            .ray_hits(
                camera.focus,
                Dir3::Y,
                COVER_REACH,
                MAX_HITS,
                true,
                &anything,
            )
            .iter()
            .flat_map(|hit| std::iter::once(hit.entity).chain(parents.iter_ancestors(hit.entity)))
            .filter(|entity| covers.contains(*entity))
            .collect();
        for hit in space.ray_hits(eye.translation, direction, reach, MAX_HITS, true, &anything) {
            let hit = std::iter::once(hit.entity).chain(parents.iter_ancestors(hit.entity));
            in_the_way.extend(hit.filter(|entity| !above.contains(entity)));
        }
    }
    let step = time.delta_secs() / FADE_SECS;
    for (entity, mut fades) in &mut machines {
        let change = if in_the_way.contains(&entity) {
            step
        } else {
            -step
        };
        let faded = (fades.faded + change).clamp(0.0, 1.0);
        if faded == fades.faded {
            continue;
        }
        fades.faded = faded;
        if faded == 0.0 {
            for part in fades.parts.drain(..) {
                if let Ok(mut material) = meshes.get_mut(part.mesh) {
                    material.0 = part.solid;
                }
            }
            continue;
        }
        if fades.parts.is_empty() {
            // One copy of each material, however many meshes use it.
            let mut copies = HashMap::new();
            for mesh in children.iter_descendants(entity) {
                let Ok(mut material) = meshes.get_mut(mesh) else {
                    continue;
                };
                let solid = material.0.clone();
                let Some(original) = materials.get(&solid) else {
                    continue;
                };
                let copy = see_through(original, 1.0);
                let faded = copies
                    .entry(solid.id())
                    .or_insert_with(|| materials.add(copy))
                    .clone();
                material.0 = faded.clone();
                fades.parts.push(Part { mesh, solid, faded });
            }
        }
        let alpha = 1.0 + (FADED_ALPHA - 1.0) * faded;
        for part in &fades.parts {
            if let Some(mut material) = materials.get_mut(&part.faded) {
                material.base_color.set_alpha(alpha);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use avian3d::prelude::{Collider, RigidBody};

    use crate::ball::tests::physics_app_with;

    /// Two machines 10 m apart that share a material, a wall further along, and a camera.
    /// Returns the machines. (The real models have no materials without a renderer.)
    fn app() -> (App, [Entity; 2]) {
        let mut app = physics_app_with(|app| {
            app.init_asset::<StandardMaterial>();
            build(app);
        });
        let shared = app
            .world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial::default());
        let part = || MeshMaterial3d(shared.clone());
        let mills = [0.0, 10.0].map(|x| {
            app.world_mut()
                .spawn((
                    Fades::default(),
                    Transform::from_xyz(x, 1.0, 0.0),
                    children![
                        part(),
                        // The collider is a child, like a windmill's sails.
                        (
                            RigidBody::Static,
                            Collider::cuboid(3.0, 4.0, 1.0),
                            Transform::default(),
                            children![part()],
                        ),
                    ],
                ))
                .id()
        });
        app.world_mut().spawn((
            RigidBody::Static,
            Collider::cuboid(3.0, 3.0, 1.0),
            Transform::from_xyz(20.0, 1.5, 0.0),
        ));
        let player = app.world_mut().spawn_empty().id();
        app.world_mut().spawn((
            PlayerCamera {
                player,
                yaw: 0.0,
                distance: 5.0,
                height: 3.0,
                focus: Vec3::ZERO,
                shown_tilt: Vec2::ZERO,
            },
            Transform::default(),
        ));
        look(&mut app, -50.0);
        (app, mills)
    }

    /// The camera and the ball it watches move here, with whatever is at `x` between them.
    fn look(app: &mut App, x: f32) {
        let mut cameras = app
            .world_mut()
            .query::<(&mut PlayerCamera, &mut Transform)>();
        let (mut camera, mut eye) = cameras.single_mut(app.world_mut()).unwrap();
        camera.focus = Vec3::new(x, 0.25, -4.0);
        eye.translation = Vec3::new(x, 3.2, 3.0);
        for _ in 0..30 {
            app.update();
        }
    }

    /// The least and the most solid of a machine's materials, and whether all are opaque.
    fn shown(app: &mut App, machine: Entity) -> (f32, f32, bool) {
        let mut children = app.world_mut().query::<&Children>();
        let children = children.query(app.world());
        let materials = app.world().resource::<Assets<StandardMaterial>>();
        let looks: Vec<_> = children
            .iter_descendants(machine)
            .filter_map(|mesh| app.world().get::<MeshMaterial3d<StandardMaterial>>(mesh))
            .map(|material| materials.get(&material.0).unwrap())
            .collect();
        assert_eq!(looks.len(), 2);
        let alpha = looks.iter().map(|look| look.base_color.alpha());
        (
            alpha.clone().fold(f32::MAX, f32::min),
            alpha.fold(0.0, f32::max),
            looks
                .iter()
                .all(|look| look.alpha_mode == AlphaMode::Opaque),
        )
    }

    #[test]
    fn the_tower_fades_in_front_of_the_ball() {
        let (mut app, [mill, _]) = app();
        assert_eq!(shown(&mut app, mill), (1.0, 1.0, true));
        let count = app.world().resource::<Assets<StandardMaterial>>().len();
        look(&mut app, 0.0);
        let (least, most, opaque) = shown(&mut app, mill);
        assert!((least - FADED_ALPHA).abs() < 1e-3 && (most - FADED_ALPHA).abs() < 1e-3);
        assert!(!opaque);
        look(&mut app, 5.0);
        assert_eq!(shown(&mut app, mill), (1.0, 1.0, true));
        for _ in 0..3 {
            app.update();
        }
        let after = app.world().resource::<Assets<StandardMaterial>>().len();
        assert_eq!(after, count, "the copies are gone");
    }

    #[test]
    fn only_the_one_in_the_way_fades() {
        let (mut app, [mill, other]) = app();
        look(&mut app, 0.0);
        assert!(!shown(&mut app, mill).2);
        assert_eq!(shown(&mut app, other), (1.0, 1.0, true));
    }

    #[test]
    fn a_cover_fades_unless_the_ball_is_under_it() {
        let (mut app, _) = app();
        let shared = app
            .world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial::default());
        // Both lids are in the way of the ball at z -4, but only the longer one is above it.
        let [long, short] = [(30.0, 6.0), (40.0, 3.0)].map(|(x, length)| {
            app.world_mut()
                .spawn((
                    Cover,
                    RigidBody::Static,
                    Collider::cuboid(3.0, 0.2, length),
                    Transform::from_xyz(x, 1.0, -length / 2.0),
                    children![
                        MeshMaterial3d(shared.clone()),
                        MeshMaterial3d(shared.clone())
                    ],
                ))
                .id()
        });
        look(&mut app, 40.0);
        assert!(!shown(&mut app, short).2, "it hides a ball in the open");
        look(&mut app, 30.0);
        assert_eq!(shown(&mut app, long), (1.0, 1.0, true));
        assert_eq!(shown(&mut app, short), (1.0, 1.0, true));
    }

    #[test]
    fn walls_do_not_fade() {
        let (mut app, mills) = app();
        look(&mut app, 20.0);
        for mill in mills {
            assert_eq!(shown(&mut app, mill), (1.0, 1.0, true));
        }
    }
}
