//! The action buttons, hop and "use what you hold", on whatever the player has in their hands:
//! keys, a gamepad, or buttons on the screen.
//!
//! On-screen buttons are drawn elsewhere ([`crate::action_hud`]), which notes in [`ActionZones`]
//! where they ended up. They aren't Bevy `Button`s, because those act when a finger *lifts*, and
//! a hop has to come the moment it lands.
use bevy::{input::InputSystems, prelude::*, window::PrimaryWindow};

use crate::input::{InputSource, MotionReading, Player};

/// What the player used last, so the screen can show the right buttons.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Controls {
    #[default]
    Keyboard,
    Gamepad,
    Touch,
}

/// Where the on-screen buttons are, in logical pixels. `None`: it isn't showing, so it can't be
/// pressed.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct ActionZones {
    pub hop: Option<Rect>,
    pub spend: Option<Rect>,
}

/// The action buttons this player pressed this very frame.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ActionInput {
    pub hop: bool,
    /// Use the pickup they hold.
    pub spend: bool,
}

/// When [`ActionInput`] is filled in, in `PreUpdate`.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct ActionSystems;

pub struct ActionsPlugin;

impl Plugin for ActionsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Controls>()
            .init_resource::<ActionZones>()
            .init_resource::<MotionReading>()
            .add_systems(
                PreUpdate,
                (note_controls, read_actions)
                    .chain()
                    .in_set(ActionSystems)
                    .after(InputSystems),
            );
    }
}

/// Notes which kind of device was used last. Not the mouse: it's used along with the keyboard, and
/// browsers may send pretend mouse events for a finger.
fn note_controls(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    gamepads: Query<&Gamepad>,
    touches: Option<Res<Touches>>,
    reading: Res<MotionReading>,
    mut was_touch_screen: Local<bool>,
    mut controls: ResMut<Controls>,
) {
    // A phone starts with buttons on the screen: its player shouldn't have to find them first.
    let found_touch_screen = reading.touch_screen && !*was_touch_screen;
    *was_touch_screen = reading.touch_screen;
    let touched = touches.is_some_and(|touches| touches.iter_just_pressed().next().is_some());
    let now = if touched || found_touch_screen {
        Controls::Touch
    } else if gamepads
        .iter()
        .any(|pad| pad.get_just_pressed().next().is_some())
    {
        Controls::Gamepad
    } else if keys.is_some_and(|keys| keys.get_just_pressed().next().is_some()) {
        Controls::Keyboard
    } else {
        return;
    };
    controls.set_if_neq(now);
}

/// Whether a finger or the mouse was pressed down inside `zone` this frame. Every finger counts:
/// another one may be busy elsewhere on the screen.
pub fn pressed_in(
    zone: Option<Rect>,
    touches: Option<&Touches>,
    mouse: Option<&ButtonInput<MouseButton>>,
    windows: &Query<&Window, With<PrimaryWindow>>,
) -> bool {
    let Some(zone) = zone else { return false };
    let tapped = touches.is_some_and(|touches| {
        touches
            .iter_just_pressed()
            .any(|touch| zone.contains(touch.position()))
    });
    let clicked = mouse.is_some_and(|mouse| mouse.just_pressed(MouseButton::Left))
        && windows
            .iter()
            .next()
            .and_then(Window::cursor_position)
            .is_some_and(|at| zone.contains(at));
    tapped || clicked
}

#[allow(clippy::too_many_arguments)]
fn read_actions(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    gamepads: Query<&Gamepad>,
    touches: Option<Res<Touches>>,
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    zones: Res<ActionZones>,
    mut players: Query<(&InputSource, &mut ActionInput), With<Player>>,
) {
    for (source, mut input) in &mut players {
        let (pad, shared) = match *source {
            InputSource::Gamepad(entity) => (gamepads.get(entity).ok(), false),
            // Somebody tilting a phone can have a keyboard or gamepad connected as well.
            InputSource::KeyboardMouse | InputSource::MotionSensor => {
                (gamepads.iter().next(), true)
            }
        };
        let pressed = |key, button, zone| {
            let on_pad = pad.is_some_and(|pad| pad.just_pressed(button));
            let on_keys = keys.as_ref().is_some_and(|keys| keys.just_pressed(key));
            let on_screen = pressed_in(zone, touches.as_deref(), mouse.as_deref(), &windows);
            on_pad || (shared && (on_keys || on_screen))
        };
        input.set_if_neq(ActionInput {
            hop: pressed(KeyCode::Space, GamepadButton::South, zones.hop),
            spend: pressed(KeyCode::KeyF, GamepadButton::West, zones.spend),
        });
    }
}

#[cfg(test)]
mod tests {
    use bevy::input::{
        InputPlugin,
        touch::{TouchInput, TouchPhase},
    };

    use super::*;

    const HOP: Vec2 = Vec2::new(500.0, 500.0);
    const SPEND: Vec2 = Vec2::new(100.0, 500.0);
    const ELSEWHERE: Vec2 = Vec2::new(300.0, 100.0);

    /// Both buttons on the screen, and one player.
    fn app(source: InputSource) -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, InputPlugin, ActionsPlugin));
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        let zone = |at| Some(Rect::from_center_size(at, Vec2::splat(100.0)));
        app.insert_resource(ActionZones {
            hop: zone(HOP),
            spend: zone(SPEND),
        });
        let player = app.world_mut().spawn((Player { index: 0 }, source)).id();
        app.update();
        (app, player)
    }

    fn input(app: &App, player: Entity) -> (bool, bool) {
        let input = app.world().get::<ActionInput>(player).unwrap();
        (input.hop, input.spend)
    }

    fn controls(app: &App) -> Controls {
        *app.world().resource::<Controls>()
    }

    /// A finger does something, sent the way the windowing system does.
    fn touch(app: &mut App, id: u64, phase: TouchPhase, position: Vec2) {
        let window = app
            .world_mut()
            .query_filtered::<Entity, With<Window>>()
            .single(app.world())
            .unwrap();
        app.world_mut().write_message(TouchInput {
            phase,
            position,
            window,
            force: None,
            id,
        });
        app.update();
    }

    /// Presses a key without the frame's clearing getting in the way.
    fn key(app: &mut App, code: KeyCode, down: bool) {
        use bevy::input::{ButtonState, keyboard::KeyboardInput};
        let window = Entity::PLACEHOLDER;
        app.world_mut().write_message(KeyboardInput {
            key_code: code,
            logical_key: bevy::input::keyboard::Key::Unidentified(
                bevy::input::keyboard::NativeKey::Unidentified,
            ),
            state: if down {
                ButtonState::Pressed
            } else {
                ButtonState::Released
            },
            text: None,
            repeat: false,
            window,
        });
        app.update();
    }

    /// Presses or lets go of a gamepad button, the way the gamepad library does.
    fn pad_button(app: &mut App, pad: Entity, button: GamepadButton, value: f32) {
        use bevy::input::gamepad::{RawGamepadButtonChangedEvent, RawGamepadEvent};
        let change = RawGamepadButtonChangedEvent::new(pad, button, value);
        app.world_mut()
            .write_message(RawGamepadEvent::Button(change));
        app.update();
    }

    #[test]
    fn controls_follow_the_last_device() {
        let (mut app, _) = app(InputSource::KeyboardMouse);
        assert_eq!(controls(&app), Controls::Keyboard);
        touch(&mut app, 1, TouchPhase::Started, ELSEWHERE);
        assert_eq!(controls(&app), Controls::Touch);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        assert_eq!(controls(&app), Controls::Touch, "the mouse says nothing");
        let pad = app.world_mut().spawn(Gamepad::default()).id();
        pad_button(&mut app, pad, GamepadButton::South, 1.0);
        assert_eq!(controls(&app), Controls::Gamepad);
        app.world_mut().despawn(pad);
        key(&mut app, KeyCode::KeyW, true);
        assert_eq!(controls(&app), Controls::Keyboard);
    }

    #[test]
    fn touch_screens_start_with_touch() {
        let (mut app, _) = app(InputSource::MotionSensor);
        app.world_mut().resource_mut::<MotionReading>().touch_screen = true;
        app.update();
        assert_eq!(controls(&app), Controls::Touch);
        // Only at the start: a keyboard on a phone still takes over.
        key(&mut app, KeyCode::KeyW, true);
        app.update();
        assert_eq!(controls(&app), Controls::Keyboard);
    }

    #[test]
    fn space_and_f_are_pressed_once() {
        for (code, pressed) in [
            (KeyCode::Space, (true, false)),
            (KeyCode::KeyF, (false, true)),
        ] {
            let (mut app, player) = app(InputSource::KeyboardMouse);
            key(&mut app, code, true);
            assert_eq!(input(&app, player), pressed);
            app.update();
            assert_eq!(input(&app, player), (false, false), "still held");
        }
    }

    #[test]
    fn south_and_west_on_the_right_pad() {
        let (mut app, _) = app(InputSource::KeyboardMouse);
        let [mine, other] = [(); 2].map(|_| app.world_mut().spawn(Gamepad::default()).id());
        let me = app
            .world_mut()
            .spawn((Player { index: 1 }, InputSource::Gamepad(mine)))
            .id();
        pad_button(&mut app, other, GamepadButton::South, 1.0);
        assert_eq!(input(&app, me), (false, false));
        pad_button(&mut app, mine, GamepadButton::South, 1.0);
        assert_eq!(input(&app, me), (true, false));
        // Someone else's keys and touches aren't theirs either.
        key(&mut app, KeyCode::Space, true);
        assert_eq!(input(&app, me), (false, false));
        pad_button(&mut app, mine, GamepadButton::West, 1.0);
        assert_eq!(input(&app, me), (false, true));
    }

    #[test]
    fn a_second_finger_can_press() {
        for source in [InputSource::KeyboardMouse, InputSource::MotionSensor] {
            let (mut app, player) = app(source);
            touch(&mut app, 1, TouchPhase::Started, ELSEWHERE);
            assert_eq!(input(&app, player), (false, false));
            touch(&mut app, 2, TouchPhase::Started, HOP);
            assert_eq!(input(&app, player), (true, false));
            touch(&mut app, 3, TouchPhase::Started, SPEND);
            assert_eq!(input(&app, player), (false, true));
        }
    }

    #[test]
    fn a_hidden_button_cannot_be_pressed() {
        let (mut app, player) = app(InputSource::KeyboardMouse);
        app.insert_resource(ActionZones::default());
        touch(&mut app, 1, TouchPhase::Started, HOP);
        assert_eq!(input(&app, player), (false, false));
    }
}
