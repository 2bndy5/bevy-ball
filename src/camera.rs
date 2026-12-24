//! The chase camera: follows a player's ball, turns on request (or by itself for phone
//! players), and tilts with the board.
use avian3d::prelude::LinearVelocity;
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

/// A ball its player's camera doesn't follow, because it's following another one of theirs.
#[derive(Component, Debug, Default)]
pub struct OffCamera;

/// How fast the camera turns at full yaw input, in radians per second.
const TURN_SPEED: f32 = 2.0;
/// How quickly the camera catches up with the ball and the tilt (higher is snappier).
const FOLLOW_RATE: f32 = 8.0;

/// How the camera turns by itself for motion (phone) players, who have no turn control.
///
/// It eases towards the way the ball is rolling. Tilt is measured relative to the camera, so
/// a held sideways tilt makes the ball curve as the camera follows; a lazy `rate` keeps that
/// gentle. These are the knobs to tune by feel on a phone.
#[derive(Resource, Debug, Clone)]
pub struct CameraFollow {
    /// Below this horizontal speed (m/s) the camera doesn't turn: a ball that's nearly still
    /// has no meaningful direction, and its wobbles would swing the view.
    pub min_speed: f32,
    /// How quickly the camera catches up with the ball's heading: the fraction of the gap
    /// closed per second is `1 - e^(-rate)` (so 0.8 closes about 55% a second).
    pub rate: f32,
}

impl Default for CameraFollow {
    fn default() -> Self {
        Self {
            min_speed: 1.0,
            rate: 0.8,
        }
    }
}

/// The camera's yaw after `dt` seconds of easing towards the direction of `velocity`.
pub fn auto_yaw(yaw: f32, velocity: Vec3, dt: f32, follow: &CameraFollow) -> f32 {
    let flat = Vec2::new(velocity.x, velocity.z);
    if flat.length() < follow.min_speed {
        return yaw;
    }
    // At yaw 0 the camera looks along -Z; yaw θ looks along (-sin θ, -cos θ).
    let heading = (-velocity.x).atan2(-velocity.z);
    // The signed gap, wrapped into -π..π so the camera turns the short way round.
    let gap = (heading - yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
        - std::f32::consts::PI;
    yaw + gap * (1.0 - (-follow.rate * dt).exp())
}

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CameraFollow>()
            .add_observer(follow_new_ball)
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

/// Moves each camera after its player's ball.
#[allow(clippy::type_complexity)]
pub fn chase(
    time: Res<Time>,
    config: Res<TiltConfig>,
    follow: Res<CameraFollow>,
    balls: Query<
        (&Ball, &Transform, Option<&LinearVelocity>),
        (Without<PlayerCamera>, Without<OffCamera>),
    >,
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
        if let Some((_, ball, velocity)) = balls.iter().find(|(b, ..)| b.player == camera.player) {
            camera.focus = camera.focus.lerp(ball.translation, blend);
            if *source == InputSource::MotionSensor
                && let Some(velocity) = velocity
            {
                camera.yaw = auto_yaw(camera.yaw, velocity.0, dt, &follow);
            }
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

    const DT: f32 = 0.1;

    #[test]
    fn still_ball_keeps_the_yaw() {
        let follow = CameraFollow::default();
        assert_eq!(auto_yaw(0.3, Vec3::new(0.5, 0.0, 0.0), DT, &follow), 0.3);
    }

    #[test]
    fn camera_turns_towards_travel() {
        let follow = CameraFollow::default();
        // Rolling along +X means heading -π/2 (yaw 0 looks along -Z).
        let yaw = auto_yaw(0.0, Vec3::new(3.0, 0.0, 0.0), DT, &follow);
        let heading = -std::f32::consts::FRAC_PI_2;
        assert!(yaw < 0.0 && yaw > heading, "{yaw}");
    }

    #[test]
    fn camera_turns_the_short_way_round() {
        let follow = CameraFollow::default();
        // Heading -3.0 is just past π from yaw 3.0: turning up through π is the short way.
        // Heading θ rolls along (-sin θ, -cos θ); for θ = -3 that is (sin 3, -cos 3).
        let velocity = Vec3::new(3.0f32.sin(), 0.0, -3.0f32.cos()) * 3.0;
        let yaw = auto_yaw(3.0, velocity, DT, &follow);
        assert!(yaw > 3.0, "{yaw}");
    }

    #[test]
    fn faster_rate_turns_further() {
        let velocity = Vec3::new(3.0, 0.0, 0.0);
        let slow = auto_yaw(0.0, velocity, DT, &CameraFollow::default());
        let fast = auto_yaw(
            0.0,
            velocity,
            DT,
            &CameraFollow {
                rate: 2.0,
                ..default()
            },
        );
        assert!(fast < slow, "{fast} vs {slow}");
    }

    #[test]
    fn motion_camera_follows_but_keyboard_camera_does_not() {
        use avian3d::prelude::LinearVelocity;
        use bevy::time::TimeUpdateStrategy;
        use std::time::Duration;

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, CameraPlugin))
            .init_resource::<TiltConfig>()
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                100,
            )));
        let mut cameras = Vec::new();
        for source in [InputSource::MotionSensor, InputSource::KeyboardMouse] {
            let player = app.world_mut().spawn((source, TiltInput::default())).id();
            app.world_mut().spawn((
                crate::ball::Ball { player },
                Transform::default(),
                LinearVelocity(Vec3::new(3.0, 0.0, 0.0)),
            ));
            cameras.push(
                app.world_mut()
                    .spawn((
                        PlayerCamera {
                            player,
                            ..camera(0.0)
                        },
                        Transform::default(),
                    ))
                    .id(),
            );
        }
        for _ in 0..5 {
            app.update();
        }
        let yaw = |app: &App, camera| app.world().get::<PlayerCamera>(camera).unwrap().yaw;
        assert!(yaw(&app, cameras[0]) < -0.01, "{}", yaw(&app, cameras[0]));
        assert_eq!(yaw(&app, cameras[1]), 0.0);
    }
}
