//! Boosting: a strong push for a moment.
use avian3d::prelude::*;
use bevy::prelude::*;

use super::paused;
use crate::{ball::Ball, camera::PlayerCamera, input::TiltInput};

/// How long a boost lasts, in seconds.
pub const BOOST_SECS: f32 = 1.0;
/// How hard it pushes, in m/s². Of a push on a ball that rolls, 5/7 makes it faster and the rest
/// goes into its spin, so on the ground a boost is worth about 5 m/s.
pub const BOOST_ACCEL: f32 = 7.0;
/// A ball slower than this (m/s) isn't going anywhere in particular.
const MIN_SPEED: f32 = 0.5;

/// This ball is being pushed along.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Boost {
    /// Seconds.
    pub left: f32,
}

pub(super) fn build(app: &mut App) {
    app.add_systems(FixedUpdate, push.run_if(not(paused)));
}

/// Which way to push: where the player tilts, else where the ball is going, else where the camera
/// looks. Always level: a boost doesn't lift.
pub fn boost_way(tilt: Vec2, yaw: f32, velocity: Vec3) -> Vec3 {
    let facing = Quat::from_rotation_y(yaw);
    let tilted = facing * Vec3::new(tilt.x, 0.0, -tilt.y);
    let rolling = velocity.with_y(0.0);
    if let Some(way) = tilted.try_normalize() {
        way
    } else if rolling.length() > MIN_SPEED {
        rolling.normalize()
    } else {
        facing * Vec3::NEG_Z
    }
}

/// Pushes boosted balls. The way is worked out afresh every step, so the player can steer.
fn push(
    mut balls: Query<(Forces, &Ball), With<Boost>>,
    players: Query<&TiltInput>,
    cameras: Query<&PlayerCamera>,
) {
    for (mut forces, ball) in &mut balls {
        let tilt = players
            .get(ball.player)
            .map_or(Vec2::ZERO, |input| input.tilt);
        let yaw = cameras
            .iter()
            .find(|camera| camera.player == ball.player)
            .map_or(0.0, |camera| camera.yaw);
        let way = boost_way(tilt, yaw, forces.linear_velocity());
        forces.apply_linear_acceleration(way * BOOST_ACCEL);
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use super::*;
    use crate::ball::{BALL_RADIUS, ball_bundle, tests::physics_app};

    fn close(a: Vec3, b: Vec3) -> bool {
        a.distance(b) < 1e-4
    }

    #[test]
    fn boosts_towards_the_tilt() {
        let way = boost_way(Vec2::X * 0.3, 0.0, Vec3::NEG_Z * 4.0);
        assert!(close(way, Vec3::X), "{way}");
        // Away from the camera, wherever that is.
        let way = boost_way(Vec2::Y, FRAC_PI_2, Vec3::ZERO);
        assert!(close(way, Vec3::NEG_X), "{way}");
    }

    #[test]
    fn boosts_the_way_it_rolls() {
        let way = boost_way(Vec2::ZERO, 1.0, Vec3::new(0.0, -3.0, -2.0));
        assert!(close(way, Vec3::NEG_Z), "{way}");
    }

    #[test]
    fn boosts_the_way_the_camera_faces() {
        let way = boost_way(Vec2::ZERO, FRAC_PI_2, Vec3::new(0.0, -5.0, 0.1));
        assert!(close(way, Vec3::NEG_X), "{way}");
    }

    /// A ball boosted from rest at `at`, over a floor whose top is at y = 0, after 1.2 s.
    fn boosted(at: Vec3) -> Vec3 {
        let mut app = physics_app();
        app.world_mut().spawn((
            RigidBody::Static,
            Collider::cuboid(60.0, 0.5, 60.0),
            Transform::from_xyz(0.0, -0.25, 0.0),
        ));
        let player = app.world_mut().spawn_empty().id();
        let ball = app
            .world_mut()
            .spawn((
                Ball { player },
                ball_bundle(BALL_RADIUS),
                Transform::from_translation(at),
                Boost { left: BOOST_SECS },
            ))
            .id();
        for _ in 0..72 {
            app.update();
        }
        assert!(app.world().get::<Boost>(ball).is_none(), "worn off");
        app.world().get::<LinearVelocity>(ball).unwrap().0
    }

    #[test]
    fn a_boost_adds_about_five() {
        let velocity = boosted(Vec3::Y * BALL_RADIUS);
        assert!((4.0..6.0).contains(&-velocity.z), "{velocity}");
        assert!(
            velocity.x.abs() < 0.1 && velocity.y.abs() < 0.2,
            "{velocity}"
        );
    }

    #[test]
    fn it_works_in_the_air() {
        let velocity = boosted(Vec3::Y * 40.0);
        assert!(-velocity.z > 4.0, "{velocity}");
        // Falling as freely as ever.
        assert!((velocity.y + 9.81 * 1.2).abs() < 0.5, "{velocity}");
    }
}
