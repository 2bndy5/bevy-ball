//! The chase camera: follows a player's ball, turns on request, and tilts with the board.
use bevy::prelude::*;

use crate::{
    ball::{Ball, BallSpawned},
    input::{InputSource, TiltInput},
    tilt::{TiltConfig, tilt_rotation},
};

/// A camera following one player's ball.
#[derive(Component, Debug, Clone)]
pub struct PlayerCamera {
    /// The [`crate::input::Player`] entity it follows.
    pub player: Entity,
    /// Which way it faces, in radians about +Y (0 = looking along -Z).
    pub yaw: f32,
    /// How far behind the ball it sits, in metres.
    pub distance: f32,
    /// How far above the ball it sits, in metres.
    pub height: f32,
    /// Where it's looking (the ball's position, smoothed).
    pub focus: Vec3,
    /// The tilt it's showing (the player's tilt, smoothed).
    pub shown_tilt: Vec2,
}

/// How fast the camera turns at full yaw input, in radians per second.
const TURN_SPEED: f32 = 2.0;
/// How quickly the camera catches up with the ball and the tilt (higher is snappier).
const FOLLOW_RATE: f32 = 8.0;

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(follow_new_ball)
            // After physics has moved the ball this frame: the fixed-rate physics steps and the
            // interpolated (smoothed) ball `Transform` are both done before `Update` runs, so
            // the camera isn't a frame behind.
            .add_systems(Update, chase);
    }
}

/// When a player's ball spawns, point their camera (spawning it if needed) the start's way.
fn follow_new_ball(
    spawned: On<BallSpawned>,
    balls: Query<&Transform, With<Ball>>,
    mut cameras: Query<&mut PlayerCamera>,
    mut commands: Commands,
) {
    let focus = balls
        .get(spawned.ball)
        .map(|t| t.translation)
        .unwrap_or_default();
    if let Some(mut camera) = cameras.iter_mut().find(|c| c.player == spawned.player) {
        camera.yaw = spawned.yaw;
        camera.focus = focus;
        camera.shown_tilt = Vec2::ZERO;
        return;
    }
    let camera = PlayerCamera {
        player: spawned.player,
        yaw: spawned.yaw,
        distance: 4.0,
        height: 2.2,
        focus,
        shown_tilt: Vec2::ZERO,
    };
    commands.spawn((
        Name::new("Player camera"),
        Camera3d::default(),
        // Start where `chase` would put it, not at the origin for the first frame.
        camera_pose(&camera, Quat::IDENTITY),
        camera,
    ));
}

/// Where the camera goes and how it's turned, around `focus`, before any smoothing.
///
/// The board tilts by `tilt_rotation(...)` around the ball. Instead of rotating the level, we
/// rotate the *camera* the opposite way around the same point: on screen it looks the same.
pub fn camera_pose(camera: &PlayerCamera, tilt: Quat) -> Transform {
    let facing = Quat::from_rotation_y(camera.yaw);
    let offset = facing * Vec3::new(0.0, camera.height, camera.distance);
    let untilted = Transform::from_translation(camera.focus + offset)
        .looking_at(camera.focus + Vec3::Y * 0.3, Vec3::Y);
    let undo_tilt = tilt.inverse();
    Transform {
        translation: camera.focus + undo_tilt * offset,
        rotation: undo_tilt * untilted.rotation,
        ..default()
    }
}

fn chase(
    time: Res<Time>,
    config: Res<TiltConfig>,
    balls: Query<(&Ball, &Transform), Without<PlayerCamera>>,
    players: Query<(&TiltInput, &InputSource)>,
    mut cameras: Query<(&mut PlayerCamera, &mut Transform)>,
) {
    let dt = time.delta_secs();
    // Exponential smoothing: close the same *fraction* of the gap each second, whatever the
    // frame rate.
    let blend = 1.0 - (-FOLLOW_RATE * dt).exp();
    for (mut camera, mut transform) in &mut cameras {
        let Ok((input, source)) = players.get(camera.player) else {
            continue;
        };
        camera.yaw += input.yaw_rate * TURN_SPEED * dt;
        if let Some((_, ball)) = balls.iter().find(|(b, _)| b.player == camera.player) {
            camera.focus = camera.focus.lerp(ball.translation, blend);
        }
        // With motion controls the device itself is tilted, so tilting the view as well would
        // double the effect.
        let target_tilt = if *source == InputSource::MotionSensor {
            Vec2::ZERO
        } else {
            input.tilt
        };
        camera.shown_tilt = camera.shown_tilt.lerp(target_tilt, blend);
        let tilt = tilt_rotation(camera.shown_tilt, camera.yaw, config.max_tilt);
        *transform = camera_pose(&camera, tilt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera(yaw: f32) -> PlayerCamera {
        PlayerCamera {
            player: Entity::PLACEHOLDER,
            yaw,
            distance: 4.0,
            height: 1.5,
            focus: Vec3::ZERO,
            shown_tilt: Vec2::ZERO,
        }
    }

    #[test]
    fn new_camera_starts_at_its_pose() {
        let mut world = World::new();
        world.add_observer(follow_new_ball);
        let player = world.spawn_empty().id();
        let ball = world
            .spawn((
                crate::ball::Ball { player },
                Transform::from_xyz(1.0, 2.0, 3.0),
            ))
            .id();
        world.trigger(BallSpawned {
            ball,
            player,
            yaw: 0.5,
        });
        world.flush();
        let (cam, transform) = world
            .query::<(&PlayerCamera, &Transform)>()
            .single(&world)
            .unwrap();
        assert_eq!(*transform, camera_pose(cam, Quat::IDENTITY));
        assert_ne!(*transform, Transform::default());
    }

    #[test]
    fn untilted_camera_sits_behind_and_above() {
        let pose = camera_pose(&camera(0.0), Quat::IDENTITY);
        assert!((pose.translation - Vec3::new(0.0, 1.5, 4.0)).length() < 1e-5);
        // Looking forward (-Z) and a little down.
        let forward = pose.forward();
        assert!(forward.z < -0.9 && forward.y < 0.0, "{forward:?}");
    }

    #[test]
    fn forward_tilt_flattens_the_view() {
        // Tipping the far edge down turns the floor away from the camera, so we see it at a
        // shallower angle: as if the camera dropped lower and looked less steeply down.
        let flat = camera_pose(&camera(0.0), Quat::IDENTITY);
        let tilt = tilt_rotation(Vec2::Y, 0.0, 20f32.to_radians());
        let tilted = camera_pose(&camera(0.0), tilt);
        assert!(tilted.translation.y < flat.translation.y, "{tilted:?}");
        assert!(tilted.forward().y > flat.forward().y);
    }
}
