//! Phone tilt maths: turning motion-sensor readings into a [`crate::input::TiltInput`] tilt.
//!
//! Nothing here touches a browser or a phone, so it is tested natively; the platform code
//! (`input/sensors_web.rs` today, Android later) only fetches the numbers.
//!
//! ## Frames
//!
//! The *device frame* is the phone's own: x to the right edge, y to the top edge, z out of the
//! screen towards your face (the W3C DeviceOrientation convention). The *screen frame* is the
//! same but turned with the picture when the browser rotates it (portrait ↔ landscape), so x is
//! always "right as the player sees it".
//!
//! ## Why gravity, not angles
//!
//! Browsers report the phone's pose as three angles (`alpha`, `beta`, `gamma`). Those angles
//! jump around when the phone is held near upright, which is how you hold a phone in
//! landscape. The direction gravity points, worked out from the angles, doesn't jump, so all
//! the maths here works with that direction instead.
use bevy::math::{Quat, Vec2, Vec3};

use crate::tilt::clamp_tilt;

/// Which way gravity points in the device frame, for a phone at `beta` / `gamma` degrees.
///
/// `beta` is how far the top edge is lifted (front-to-back tilt); `gamma` is how far the right
/// edge is lowered (side-to-side). `alpha` (compass heading) doesn't change where "down" is,
/// so it isn't needed. A phone lying flat, face up, gives `(0, 0, -1)`: down, into the screen.
pub fn gravity_from_orientation(beta_deg: f32, gamma_deg: f32) -> Vec3 {
    let (sin_b, cos_b) = beta_deg.to_radians().sin_cos();
    let (sin_g, cos_g) = gamma_deg.to_radians().sin_cos();
    // Undo the browser's rotations (gamma about y, then beta about x) on world "down".
    Vec3::new(cos_b * sin_g, -sin_b, -cos_b * cos_g)
}

/// Turns a device-frame direction into the screen frame, given how far the browser has rotated
/// the picture (`screen.orientation.angle`: 0, 90, 180 or 270 degrees).
pub fn to_screen_frame(gravity: Vec3, screen_angle_deg: f32) -> Vec3 {
    let (sin_a, cos_a) = screen_angle_deg.to_radians().sin_cos();
    Vec3::new(
        gravity.x * cos_a - gravity.y * sin_a,
        gravity.x * sin_a + gravity.y * cos_a,
        gravity.z,
    )
}

/// One `deviceorientation` event as gravity in the device frame, or `None` if it carried no
/// angles.
///
/// Desktop browsers without sensors fire a single event with null angles; that must not count
/// as a phone. Readings stay in the device frame: the calibrated level pose is kept that way
/// too, and both are turned to the screen together when tilt is worked out (see
/// `crate::input`), so a mid-run screen rotation can't mismatch them.
pub fn reading_from_event(beta: Option<f64>, gamma: Option<f64>) -> Option<Vec3> {
    Some(gravity_from_orientation(beta? as f32, gamma? as f32))
}

/// The tilt input (`[-1, 1]²`, like a stick) for gravity `gravity`, measured from the
/// calibrated `neutral` (both in the screen frame).
///
/// Tipping the phone `full_tilt` radians from neutral is full tilt. `x` is towards the right
/// edge going down, `y` the top edge going down (away from the player).
pub fn tilt_from_gravity(gravity: Vec3, neutral: Vec3, full_tilt: f32, deadzone: f32) -> Vec2 {
    // Turn the whole picture so that neutral is "flat" (gravity straight into the screen);
    // then gravity's sideways part says which way, and its angle from straight-in how much.
    let to_flat = Quat::from_rotation_arc(neutral.normalize(), Vec3::NEG_Z);
    let flat = to_flat * gravity.normalize();
    let angle = flat.angle_between(Vec3::NEG_Z);
    let sideways = flat.truncate();
    let direction = if sideways.length() > 1e-6 {
        sideways.normalize()
    } else if angle > 1.0 {
        // Upside down relative to neutral: no sideways part to pick a direction from. Any
        // direction is equally right; forward at least makes the ball move.
        Vec2::Y
    } else {
        return Vec2::ZERO;
    };
    clamp_tilt(direction * angle / full_tilt, deadzone)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::math::{Vec2, Vec3};

    const FULL: f32 = 20.0 * std::f32::consts::PI / 180.0;

    fn close(a: Vec3, b: Vec3) -> bool {
        a.distance(b) < 1e-4
    }

    #[test]
    fn flat_phone_points_gravity_into_the_screen() {
        assert!(close(gravity_from_orientation(0.0, 0.0), Vec3::NEG_Z));
    }

    #[test]
    fn upright_phone_points_gravity_down_the_screen() {
        assert!(close(gravity_from_orientation(90.0, 0.0), Vec3::NEG_Y));
    }

    #[test]
    fn right_edge_down_points_gravity_right() {
        let g = gravity_from_orientation(0.0, 30.0);
        assert!(g.x > 0.0, "{g}");
        assert!((g.length() - 1.0).abs() < 1e-4);
    }

    #[test]
    fn gravity_is_continuous_near_upright() {
        let a = gravity_from_orientation(89.5, 30.0);
        let b = gravity_from_orientation(90.5, 30.0);
        assert!(a.distance(b) < 0.05, "{a} vs {b}");
    }

    #[test]
    fn screen_rotation_remaps_axes() {
        assert!(close(to_screen_frame(Vec3::X, 0.0), Vec3::X));
        assert!(close(to_screen_frame(Vec3::X, 90.0), Vec3::Y));
        assert!(close(to_screen_frame(Vec3::X, 180.0), Vec3::NEG_X));
        assert!(close(to_screen_frame(Vec3::X, 270.0), Vec3::NEG_Y));
    }

    #[test]
    fn null_angles_are_not_a_reading() {
        assert_eq!(reading_from_event(None, Some(1.0)), None);
        assert_eq!(reading_from_event(Some(1.0), None), None);
        assert_eq!(reading_from_event(None, None), None);
        assert!(reading_from_event(Some(0.0), Some(0.0)).is_some());
    }

    #[test]
    fn level_phone_gives_no_tilt() {
        assert_eq!(
            tilt_from_gravity(Vec3::NEG_Z, Vec3::NEG_Z, FULL, 0.1),
            Vec2::ZERO
        );
    }

    #[test]
    fn top_edge_away_rolls_forward() {
        let tilt = tilt_from_gravity(gravity_from_orientation(-10.0, 0.0), Vec3::NEG_Z, FULL, 0.0);
        assert!((tilt.y - 0.5).abs() < 1e-3, "{tilt}");
        assert!(tilt.x.abs() < 1e-4, "{tilt}");
    }

    #[test]
    fn right_edge_down_rolls_right() {
        let tilt = tilt_from_gravity(gravity_from_orientation(0.0, 10.0), Vec3::NEG_Z, FULL, 0.0);
        assert!((tilt.x - 0.5).abs() < 1e-3, "{tilt}");
        assert!(tilt.y.abs() < 1e-4, "{tilt}");
    }

    #[test]
    fn tilt_is_measured_from_the_neutral() {
        let neutral = gravity_from_orientation(40.0, 0.0);
        assert!(tilt_from_gravity(neutral, neutral, FULL, 0.0).length() < 1e-4);
        let tilt = tilt_from_gravity(gravity_from_orientation(30.0, 0.0), neutral, FULL, 0.0);
        assert!((tilt.y - 0.5).abs() < 1e-3, "{tilt}");
    }

    #[test]
    fn tilt_past_full_clamps_to_one() {
        let tilt = tilt_from_gravity(gravity_from_orientation(-45.0, 0.0), Vec3::NEG_Z, FULL, 0.0);
        assert!((tilt.length() - 1.0).abs() < 1e-4, "{tilt}");
    }

    #[test]
    fn upside_down_gives_full_finite_tilt() {
        let tilt = tilt_from_gravity(Vec3::Z, Vec3::NEG_Z, FULL, 0.1);
        assert!(tilt.is_finite(), "{tilt}");
        assert!((tilt.length() - 1.0).abs() < 1e-4, "{tilt}");
    }
}
