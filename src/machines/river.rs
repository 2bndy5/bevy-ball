//! Water: it floats balls, carries them along, and pushes paddles.
use std::f32::consts::TAU;

use avian3d::prelude::*;
use bevy::prelude::*;

use crate::{
    ball::{BALL_RADIUS, Ball},
    level::River,
};

/// A ball's density as a fraction of water's: 0.5 floats half under.
const BALL_FLOATS: f32 = 0.5;
/// How hard water drags a ball along (per second, when fully under).
const BALL_DRAG: f32 = 3.0;
/// How hard water pushes on each point of a paddle.
const PADDLE_DRAG: f32 = 0.35;
const GRAVITY: f32 = 9.81;
/// How see-through the water is: 0 is invisible, 1 is solid.
const WATER_ALPHA: f32 = 0.55;

/// A turning body's paddles, for a river to push on: `count` flat plates standing out from its
/// local Z axis, evenly spread, the first along local X.
#[derive(Component, Debug, Clone, Copy)]
pub struct Paddles {
    pub count: usize,
    /// How far from the axis the water pushes, in metres: a few points along each paddle.
    pub reach: &'static [f32],
}

/// A river's own copy of the water material, whose texture drifts along with the flow.
#[derive(Component)]
struct Water(Handle<StandardMaterial>);

pub fn build(app: &mut App) {
    app.add_systems(FixedUpdate, (carry_balls, push_paddles))
        .add_systems(Update, (dress_rivers, drift));
}

/// Where a river is, for asking whether something is in it.
pub type Rivers<'w, 's> =
    Query<'w, 's, (&'static River, &'static Collider, &'static GlobalTransform)>;

/// The flow and the height of the surface of the river at `at`, which may be up to `above`
/// metres above the water.
pub fn water_at(rivers: &Rivers, at: Vec3, above: f32) -> Option<(Vec3, f32)> {
    rivers.iter().find_map(|(river, shape, transform)| {
        let (_, rotation, translation) = transform.to_scale_rotation_translation();
        let top = shape.aabb(translation, rotation, 0.0).max.y;
        if at.y > top + above {
            return None;
        }
        // Just under the surface, for something that sticks out of it.
        let point = at.with_y(at.y.min(top - 0.01));
        shape
            .contains_point(translation, rotation, point)
            .then(|| (river.flow(), top))
    })
}

/// Floats balls and drags them along.
///
/// [`Forces`] is Avian's way to push a body from a system: the forces are added up and used in
/// the next physics step, which is why this runs in `FixedUpdate`, once per step.
fn carry_balls(mut balls: Query<Forces, (With<Ball>, Without<Paddles>)>, rivers: Rivers) {
    for mut ball in &mut balls {
        let at = ball.position();
        let Some((flow, top)) = water_at(&rivers, at, BALL_RADIUS) else {
            continue;
        };
        let under = submerged(at.y, top);
        let float = Vec3::Y * GRAVITY * under / BALL_FLOATS;
        let drag = (flow - ball.linear_velocity()) * BALL_DRAG * under;
        ball.apply_linear_acceleration(float + drag);
    }
}

/// Pushes on every part of a paddle that's under water.
fn push_paddles(mut wheels: Query<(Forces, &Paddles)>, rivers: Rivers) {
    for (mut wheel, paddles) in &mut wheels {
        let (centre, turn) = (wheel.position(), wheel.rotation());
        for i in 0..paddles.count {
            let face = turn * Quat::from_rotation_z(i as f32 * TAU / paddles.count as f32);
            // A flat plate only feels the water moving through it face-on.
            let normal = face * Vec3::Y;
            for &reach in paddles.reach {
                let point = centre + face * Vec3::X * reach;
                let Some((flow, _)) = water_at(&rivers, point, 0.0) else {
                    continue;
                };
                let through = (flow - wheel.velocity_at_point(point)).dot(normal);
                wheel.apply_force_at_point(normal * through * PADDLE_DRAG, point);
            }
        }
    }
}

/// Makes each river's surface see-through, on a copy of the map's material: other brushes may
/// share the original. (See `dress_goals` for how blending works.)
fn dress_rivers(
    mut commands: Commands,
    rivers: Query<&Children, With<River>>,
    meshes: Query<&MeshMaterial3d<StandardMaterial>, Without<Water>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let Some(mut materials) = materials else {
        return;
    };
    for child in rivers.iter().flatten() {
        let Ok(original) = meshes.get(*child) else {
            continue;
        };
        let Some(mut water) = materials.get(&original.0).cloned() else {
            continue;
        };
        water.alpha_mode = AlphaMode::Blend;
        water.base_color.set_alpha(WATER_ALPHA);
        water.perceptual_roughness = 0.2;
        let water = materials.add(water);
        commands
            .entity(*child)
            .insert((MeshMaterial3d(water.clone()), Water(water)));
    }
}

/// Moves the water's texture along with the flow, so you can see which way it runs.
fn drift(
    time: Res<Time>,
    rivers: Query<(&River, &Children)>,
    waters: Query<&Water>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let Some(mut materials) = materials else {
        return;
    };
    for (river, children) in &rivers {
        // On the surface, the texture's axes are the editor's +X and -Y: Bevy's -Z and +X. One
        // tile is a metre, so whole metres look the same and can be dropped.
        let flow = river.flow();
        let moved = (Vec2::new(-flow.z, flow.x) * time.elapsed_secs()).fract();
        for Water(water) in waters.iter_many(children).flatten() {
            if let Some(mut water) = materials.get_mut(water) {
                // Moving where the texture is read from one way moves the picture the other.
                water.uv_transform.translation = -moved;
            }
        }
    }
}

/// How much of a ball is under water, from 0 to 1, with its centre at `ball_y`.
pub fn submerged(ball_y: f32, water_top: f32) -> f32 {
    // The share of a sphere below a flat surface, `h` of the way up it.
    let h = ((water_top - (ball_y - BALL_RADIUS)) / (2.0 * BALL_RADIUS)).clamp(0.0, 1.0);
    h * h * (3.0 - 2.0 * h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ball::{ball_bundle, tests::physics_app},
        minigames::putt::physics::surface,
    };

    /// A river along -Z, 40 m long and 4 m wide, from y = -2 up to y = 0.
    fn app(speed: f32) -> App {
        let mut app = physics_app();
        build(&mut app);
        app.world_mut().spawn((
            River { angle: 0.0, speed },
            Sensor,
            RigidBody::Static,
            Collider::cuboid(4.0, 2.0, 40.0),
            Transform::from_xyz(0.0, -1.0, 0.0),
        ));
        app
    }

    fn drop_ball(app: &mut App, at: Vec3) -> Entity {
        let player = app.world_mut().spawn_empty().id();
        app.world_mut()
            .spawn((
                Ball { player },
                ball_bundle(BALL_RADIUS),
                Transform::from_translation(at),
            ))
            .insert(surface())
            .id()
    }

    fn run(app: &mut App, seconds: f32) {
        for _ in 0..(seconds * 60.0) as usize {
            app.update();
        }
    }

    fn position(app: &App, entity: Entity) -> Vec3 {
        app.world().get::<Transform>(entity).unwrap().translation
    }

    #[test]
    fn half_a_ball_under_water_is_half() {
        assert_eq!(submerged(BALL_RADIUS, 0.0), 0.0);
        assert_eq!(submerged(3.0, 0.0), 0.0);
        assert_eq!(submerged(0.0, 0.0), 0.5);
        assert_eq!(submerged(-BALL_RADIUS, 0.0), 1.0);
        assert_eq!(submerged(-3.0, 0.0), 1.0);
    }

    #[test]
    fn angles_match_the_editor() {
        let flow = |angle| River { angle, speed: 2.0 }.flow();
        assert!(flow(0.0).distance(Vec3::NEG_Z * 2.0) < 1e-5);
        // Counterclockwise seen from above, like a `ball_start`.
        assert!(flow(90.0).distance(Vec3::NEG_X * 2.0) < 1e-5);
    }

    #[test]
    fn a_ball_floats() {
        let mut app = app(0.0);
        let ball = drop_ball(&mut app, Vec3::Y);
        run(&mut app, 5.0);
        let at = position(&app, ball);
        assert!(at.y.abs() < 0.1, "{at}");
    }

    #[test]
    fn the_river_carries_a_ball() {
        let mut app = app(1.6);
        let ball = drop_ball(&mut app, Vec3::new(0.0, 0.0, 15.0));
        run(&mut app, 5.0);
        let velocity = app.world().get::<LinearVelocity>(ball).unwrap().0;
        assert!((1.0..1.6).contains(&-velocity.z), "{velocity}");
        assert!(velocity.x.abs() < 0.01, "{velocity}");
    }

    #[test]
    fn dry_balls_are_left_alone() {
        let mut app = app(1.6);
        // One beside the river, one well above it, both falling freely.
        for at in [Vec3::new(4.0, 0.0, 0.0), Vec3::new(0.0, 9.0, 0.0)] {
            let ball = drop_ball(&mut app, at);
            run(&mut app, 0.5);
            let velocity = app.world().get::<LinearVelocity>(ball).unwrap().0;
            assert!(velocity.xz().length() < 1e-4, "{velocity}");
            assert!(velocity.y < 0.1, "{velocity}");
        }
    }

    #[test]
    fn the_river_turns_paddles() {
        let mut app = app(1.6);
        // An axle across the river (local Z is world X), 1 m above the water.
        let turn = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let at = Transform::from_xyz(0.0, 1.0, 0.0).with_rotation(turn);
        let axle = app.world_mut().spawn((RigidBody::Static, at)).id();
        let wheel = app
            .world_mut()
            .spawn((
                RigidBody::Dynamic,
                Collider::cylinder(0.6, 0.9),
                ColliderDensity(0.35),
                Paddles {
                    count: 6,
                    reach: &[0.8, 1.2, 1.6],
                },
                at,
            ))
            .id();
        app.world_mut()
            .spawn(RevoluteJoint::new(axle, wheel).with_hinge_axis(Vec3::Z));
        run(&mut app, 10.0);
        let spin = app.world().get::<AngularVelocity>(wheel).unwrap().0;
        // The bottom moves with the water, towards -Z.
        assert!(spin.x > 0.3, "{spin}");
    }
}
