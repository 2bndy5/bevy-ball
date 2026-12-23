//! The math of a putt: from how far a player pulls back to how fast the ball leaves. Plain
//! functions, no ECS.
use bevy::prelude::*;

/// How fast the gentlest and the hardest putts leave, in m/s.
pub const MIN_SPEED: f32 = 0.5;
pub const MAX_SPEED: f32 = 7.0;
/// Pulling back less than this (of a full pull) means "never mind".
pub const CANCEL_POWER: f32 = 0.06;

/// A putt being aimed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shot {
    /// Which way it goes, in radians about +Y (0 = along -Z), like a camera's yaw.
    pub yaw: f32,
    /// From 0 (gentlest) to 1 (hardest).
    pub power: f32,
}

/// The shot for pulling back like a slingshot: the ball goes the opposite way.
///
/// `back` is the pull, 1 long for full power: `x` to the player's right, `y` towards the
/// player. `None` if it's too short to mean anything.
pub fn pulled(back: Vec2, camera_yaw: f32) -> Option<Shot> {
    let power = back.length().min(1.0);
    (power >= CANCEL_POWER).then(|| Shot {
        // Straight back is straight ahead; pulling to the right turns the shot left.
        yaw: camera_yaw + back.x.atan2(back.y),
        power,
    })
}

/// How fast, and which way, the ball leaves.
pub fn velocity(shot: Shot) -> Vec3 {
    let speed = MIN_SPEED.lerp(MAX_SPEED, shot.power.clamp(0.0, 1.0));
    Quat::from_rotation_y(shot.yaw) * Vec3::NEG_Z * speed
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use super::*;

    fn direction(back: Vec2, yaw: f32) -> Vec3 {
        velocity(pulled(back, yaw).unwrap()).normalize()
    }

    #[test]
    fn the_ball_goes_opposite_the_pull() {
        let near = |a: Vec3, b: Vec3| assert!(a.distance(b) < 1e-5, "{a} {b}");
        near(direction(Vec2::Y, 0.0), Vec3::NEG_Z);
        near(direction(Vec2::Y, FRAC_PI_2), Vec3::NEG_X);
        near(direction(Vec2::X, 0.0), Vec3::NEG_X);
        near(direction(Vec2::NEG_Y, 0.0), Vec3::Z);
    }

    #[test]
    fn power_follows_the_pull() {
        assert_eq!(pulled(Vec2::Y * 3.0, 0.0).unwrap().power, 1.0);
        assert_eq!(pulled(Vec2::Y * 0.05, 0.0), None);
        let speed = |power| velocity(Shot { yaw: 1.0, power }).length();
        assert!((speed(0.0) - MIN_SPEED).abs() < 1e-5);
        assert!((speed(1.0) - MAX_SPEED).abs() < 1e-5);
    }
}
