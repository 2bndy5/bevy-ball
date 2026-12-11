//! Player input: turning keys, sticks and phone motion sensors into a [`TiltInput`] per player.
//!
//! Each player is an entity with a [`Player`], an [`InputSource`] and a [`TiltInput`]. Gameplay
//! systems only read [`TiltInput`], never the devices, so they don't care where tilt comes
//! from. Couch co-op later is "spawn another player bound to another gamepad".
use bevy::prelude::*;

#[cfg(target_family = "wasm")]
mod sensors_web;

use crate::{
    ball::BallSpawned,
    minigames::original::OriginalPhase,
    motion::{tilt_from_gravity, to_screen_frame},
    tilt::{TiltConfig, clamp_tilt},
};

/// A person playing. Player 0 always exists.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Player {
    pub index: u8,
}

/// Where a player's input comes from.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputSource {
    /// Keyboard and mouse, plus the first gamepad (so one person can use either).
    KeyboardMouse,
    /// One specific gamepad entity.
    Gamepad(Entity),
    /// The device's motion sensors (phones, tablets).
    MotionSensor,
}

/// What a player is asking for this frame.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
pub struct TiltInput {
    /// Tilt in `[-1, 1]²`, already clamped and dead-zoned: `y` is away from the camera, `x` is
    /// to its right.
    pub tilt: Vec2,
    /// Camera turn speed in `[-1, 1]`; positive turns left (counter-clockwise seen from above).
    pub yaw_rate: f32,
}

/// The latest motion-sensor reading, filled in by the platform's sensor code (only the
/// browser build has one so far). On desktop it stays empty and nothing uses motion.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct MotionReading {
    /// Which way gravity points, in the phone's own (device) frame (see [`crate::motion`]),
    /// if known.
    pub gravity: Option<Vec3>,
    /// How far the browser has rotated the picture (`screen.orientation.angle`, degrees).
    /// Applied to the reading *and* the calibrated level pose together, so a rotation mid-run
    /// doesn't turn the controls.
    pub screen_angle: f32,
    /// Whether a real reading has ever arrived, i.e. this device has motion sensors.
    pub available: bool,
    /// Whether the main pointer is a touch screen (phones, tablets), rather than a mouse.
    pub touch_screen: bool,
}

/// The phone pose that counts as "level" for a motion player (see [`Calibrate`]). `None`
/// until there's been a reading to take it from.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
pub struct MotionNeutral(pub Option<Vec3>);

/// Whether player 0 should use motion sensors. Chosen in the level select; not saved.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum MotionChoice {
    /// Use motion on phones and tablets (sensors *and* a touch screen), not on laptops that
    /// happen to have sensors.
    #[default]
    Auto,
    /// Use motion whenever there are sensors.
    On,
    /// Never use motion.
    Off,
}

/// Whether motion control should be on for this choice and device.
pub fn motion_wanted(choice: MotionChoice, reading: &MotionReading) -> bool {
    match choice {
        MotionChoice::Auto => reading.available && reading.touch_screen,
        MotionChoice::On => reading.available,
        MotionChoice::Off => false,
    }
}

/// Makes the way every motion player is holding their phone right now count as level.
#[derive(Event, Debug, Clone, Copy)]
pub struct Calibrate;

/// Spawns player 0 and fills every player's [`TiltInput`] each frame.
pub struct PlayerInputPlugin;

impl Plugin for PlayerInputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TiltConfig>()
            .init_resource::<MotionReading>()
            .init_resource::<MotionChoice>()
            .add_systems(Startup, spawn_first_player)
            .add_observer(calibrate_on_ball_spawn)
            .add_observer(calibrate)
            // `PreUpdate` runs before `Update`, where gameplay reads the input, so gameplay
            // always sees this frame's input. Bevy updates `ButtonInput` and gamepads in
            // `PreUpdate` too, in `InputSystems`; we run after it.
            .add_systems(
                PreUpdate,
                (
                    // Switching input mid-run would yank control away, so a change waits
                    // until the attempt is over. (`in_state` is false when there is no
                    // `OriginalPhase` at all, e.g. in the menu, so `not` lets it run there.)
                    apply_motion_choice.run_if(not(in_state(OriginalPhase::Running))),
                    read_player_input,
                )
                    .chain()
                    .after(bevy::input::InputSystems),
            );
        // The browser build reads the phone's motion sensors into `MotionReading`.
        #[cfg(target_family = "wasm")]
        app.add_plugins(sensors_web::WebSensorsPlugin);
    }
}

fn spawn_first_player(mut commands: Commands) {
    commands.spawn((
        Name::new("Player 0"),
        Player { index: 0 },
        InputSource::KeyboardMouse,
        TiltInput::default(),
        MotionNeutral::default(),
    ));
}

/// Switches player 0 between motion and keyboard/gamepad to match [`MotionChoice`].
fn apply_motion_choice(
    choice: Res<MotionChoice>,
    reading: Res<MotionReading>,
    mut players: Query<(&Player, &mut InputSource)>,
) {
    let wanted = if motion_wanted(*choice, &reading) {
        InputSource::MotionSensor
    } else {
        InputSource::KeyboardMouse
    };
    for (player, mut source) in &mut players {
        // Only player 0 (the one holding the phone); and never take away a specific gamepad.
        if player.index == 0 && !matches!(*source, InputSource::Gamepad(_)) {
            source.set_if_neq(wanted);
        }
    }
}

/// A new attempt starts level: however the player holds the phone when the ball appears.
fn calibrate_on_ball_spawn(
    spawned: On<BallSpawned>,
    reading: Res<MotionReading>,
    mut neutrals: Query<&mut MotionNeutral>,
) {
    if let Ok(mut neutral) = neutrals.get_mut(spawned.player) {
        neutral.0 = reading.gravity;
    }
}

fn calibrate(
    _calibrate: On<Calibrate>,
    reading: Res<MotionReading>,
    mut players: Query<(&InputSource, &mut MotionNeutral)>,
) {
    for (source, mut neutral) in &mut players {
        if *source == InputSource::MotionSensor {
            neutral.0 = reading.gravity;
        }
    }
}

/// Removes small stick offsets (a resting stick is rarely exactly centred) from one axis,
/// rescaling the rest like [`clamp_tilt`] so turning starts smoothly.
fn deadzone_axis(value: f32, deadzone: f32) -> f32 {
    let size = value.abs();
    if size <= deadzone {
        return 0.0;
    }
    value.signum() * (size.min(1.0) - deadzone) / (1.0 - deadzone)
}

/// +1/-1/0 for a pair of opposing keys (or arrow keys).
fn axis(keys: &ButtonInput<KeyCode>, positive: &[KeyCode], negative: &[KeyCode]) -> f32 {
    let pressed = |codes: &[KeyCode]| codes.iter().any(|&code| keys.pressed(code));
    (pressed(positive) as i8 - pressed(negative) as i8) as f32
}

pub fn read_player_input(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    gamepads: Query<(Entity, &Gamepad)>,
    config: Res<TiltConfig>,
    reading: Res<MotionReading>,
    mut players: Query<(&InputSource, &mut TiltInput, Option<&mut MotionNeutral>)>,
) {
    let first_gamepad = gamepads.iter().next().map(|(entity, _)| entity);
    for (source, mut input, neutral) in &mut players {
        if *source == InputSource::MotionSensor {
            let tilt = match (reading.gravity, neutral) {
                (Some(gravity), Some(mut neutral)) => {
                    // No level pose yet (the ball appeared before the first reading): the
                    // first reading is it.
                    let level = *neutral.0.get_or_insert(gravity);
                    // Both are in the phone's own frame; turn both to the screen as it is
                    // *now*, so a mid-run rotation can't put them in different frames.
                    let angle = reading.screen_angle;
                    tilt_from_gravity(
                        to_screen_frame(gravity, angle),
                        to_screen_frame(level, angle),
                        config.sensor_full_tilt,
                        config.deadzone,
                    )
                }
                _ => Vec2::ZERO,
            };
            // Motion players have no camera-turn control; the camera follows on its own.
            input.set_if_neq(TiltInput {
                tilt,
                yaw_rate: 0.0,
            });
            continue;
        }
        let mut raw = Vec2::ZERO;
        let mut yaw_rate = 0.0;

        // `Option<Res<..>>` because headless tests (and future platforms) may have no keyboard.
        if *source == InputSource::KeyboardMouse
            && let Some(keys) = &keys
        {
            raw.x += axis(
                keys,
                &[KeyCode::KeyD, KeyCode::ArrowRight],
                &[KeyCode::KeyA, KeyCode::ArrowLeft],
            );
            raw.y += axis(
                keys,
                &[KeyCode::KeyW, KeyCode::ArrowUp],
                &[KeyCode::KeyS, KeyCode::ArrowDown],
            );
            yaw_rate += axis(keys, &[KeyCode::KeyQ], &[KeyCode::KeyE]);
        }

        let gamepad = match *source {
            InputSource::KeyboardMouse => first_gamepad,
            InputSource::Gamepad(entity) => Some(entity),
            InputSource::MotionSensor => None,
        };
        if let Some((_, gamepad)) = gamepad.and_then(|entity| gamepads.get(entity).ok()) {
            raw += gamepad.left_stick();
            // Stick right should turn the camera right (clockwise), i.e. a negative yaw rate.
            yaw_rate -= deadzone_axis(gamepad.right_stick().x, config.deadzone);
        }

        // Keyboard and gamepad together (e.g. W + stick up) must not tilt past the maximum.
        let tilt = clamp_tilt(raw, config.deadzone);
        let yaw_rate = yaw_rate.clamp(-1.0, 1.0);
        // Only write when something changed, so `Changed<TiltInput>` stays meaningful.
        input.set_if_neq(TiltInput { tilt, yaw_rate });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ball::BallSpawned, minigames::original::OriginalPhase, motion::gravity_from_orientation,
    };

    /// A headless app with just our input plugin, and a keyboard we can press keys on.
    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, PlayerInputPlugin))
            .init_resource::<ButtonInput<KeyCode>>();
        app
    }

    fn player_zero_tilt(app: &mut App) -> Vec2 {
        let mut query = app.world_mut().query::<(&Player, &TiltInput)>();
        let (_, input) = query
            .iter(app.world())
            .find(|(player, _)| player.index == 0)
            .expect("player 0 is spawned at startup");
        input.tilt
    }

    #[test]
    fn keyboard_forward_sets_positive_y() {
        let mut app = app();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        app.update();
        assert_eq!(player_zero_tilt(&mut app), Vec2::Y);
    }

    #[test]
    fn combined_input_is_clamped_to_unit_circle() {
        let mut app = app();
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.press(KeyCode::KeyW);
        keys.press(KeyCode::KeyD);
        keys.press(KeyCode::ArrowUp);
        app.update();
        let tilt = player_zero_tilt(&mut app);
        assert!(tilt.length() <= 1.0 + 1e-6, "{tilt}");
        assert!(tilt.x > 0.0 && tilt.y > 0.0, "{tilt}");
    }

    #[test]
    fn released_keys_stop_tilting() {
        let mut app = app();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyA);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::KeyA);
        app.update();
        assert_eq!(player_zero_tilt(&mut app), Vec2::ZERO);
    }

    fn player_zero(app: &mut App) -> Entity {
        let mut query = app.world_mut().query::<(Entity, &Player)>();
        query
            .iter(app.world())
            .find(|(_, player)| player.index == 0)
            .map(|(entity, _)| entity)
            .expect("player 0 is spawned at startup")
    }

    fn yaw_rate(app: &mut App) -> f32 {
        let player = player_zero(app);
        app.world().get::<TiltInput>(player).unwrap().yaw_rate
    }

    #[test]
    fn small_right_stick_offset_does_not_turn_the_camera() {
        let mut app = app();
        let mut gamepad = Gamepad::default();
        gamepad.analog_mut().set(GamepadAxis::RightStickX, 0.05);
        let pad = app.world_mut().spawn(gamepad).id();
        app.update();
        assert_eq!(yaw_rate(&mut app), 0.0);
        app.world_mut()
            .get_mut::<Gamepad>(pad)
            .unwrap()
            .analog_mut()
            .set(GamepadAxis::RightStickX, 1.0);
        app.update();
        assert_eq!(yaw_rate(&mut app), -1.0);
    }

    /// An app whose player 0 already uses motion, with the given neutral and reading.
    fn motion_app(neutral: Option<Vec3>, gravity: Option<Vec3>) -> App {
        let mut app = app();
        app.update();
        let player = player_zero(&mut app);
        app.world_mut()
            .entity_mut(player)
            .insert((InputSource::MotionSensor, MotionNeutral(neutral)));
        // Lock the choice on, so the auto-switch doesn't undo the source set above.
        app.insert_resource(MotionChoice::On);
        app.insert_resource(MotionReading {
            gravity,
            available: true,
            touch_screen: true,
            ..default()
        });
        app
    }

    fn neutral(app: &mut App) -> Option<Vec3> {
        let player = player_zero(app);
        app.world().get::<MotionNeutral>(player).unwrap().0
    }

    #[test]
    fn motion_player_tilts_from_the_reading() {
        let mut app = motion_app(
            Some(Vec3::NEG_Z),
            Some(gravity_from_orientation(-10.0, 0.0)),
        );
        app.update();
        let tilt = player_zero_tilt(&mut app);
        assert!(tilt.y > 0.0, "{tilt}");
    }

    #[test]
    fn first_reading_becomes_the_neutral() {
        let reading = gravity_from_orientation(30.0, 5.0);
        let mut app = motion_app(None, Some(reading));
        app.update();
        assert_eq!(neutral(&mut app), Some(reading));
        assert_eq!(player_zero_tilt(&mut app), Vec2::ZERO);
    }

    #[test]
    fn no_reading_means_no_tilt() {
        let mut app = motion_app(None, None);
        app.update();
        assert_eq!(player_zero_tilt(&mut app), Vec2::ZERO);
        assert_eq!(neutral(&mut app), None);
    }

    #[test]
    fn ball_spawn_recalibrates() {
        let reading = gravity_from_orientation(30.0, 0.0);
        let mut app = motion_app(Some(Vec3::NEG_Z), Some(reading));
        let player = player_zero(&mut app);
        let ball = app.world_mut().spawn_empty().id();
        app.world_mut().trigger(BallSpawned {
            ball,
            player,
            yaw: 0.0,
        });
        assert_eq!(neutral(&mut app), Some(reading));
    }

    #[test]
    fn rotating_the_screen_keeps_the_controls() {
        use crate::motion::gravity_from_orientation as pose;
        // Held sideways (landscape) and calibrated there; the reading and the level pose are
        // both in the phone's own frame.
        let mut app = motion_app(Some(pose(0.0, -50.0)), Some(pose(0.0, -50.0)));
        let angle = |app: &mut App, degrees: f32| {
            app.world_mut().resource_mut::<MotionReading>().screen_angle = degrees;
            app.update();
        };
        angle(&mut app, 90.0);
        assert!(player_zero_tilt(&mut app).length() < 1e-4);
        // The browser flips the picture (landscape the other way round): still level.
        angle(&mut app, 270.0);
        assert!(player_zero_tilt(&mut app).length() < 1e-4);

        // Lower the phone's right edge 10 degrees. At 90 degrees that edge is the top of the
        // picture, so the ball rolls away; flipped, it is the bottom, so the ball comes back.
        app.world_mut().resource_mut::<MotionReading>().gravity = Some(pose(0.0, -40.0));
        angle(&mut app, 90.0);
        assert!(
            player_zero_tilt(&mut app).y > 0.1,
            "{}",
            player_zero_tilt(&mut app)
        );
        angle(&mut app, 270.0);
        assert!(
            player_zero_tilt(&mut app).y < -0.1,
            "{}",
            player_zero_tilt(&mut app)
        );
    }

    #[test]
    fn calibrate_resets_the_neutral() {
        let reading = gravity_from_orientation(30.0, 0.0);
        let mut app = motion_app(Some(Vec3::NEG_Z), Some(reading));
        app.world_mut().trigger(Calibrate);
        assert_eq!(neutral(&mut app), Some(reading));
    }

    #[test]
    fn motion_wanted_follows_the_choice() {
        let reading = |available, touch_screen| MotionReading {
            gravity: None,
            available,
            touch_screen,
            ..default()
        };
        for (available, touch) in [(false, false), (false, true), (true, false), (true, true)] {
            let r = reading(available, touch);
            assert!(!motion_wanted(MotionChoice::Off, &r));
            assert_eq!(motion_wanted(MotionChoice::On, &r), available);
            assert_eq!(motion_wanted(MotionChoice::Auto, &r), available && touch);
        }
    }

    fn source(app: &mut App) -> InputSource {
        let player = player_zero(app);
        *app.world().get::<InputSource>(player).unwrap()
    }

    fn phone_reading() -> MotionReading {
        MotionReading {
            gravity: Some(Vec3::NEG_Z),
            available: true,
            touch_screen: true,
            ..default()
        }
    }

    #[test]
    fn auto_motion_switches_player_zero_outside_a_run() {
        let mut app = app();
        app.update();
        assert_eq!(source(&mut app), InputSource::KeyboardMouse);
        app.insert_resource(phone_reading());
        app.update();
        assert_eq!(source(&mut app), InputSource::MotionSensor);
        app.insert_resource(MotionChoice::Off);
        app.update();
        assert_eq!(source(&mut app), InputSource::KeyboardMouse);
    }

    #[test]
    fn motion_switch_waits_while_running() {
        let mut app = app();
        // Only the phase resource matters to the run condition, so set it directly.
        app.insert_resource(State::new(OriginalPhase::Running));
        app.update();
        app.insert_resource(phone_reading());
        app.update();
        assert_eq!(source(&mut app), InputSource::KeyboardMouse);
        app.insert_resource(State::new(OriginalPhase::Results));
        app.update();
        assert_eq!(source(&mut app), InputSource::MotionSensor);
    }
}
