//! The glowing ribbon behind a boosted ball.
//!
//! It's one mesh, made anew every frame from where the ball has just been: two points for each
//! place, one either side of the path, with triangles filling in between. Colours are stored per
//! point and the graphics card blends them along the way.
use std::collections::VecDeque;

use bevy::{
    asset::RenderAssetUsages, camera::visibility::NoFrustumCulling, light::NotShadowCaster,
    mesh::PrimitiveTopology, prelude::*,
};

use super::boost::Boost;
use crate::camera::{self, PlayerCamera};

/// How long the ribbon takes to fade, in seconds.
pub const RIBBON_SECS: f32 = 0.4;
/// How wide it is at the ball, in metres.
const WIDTH: f32 = 0.4;

/// The trail of one boost. An entity of its own rather than a part of the ball, so it can fade
/// out after the boost, or the ball, is gone.
#[derive(Component, Debug)]
pub struct Ribbon {
    pub ball: Entity,
    /// Where the ball was and how long ago (seconds), newest first.
    pub trail: VecDeque<(Vec3, f32)>,
}

pub(super) fn build(app: &mut App) {
    app.add_observer(start).add_systems(
        Update,
        // After the camera has moved: the ribbon turns to face it.
        (follow, draw).chain().after(camera::chase),
    );
}

fn start(
    add: On<Add<Boost>>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
    mut commands: Commands,
) {
    let mut ribbon = commands.spawn((
        Name::new("Ribbon"),
        Ribbon {
            ball: add.entity,
            trail: VecDeque::new(),
        },
        Transform::default(),
        Visibility::Hidden,
    ));
    // Headless tests have nothing to draw with.
    let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else {
        return;
    };
    ribbon.insert((
        // `RenderAssetUsages::default()` keeps a copy we can change, besides the graphics card's.
        Mesh3d(meshes.add(Mesh::new(
            PrimitiveTopology::TriangleStrip,
            RenderAssetUsages::default(),
        ))),
        MeshMaterial3d(materials.add(StandardMaterial {
            // Unlit: it glows, whatever the light. Its colour comes from the mesh.
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            // Seen from both sides.
            cull_mode: None,
            ..default()
        })),
        NotShadowCaster,
        // Bevy skips meshes outside the view, going by bounds it works out once. These change
        // every frame.
        NoFrustumCulling,
    ));
}

/// Notes where boosted balls are, and forgets where they were too long ago.
fn follow(
    time: Res<Time>,
    mut ribbons: Query<(Entity, &mut Ribbon)>,
    balls: Query<&Transform, With<Boost>>,
    mut commands: Commands,
) {
    for (entity, mut ribbon) in &mut ribbons {
        for (_, age) in &mut ribbon.trail {
            *age += time.delta_secs();
        }
        ribbon.trail.retain(|(_, age)| *age < RIBBON_SECS);
        if let Ok(ball) = balls.get(ribbon.ball) {
            ribbon.trail.push_front((ball.translation, 0.0));
        } else if ribbon.trail.is_empty() {
            commands.entity(entity).despawn();
        }
    }
}

fn draw(
    mut ribbons: Query<(&mut Ribbon, &Mesh3d, &mut Visibility)>,
    cameras: Query<&Transform, With<PlayerCamera>>,
    meshes: Option<ResMut<Assets<Mesh>>>,
) {
    let (Some(mut meshes), Some(eye)) = (meshes, cameras.iter().next()) else {
        return;
    };
    for (mut ribbon, mesh, mut visibility) in &mut ribbons {
        // One place has no length: nothing to draw yet.
        let long_enough = ribbon.trail.len() >= 2;
        visibility.set_if_neq(if long_enough {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
        if !long_enough {
            continue;
        }
        let (positions, colours) = strip(ribbon.trail.make_contiguous(), eye.translation);
        if let Some(mut mesh) = meshes.get_mut(&mesh.0) {
            mesh.insert_attribute(
                Mesh::ATTRIBUTE_NORMAL,
                vec![[0.0, 1.0, 0.0]; positions.len()],
            );
            mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
            mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colours);
        }
    }
}

/// The ribbon's points and their colours, for a viewer at `eye`. Each place of `trail` (where, and
/// how long ago; newest first) gives two points, either side of the path.
pub fn strip(trail: &[(Vec3, f32)], eye: Vec3) -> (Vec<[f32; 3]>, Vec<[f32; 4]>) {
    let hot = LinearRgba::new(1.0, 0.95, 0.7, 1.0);
    let cool = LinearRgba::new(1.0, 0.25, 0.02, 1.0);
    let (mut positions, mut colours) = (Vec::new(), Vec::new());
    let mut side = Vec3::X;
    for (i, &(at, age)) in trail.iter().enumerate() {
        let newer = trail[i.saturating_sub(1)].0;
        let older = trail[(i + 1).min(trail.len() - 1)].0;
        // Square to both the path and the view, so it's seen at its full width. A ball that
        // hasn't moved has no path there: keep the last side.
        side = (newer - older)
            .cross(eye - at)
            .try_normalize()
            .unwrap_or(side);
        let faded = (age / RIBBON_SECS).clamp(0.0, 1.0);
        let out = side * WIDTH / 2.0 * (1.0 - faded);
        let colour = hot
            .mix(&cool, (faded * 2.0).min(1.0))
            .with_alpha(1.0 - faded)
            .to_f32_array();
        positions.extend([(at + out).to_array(), (at - out).to_array()]);
        colours.extend([colour; 2]);
    }
    (positions, colours)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::time::TimeUpdateStrategy;

    use super::*;
    use crate::ball::Ball;

    const EYE: Vec3 = Vec3::new(1.0, 3.0, 5.0);

    fn trail() -> [(Vec3, f32); 3] {
        [
            (Vec3::new(0.0, 0.3, -2.0), 0.0),
            (Vec3::new(0.0, 0.5, -1.0), 0.2),
            (Vec3::new(0.5, 0.3, 0.0), 0.4),
        ]
    }

    #[test]
    fn a_strip_narrows_and_fades() {
        let (positions, colours) = strip(&trail(), EYE);
        assert_eq!((positions.len(), colours.len()), (6, 6));
        for (i, (width, alpha)) in [(0.4, 1.0), (0.2, 0.5), (0.0, 0.0)].into_iter().enumerate() {
            let [a, b] = [2 * i, 2 * i + 1].map(|i| Vec3::from(positions[i]));
            assert!((a.distance(b) - width).abs() < 1e-4, "{i}: {a} {b}");
            assert!((colours[2 * i][3] - alpha).abs() < 1e-4);
        }
    }

    #[test]
    fn a_strip_faces_the_eye() {
        let trail = trail();
        let (positions, _) = strip(&trail, EYE);
        for (i, path) in [(0, trail[0].0 - trail[1].0), (1, trail[0].0 - trail[2].0)] {
            let across = Vec3::from(positions[2 * i]) - Vec3::from(positions[2 * i + 1]);
            assert!(across.dot(path).abs() < 1e-4);
            assert!(across.dot(EYE - trail[i].0).abs() < 1e-4);
        }
    }

    #[test]
    fn a_still_ball_has_no_nans() {
        let (positions, _) = strip(&[(Vec3::ONE, 0.0), (Vec3::ONE, 0.1), (Vec3::ONE, 0.2)], EYE);
        assert!(positions.iter().flatten().all(|x| x.is_finite()));
    }

    /// A ball that has been boosting for 0.5 s; 0.1 s passes with every update.
    fn boosting() -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::abilities::AbilitiesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                100,
            )));
        app.update();
        let player = app.world_mut().spawn_empty().id();
        let ball = app
            .world_mut()
            .spawn((Ball { player }, Transform::default(), Boost { left: 9.0 }))
            .id();
        run(&mut app, 5);
        assert_eq!(ribbons(&mut app), 1);
        (app, ball)
    }

    fn run(app: &mut App, updates: usize) {
        for _ in 0..updates {
            app.update();
        }
    }

    fn ribbons(app: &mut App) -> usize {
        app.world_mut().query::<&Ribbon>().iter(app.world()).count()
    }

    #[test]
    fn it_outlives_the_boost_briefly() {
        let (mut app, ball) = boosting();
        app.world_mut().entity_mut(ball).remove::<Boost>();
        run(&mut app, 2);
        assert_eq!(ribbons(&mut app), 1);
        run(&mut app, 4);
        assert_eq!(ribbons(&mut app), 0);
    }

    #[test]
    fn it_outlives_its_ball() {
        let (mut app, ball) = boosting();
        app.world_mut().despawn(ball);
        run(&mut app, 2);
        assert_eq!(ribbons(&mut app), 1);
        run(&mut app, 4);
        assert_eq!(ribbons(&mut app), 0);
    }
}
