//! Shared UI pieces: text labels, buttons, and moving between buttons with a keyboard or gamepad.
//!
//! **Buttons.** [`button`] builds a Bevy [`Button`] widget (from `bevy::ui_widgets`). The widget
//! sends an [`Activate`] event when it's clicked or tapped, or when Enter/Space is pressed
//! while it has focus. Each of our buttons observes its own `Activate` and triggers the event
//! it was built with, so screens just say "this button means `RetryLevel`".
//!
//! **Focus.** Bevy's [`InputFocus`] resource remembers which entity has keyboard/gamepad focus.
//! [`AutoDirectionalNavigation`] on each button lets [`AutoDirectionalNavigator`] work out which
//! button is "up" or "left" of the focused one from where they are on screen, so screens don't
//! have to wire neighbours by hand. [`UiPlugin`] maps arrows, the D-pad and the left stick to
//! that navigator, gamepad South to `Activate`, and keeps *something* focused ([`keep_focus`]).
use bevy::{
    input_focus::{
        FocusCause, InputFocus, InputFocusPlugin, InputFocusVisible,
        directional_navigation::DirectionalNavigationPlugin, tab_navigation::TabIndex,
    },
    math::CompassOctant,
    prelude::*,
    ui::auto_directional_navigation::{AutoDirectionalNavigation, AutoDirectionalNavigator},
    ui_widgets::{Activate, Button, TextInput, observe},
};

/// Text colour used across the UI.
pub const TEXT: Color = Color::srgb(0.95, 0.95, 0.95);
const BUTTON_IDLE: Color = Color::srgba(1.0, 1.0, 1.0, 0.15);
const BUTTON_FOCUSED: Color = Color::srgba(1.0, 1.0, 1.0, 0.4);

/// Something keyboard/gamepad focus can land on (buttons, and text boxes).
#[derive(Component, Debug, Default)]
pub struct Focusable;

/// Put this on the button that should have focus when a screen opens (e.g. "Next").
#[derive(Component, Debug, Default)]
pub struct DefaultFocus;

/// Text in the UI's style.
pub fn label(text: impl Into<String>, size: f32) -> impl Bundle {
    coloured_label(text, size, TEXT)
}

/// [`label`] in another colour. (A bundle can't hold two `TextColor`s, so adding one next to a
/// `label` would panic.)
pub fn coloured_label(text: impl Into<String>, size: f32, colour: Color) -> impl Bundle {
    (
        Text::new(text),
        TextFont {
            font_size: size.into(),
            ..default()
        },
        TextColor(colour),
        // A dark shadow keeps text readable over the bright floor.
        TextShadow::default(),
    )
}

/// Stars as text, e.g. `[*][*][ ]`. (ASCII only: Bevy's built-in font has no star glyphs.)
pub fn stars_text(stars: [bool; 3]) -> String {
    stars
        .iter()
        .map(|&earned| if earned { "[*]" } else { "[ ]" })
        .collect()
}

/// A button that triggers `event` when activated (click, tap, Enter, or gamepad South).
pub fn button(
    text: impl Into<String>,
    event: impl Event<Trigger<'static>: Default> + Copy,
) -> impl Bundle {
    button_with(label(text, 26.0), event)
}

/// [`button`] with a label of your own (e.g. one with a marker, to change its text later).
pub fn button_with(
    label: impl Bundle,
    event: impl Event<Trigger<'static>: Default> + Copy,
) -> impl Bundle {
    (
        Focusable,
        // Bevy only lets a click focus entities with a `TabIndex`; without one, a click clears
        // focus instead. (We don't use Tab navigation; the index is just that marker.)
        TabIndex(0),
        AutoDirectionalNavigation::default(),
        tap_button_with(label, event),
    )
}

/// A button for touch screens and mice only: keyboard and gamepad focus never land on it.
///
/// The in-game HUD uses these. If they could be focused, [`keep_focus`] would focus one during
/// play, and gamepad South (or Enter) would press it by accident.
pub fn tap_button(
    text: impl Into<String>,
    event: impl Event<Trigger<'static>: Default> + Copy,
) -> impl Bundle {
    tap_button_with(label(text, 26.0), event)
}

fn tap_button_with(
    label: impl Bundle,
    event: impl Event<Trigger<'static>: Default> + Copy,
) -> impl Bundle {
    (
        Button,
        Node {
            padding: UiRect::axes(px(24), px(12)),
            border_radius: BorderRadius::all(px(8)),
            justify_content: JustifyContent::Center,
            ..default()
        },
        BackgroundColor(BUTTON_IDLE),
        children![label],
        // `observe` adds an *entity* observer: it runs only when this button is activated.
        // (A bare `Observer` component here would instead turn the button itself into a global
        // observer of every activation.)
        observe(move |_: On<Activate>, mut commands: Commands| {
            commands.trigger(event);
        }),
    )
}

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        // `DefaultPlugins` already has input focus; headless tests don't, so add it if missing.
        if !app.is_plugin_added::<InputFocusPlugin>() {
            app.add_plugins(InputFocusPlugin);
        }
        app.add_plugins(DirectionalNavigationPlugin).add_systems(
            Update,
            (
                (keep_focus, navigate, activate_with_gamepad, show_focus).chain(),
                fit_ui_to_window,
            ),
        );
    }
}

/// The screens are laid out for a 1280×720 window. On anything smaller (a short desktop
/// window, a phone held sideways) everything shrinks by this much so it still fits.
///
/// Never below half size: smaller text stops being readable, so lists clip instead.
pub fn ui_scale_for(width: f32, height: f32) -> f32 {
    (height / 720.0).min(width / 1280.0).clamp(0.5, 1.0)
}

/// Sets Bevy's [`UiScale`] (a multiplier on every `px` size in the UI) from the window size.
fn fit_ui_to_window(
    windows: Query<&Window, (With<bevy::window::PrimaryWindow>, Changed<Window>)>,
    scale: Option<ResMut<UiScale>>,
) {
    // Headless tests have no UI rendering plugin, hence no `UiScale` either.
    let Some(mut scale) = scale else {
        return;
    };
    // `Changed`: only when the window was resized (or changed some other way), not every
    // frame.
    for window in &windows {
        let fit = ui_scale_for(window.width(), window.height());
        if scale.0 != fit {
            scale.0 = fit;
        }
    }
}

/// Keeps focus on something focusable: on a new screen, or when the focused entity goes away,
/// focus moves to the [`DefaultFocus`] button, else any focusable one (the lowest entity id,
/// which is *not* spawn order: Bevy reuses entity ids).
pub fn keep_focus(
    mut focus: ResMut<InputFocus>,
    focusables: Query<(Entity, Has<DefaultFocus>), With<Focusable>>,
) {
    if focus
        .get()
        .is_some_and(|entity| focusables.contains(entity))
    {
        return;
    }
    let pick = focusables
        .iter()
        .find(|(_, default)| *default)
        .or_else(|| focusables.iter().min_by_key(|(entity, _)| *entity))
        .map(|(entity, _)| entity);
    match pick {
        Some(entity) => focus.set(entity, FocusCause::Navigated),
        None if focus.get().is_some() => focus.clear(),
        None => {}
    }
}

/// Arrows, D-pad and left stick move focus to the nearest button in that direction.
fn navigate(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    gamepads: Query<&Gamepad>,
    text_inputs: Query<(), With<TextInput>>,
    mut navigator: AutoDirectionalNavigator,
    mut visible: ResMut<InputFocusVisible>,
    mut stick_was: Local<Option<CompassOctant>>,
) {
    // In a text box, Left/Right move the text cursor, not focus.
    // (The navigator holds the focus resource mutably, so read it through the navigator.)
    let typing = navigator
        .manual_directional_navigation
        .focus
        .get()
        .is_some_and(|entity| text_inputs.contains(entity));
    let key = |code: KeyCode| {
        let sideways = matches!(code, KeyCode::ArrowLeft | KeyCode::ArrowRight);
        !(typing && sideways) && keys.as_ref().is_some_and(|keys| keys.just_pressed(code))
    };
    let pad = |button: GamepadButton| gamepads.iter().any(|pad| pad.just_pressed(button));
    // The stick counts once each time it's pushed past halfway, not every frame it's held.
    let stick = gamepads
        .iter()
        .map(|pad| pad.left_stick())
        .find(|stick| stick.length() > 0.5)
        .map(|stick| {
            if stick.x.abs() > stick.y.abs() {
                if stick.x > 0.0 {
                    CompassOctant::East
                } else {
                    CompassOctant::West
                }
            } else if stick.y > 0.0 {
                CompassOctant::North
            } else {
                CompassOctant::South
            }
        });
    let stick_pushed = stick.filter(|_| *stick_was != stick);
    *stick_was = stick;

    let direction = if key(KeyCode::ArrowUp) || pad(GamepadButton::DPadUp) {
        Some(CompassOctant::North)
    } else if key(KeyCode::ArrowDown) || pad(GamepadButton::DPadDown) {
        Some(CompassOctant::South)
    } else if key(KeyCode::ArrowLeft) || pad(GamepadButton::DPadLeft) {
        Some(CompassOctant::West)
    } else if key(KeyCode::ArrowRight) || pad(GamepadButton::DPadRight) {
        Some(CompassOctant::East)
    } else {
        stick_pushed
    };
    if let Some(direction) = direction {
        // No neighbour that way is fine: focus just stays put.
        let _ = navigator.navigate(direction);
        visible.0 = true;
    }
}

/// Gamepad South presses the focused button. (Enter/Space are handled by Bevy's `Button`.)
fn activate_with_gamepad(
    gamepads: Query<&Gamepad>,
    focus: Res<InputFocus>,
    buttons: Query<(), With<Button>>,
    mut commands: Commands,
) {
    if gamepads
        .iter()
        .any(|pad| pad.just_pressed(GamepadButton::South))
        && let Some(entity) = focus.get().filter(|&entity| buttons.contains(entity))
    {
        commands.trigger(Activate { entity });
    }
}

/// Lights up the focused button.
fn show_focus(
    focus: Res<InputFocus>,
    mut buttons: Query<(Entity, &mut BackgroundColor), With<Button>>,
) {
    for (entity, mut colour) in &mut buttons {
        let wanted = if focus.get() == Some(entity) {
            BUTTON_FOCUSED
        } else {
            BUTTON_IDLE
        };
        colour.set_if_neq(BackgroundColor(wanted));
    }
}

#[cfg(test)]
mod tests {
    use bevy::input_focus::InputFocus;

    use super::*;

    #[derive(Event, Clone, Copy, Default)]
    struct Pressed;

    #[derive(Resource, Default)]
    struct Presses(u32);

    fn world() -> World {
        let mut world = World::new();
        world.init_resource::<InputFocus>();
        world.init_resource::<Presses>();
        world.add_observer(|_: On<Pressed>, mut presses: ResMut<Presses>| presses.0 += 1);
        world
    }

    #[test]
    fn screen_entry_focuses_a_button() {
        let mut world = world();
        let first = world.spawn(button("First", Pressed)).id();
        let second = world.spawn(button("Second", Pressed)).id();
        world.run_system_cached(keep_focus).unwrap();
        let focused = world.resource::<InputFocus>().get();
        assert!(focused == Some(first) || focused == Some(second));

        // The focused button goes away (a deleted profile, a closed panel)...
        world.despawn(focused.unwrap());
        world.run_system_cached(keep_focus).unwrap();
        // ...so focus moves to the one that's left.
        let other = if focused == Some(first) {
            second
        } else {
            first
        };
        assert_eq!(world.resource::<InputFocus>().get(), Some(other));
    }

    #[test]
    fn ui_scale_fits_the_window() {
        assert_eq!(ui_scale_for(1280.0, 720.0), 1.0);
        assert_eq!(ui_scale_for(1920.0, 1080.0), 1.0);
        assert!((ui_scale_for(1280.0, 400.0) - 400.0 / 720.0).abs() < 1e-6);
        assert_eq!(ui_scale_for(800.0, 360.0), 0.5);
        // Smaller than that still gets half size: below it, text stops being readable.
        assert_eq!(ui_scale_for(640.0, 300.0), 0.5);
    }

    #[test]
    fn tap_buttons_never_take_focus() {
        let mut world = world();
        let tap = world.spawn(tap_button("Menu", Pressed)).id();
        let normal = world.spawn(button("Retry", Pressed)).id();
        world.run_system_cached(keep_focus).unwrap();
        assert_eq!(world.resource::<InputFocus>().get(), Some(normal));
        world.despawn(normal);
        world.run_system_cached(keep_focus).unwrap();
        assert_ne!(world.resource::<InputFocus>().get(), Some(tap));
    }

    #[test]
    fn default_focus_wins() {
        let mut world = world();
        world.spawn(button("Retry", Pressed));
        let next = world.spawn((button("Next", Pressed), DefaultFocus)).id();
        world.spawn(button("Menu", Pressed));
        world.run_system_cached(keep_focus).unwrap();
        assert_eq!(world.resource::<InputFocus>().get(), Some(next));
    }

    #[derive(Event, Clone, Copy, Default)]
    struct OtherPressed;

    #[test]
    fn activating_a_button_triggers_only_its_event() {
        let mut world = world();
        world.add_observer(|_: On<OtherPressed>| panic!("the other button fired"));
        let pressed = world.spawn(button("Retry", Pressed)).id();
        world.spawn(button("Other", OtherPressed));
        world.trigger(Activate { entity: pressed });
        world.flush();
        assert_eq!(world.resource::<Presses>().0, 1);
    }
}
