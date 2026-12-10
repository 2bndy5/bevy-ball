//! Player input: turning keys, sticks and (later) phone sensors into a [`TiltInput`] per player.
//!
//! Each player is an entity with a [`Player`], an [`InputSource`] and a [`TiltInput`]. Gameplay
//! systems only read [`TiltInput`], never the devices, so they don't care where tilt comes
//! from. Couch co-op later is "spawn another player bound to another gamepad".
use bevy::prelude::*;

use crate::tilt::{TiltConfig, clamp_tilt};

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

/// Spawns player 0 and fills every player's [`TiltInput`] each frame.
pub struct PlayerInputPlugin;

impl Plugin for PlayerInputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TiltConfig>()
            .add_systems(Startup, spawn_first_player)
            // `PreUpdate` runs before `Update`, where gameplay reads the input, so gameplay
            // always sees this frame's input. Bevy updates `ButtonInput` and gamepads in
            // `PreUpdate` too, in `InputSystems`; we run after it.
            .add_systems(
                PreUpdate,
                read_player_input.after(bevy::input::InputSystems),
            );
    }
}

fn spawn_first_player(mut commands: Commands) {
    commands.spawn((
        Name::new("Player 0"),
        Player { index: 0 },
        InputSource::KeyboardMouse,
        TiltInput::default(),
    ));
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
    mut players: Query<(&InputSource, &mut TiltInput)>,
) {
    let first_gamepad = gamepads.iter().next().map(|(entity, _)| entity);
    for (source, mut input) in &mut players {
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
            yaw_rate -= gamepad.right_stick().x;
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
}
