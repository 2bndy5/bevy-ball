//! Tilt math: turning a player's stick (or phone) tilt into the direction gravity pulls their
//! ball.
//!
//! # Why tilt gravity instead of the level?
//!
//! It *looks* like the whole level tilts, but in the physics world the level never moves. A big
//! static collider that is rotated every frame drags its contacts along with it, which makes a
//! physics ball clip, jitter or get flung. Rotating the gravity vector instead is physically the
//! same thing from the ball's point of view (only the *relative* angle between floor and gravity
//! matters), and the level colliders can stay static, which is what physics engines handle best.
//! The camera is tilted by the same rotation so the player sees a tilting world (see
//! `camera.rs`).
//!
//! Everything here is plain math with no ECS, so it is easy to unit test.
use bevy::prelude::*;

use crate::{ball::Ball, camera::PlayerCamera, input::TiltInput};
use avian3d::prelude::ConstantLinearAcceleration;

/// Applies each player's tilt to their ball's gravity.
pub struct TiltPlugin;

impl Plugin for TiltPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TiltConfig>()
            // Physics runs on a fixed clock (`FixedUpdate` and friends run a whole number of
            // fixed-size steps per frame, so the simulation doesn't depend on frame rate).
            // Forces belong on that same clock. Input is read once per frame in `PreUpdate` and
            // held in `TiltInput`, so every fixed step in a frame sees the latest input.
            .add_systems(FixedUpdate, apply_tilt_gravity);
    }
}

/// Sets each ball's gravity from its player's tilt and camera direction.
fn apply_tilt_gravity(
    config: Res<TiltConfig>,
    players: Query<&TiltInput>,
    cameras: Query<&PlayerCamera>,
    mut balls: Query<(&Ball, &mut ConstantLinearAcceleration)>,
) {
    for (ball, mut gravity) in &mut balls {
        let tilt = players.get(ball.player).map(|i| i.tilt).unwrap_or_default();
        // Tilt is relative to where the player's camera faces (no camera: face -Z).
        let yaw = cameras
            .iter()
            .find(|c| c.player == ball.player)
            .map_or(0.0, |c| c.yaw);
        gravity.0 = tilted_gravity(tilt, yaw, &config);
    }
}

/// Tunables for how tilting feels.
#[derive(Resource, Clone, Debug)]
pub struct TiltConfig {
    /// The steepest the board can tilt, in radians, at full stick deflection.
    pub max_tilt: f32,
    /// Strength of gravity, in m/s².
    pub gravity: f32,
    /// Stick deflection (0..1) below which input is ignored, so a resting stick that isn't
    /// perfectly centred doesn't make the ball creep.
    pub deadzone: f32,
    /// How far (radians) a phone must be tipped from its calibrated level for full tilt. See
    /// [`crate::motion::tilt_from_gravity`].
    pub sensor_full_tilt: f32,
}

impl Default for TiltConfig {
    fn default() -> Self {
        Self {
            max_tilt: 20f32.to_radians(),
            gravity: 9.81,
            deadzone: 0.1,
            sensor_full_tilt: 20f32.to_radians(),
        }
    }
}

/// Cleans up raw tilt input: clamps it to the unit circle and applies a deadzone.
///
/// The deadzone *rescales* what's left (`deadzone..1` becomes `0..1`) rather than just cutting
/// off small values, so tilt grows smoothly from zero instead of jumping as the stick leaves the
/// deadzone.
pub fn clamp_tilt(raw: Vec2, deadzone: f32) -> Vec2 {
    let length = raw.length();
    if length <= deadzone {
        return Vec2::ZERO;
    }
    let clamped = length.min(1.0);
    let scaled = (clamped - deadzone) / (1.0 - deadzone);
    raw / length * scaled
}

/// The rotation the board *would* have for this tilt, in world space.
///
/// `tilt.y` tips the far edge (away from the camera) down; `tilt.x` tips the right edge down.
/// `yaw` is the camera's rotation about +Y in radians; at yaw 0 the camera looks along -Z.
pub fn tilt_rotation(tilt: Vec2, yaw: f32, max_tilt: f32) -> Quat {
    let amount = tilt.length().min(1.0);
    if amount == 0.0 {
        return Quat::IDENTITY;
    }
    let facing = Quat::from_rotation_y(yaw);
    let forward = facing * Vec3::NEG_Z;
    let right = facing * Vec3::X;
    // The horizontal direction whose edge should go down.
    let downhill = (right * tilt.x + forward * tilt.y).normalize();
    // Rotating about `Y × downhill` moves `downhill` towards -Y, i.e. tips that edge down.
    let axis = Vec3::Y.cross(downhill).normalize();
    Quat::from_axis_angle(axis, amount * max_tilt)
}

/// The gravity acceleration (m/s²) a ball should feel for this tilt.
///
/// If the board were really rotated by [`tilt_rotation`], gravity measured *in the board's own
/// frame* would be the inverse rotation applied to plain downward gravity. Since our level
/// doesn't move, that is exactly the gravity we give the ball.
pub fn tilted_gravity(tilt: Vec2, yaw: f32, cfg: &TiltConfig) -> Vec3 {
    tilt_rotation(tilt, yaw, cfg.max_tilt).inverse() * (Vec3::NEG_Y * cfg.gravity)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phone_full_tilt_matches_the_board_by_default() {
        // Tilting the phone 20 degrees tilts the board its full 20 degrees.
        let config = TiltConfig::default();
        assert_eq!(config.sensor_full_tilt, config.max_tilt);
    }
    use std::f32::consts::FRAC_PI_2;

    fn approx(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-4
    }

    #[test]
    fn no_tilt_is_straight_down() {
        let g = tilted_gravity(Vec2::ZERO, 0.0, &TiltConfig::default());
        assert!(approx(g, Vec3::new(0.0, -9.81, 0.0)), "{g}");
    }

    #[test]
    fn forward_tilt_pulls_away_from_camera() {
        let g = tilted_gravity(Vec2::Y, 0.0, &TiltConfig::default());
        // Yaw 0 looks along -Z, so "away from the camera" is -Z.
        assert!(g.z < 0.0 && g.y < 0.0, "{g}");
        assert!((g.length() - 9.81).abs() < 1e-4);
    }

    #[test]
    fn right_tilt_pulls_right() {
        let g = tilted_gravity(Vec2::X, 0.0, &TiltConfig::default());
        assert!(g.x > 0.0, "{g}");
    }

    #[test]
    fn yaw_rotates_tilt() {
        let yaw = FRAC_PI_2;
        let g = tilted_gravity(Vec2::Y, yaw, &TiltConfig::default());
        let camera_forward = Quat::from_rotation_y(yaw) * Vec3::NEG_Z;
        let horizontal = Vec3::new(g.x, 0.0, g.z).normalize();
        assert!(
            approx(horizontal, camera_forward),
            "{horizontal} vs {camera_forward}"
        );
    }

    #[test]
    fn max_tilt_bounds_angle() {
        let cfg = TiltConfig::default();
        let g = tilted_gravity(Vec2::new(0.6, 0.8), 0.3, &cfg);
        let angle = g.angle_between(Vec3::NEG_Y);
        assert!((angle - cfg.max_tilt).abs() < 1e-4, "{angle}");
    }

    #[test]
    fn deadzone_zeroes_small_input() {
        assert_eq!(clamp_tilt(Vec2::new(0.05, 0.05), 0.1), Vec2::ZERO);
    }

    #[test]
    fn deadzone_rescales_without_jump() {
        // Just past the deadzone edge is just past zero, not a jump to 0.1.
        assert!(clamp_tilt(Vec2::new(0.1001, 0.0), 0.1).x < 1e-3);
        assert!((clamp_tilt(Vec2::X, 0.1) - Vec2::X).length() < 1e-6);
    }

    #[test]
    fn input_beyond_unit_circle_is_clamped() {
        let t = clamp_tilt(Vec2::new(1.0, 1.0), 0.1);
        assert!((t.length() - 1.0).abs() < 1e-6, "{t}");
    }
}
