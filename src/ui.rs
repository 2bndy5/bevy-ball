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
    ui::{
        Pressed,
        auto_directional_navigation::{AutoDirectionalNavigation, AutoDirectionalNavigator},
    },
    ui_widgets::{Activate, Button, ScrollArea, ScrollIntoView, TextInput, observe},
};

use crate::{icons, state::AppState};

/// Text colour used across the UI.
pub const TEXT: Color = Color::srgb(0.95, 0.95, 0.95);
const BUTTON_IDLE: Color = Color::srgba(1.0, 1.0, 1.0, 0.08);
const BUTTON_FOCUSED: Color = Color::srgba(1.0, 1.0, 1.0, 0.16);

/// What a button does, which sets its colour: green goes forward, red starts again or removes
/// something, blue opens menus and settings. Add it next to a button bundle, e.g.
/// `(button("Next", NextLevel), ButtonRole::Go)`; a button without one stays neutral grey
/// (level tiles and list rows, which are things to pick rather than actions).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonRole {
    Go,
    Redo,
    Menu,
}

/// A button's background: its role's colour, lighter while it has focus.
fn button_colour(role: Option<ButtonRole>, focused: bool) -> Color {
    match (role, focused) {
        (None, false) => BUTTON_IDLE,
        (None, true) => BUTTON_FOCUSED,
        (Some(ButtonRole::Go), false) => Color::srgb(0.16, 0.55, 0.28),
        (Some(ButtonRole::Go), true) => Color::srgb(0.30, 0.78, 0.42),
        (Some(ButtonRole::Redo), false) => Color::srgb(0.62, 0.20, 0.18),
        (Some(ButtonRole::Redo), true) => Color::srgb(0.86, 0.34, 0.30),
        (Some(ButtonRole::Menu), false) => Color::srgb(0.18, 0.34, 0.66),
        (Some(ButtonRole::Menu), true) => Color::srgb(0.32, 0.52, 0.90),
    }
}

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

/// A star icon: filled if earned, else an outline.
pub fn star_mark(earned: bool) -> char {
    if earned {
        icons::STAR
    } else {
        icons::STAR_OUTLINE
    }
}

/// Three star icons.
pub fn stars_text(stars: [bool; 3]) -> String {
    stars.into_iter().map(star_mark).collect()
}

/// A number of stars, e.g. in a total.
pub fn star_total(count: u32) -> String {
    format!("{count}{}", icons::STAR)
}

/// Text with an icon (see [`crate::icons`]) in front.
pub fn with_icon(icon: char, text: &str) -> String {
    format!("{icon} {text}")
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
    button_sized(label, event, button_node())
}

/// A square button with just an icon, for things an icon alone makes clear (e.g. Back).
pub fn icon_button(icon: char, event: impl Event<Trigger<'static>: Default> + Copy) -> impl Bundle {
    button_sized(
        label(icon, 28.0),
        event,
        Node {
            width: px(BUTTON_HEIGHT),
            height: px(BUTTON_HEIGHT),
            padding: UiRect::ZERO,
            flex_shrink: 0.0,
            ..button_node()
        },
    )
}

/// [`button_with`] in a box of your own.
pub fn button_sized(
    label: impl Bundle,
    event: impl Event<Trigger<'static>: Default> + Copy,
    node: Node,
) -> impl Bundle {
    (
        Focusable,
        // Bevy only lets a click focus entities with a `TabIndex`; without one, a click clears
        // focus instead. (We don't use Tab navigation; the index is just that marker.)
        TabIndex(0),
        AutoDirectionalNavigation::default(),
        tap_button_with(label, event, node),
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
    tap_button_with(label(text, 26.0), event, button_node())
}

/// Every button is at least this tall. In the menu on a phone that's 44 pixels, which is about
/// as small as a thumb hits reliably.
pub const BUTTON_HEIGHT: f32 = 54.0;

fn button_node() -> Node {
    Node {
        padding: UiRect::axes(px(24), px(12)),
        min_height: px(BUTTON_HEIGHT),
        border_radius: BorderRadius::all(px(8)),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    }
}

/// For this many more seconds, buttons do nothing. For screens that appear while the player is
/// still pressing things: the button for hopping also presses the focused button.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct PressGuard(pub f32);

/// Starts the [`PressGuard`]. Half a second: long enough for the last press of someone still
/// hopping, and shorter than it takes to read what appeared.
pub fn guard_presses(mut guard: ResMut<PressGuard>) {
    guard.0 = 0.5;
}

fn lower_guard(time: Res<Time>, mut guard: ResMut<PressGuard>) {
    if guard.0 > 0.0 {
        guard.0 -= time.delta_secs();
    }
}

fn tap_button_with(
    label: impl Bundle,
    event: impl Event<Trigger<'static>: Default> + Copy,
    node: Node,
) -> impl Bundle {
    (
        Button,
        node,
        BackgroundColor(BUTTON_IDLE),
        children![label],
        // `observe` adds an *entity* observer: it runs only when this button is activated.
        // (A bare `Observer` component here would instead turn the button itself into a global
        // observer of every activation.)
        observe(
            move |_: On<Activate>, guard: Option<Res<PressGuard>>, mut commands: Commands| {
                if guard.is_none_or(|guard| guard.0 <= 0.0) {
                    commands.trigger(event);
                }
            },
        ),
    )
}

/// A finger that has moved this far (pixels) is scrolling a list, not pressing a button in it.
const DRAG_THRESHOLD: f32 = 8.0;

/// Makes a column scroll when its content is taller than it is: with the mouse wheel (Bevy's
/// [`ScrollArea`] does that), by dragging it, and to keep the focused button in view.
pub fn scroll_column(row_gap: Val) -> impl Bundle {
    (
        ScrollArea,
        Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap,
            // Lets it shrink to the space there is, instead of growing to fit its content.
            min_height: px(0),
            overflow: Overflow::scroll_y(),
            ..default()
        },
        observe(drag_to_scroll),
    )
}

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        // `DefaultPlugins` already has input focus; headless tests don't, so add it if missing.
        if !app.is_plugin_added::<InputFocusPlugin>() {
            app.add_plugins(InputFocusPlugin);
        }
        app.init_resource::<PressGuard>()
            .add_systems(PreUpdate, lower_guard);
        // After layout, when it's known where the focused button is.
        app.add_systems(
            PostUpdate,
            show_focused_row.after(bevy::ui::UiSystems::PostLayout),
        );
        app.add_plugins(DirectionalNavigationPlugin).add_systems(
            Update,
            (
                (keep_focus, navigate, activate_with_gamepad, show_focus).chain(),
                fit_ui_to_window,
            ),
        );
    }
}

/// Moves a [`scroll_column`] along with the finger or mouse dragging it.
///
/// Pointer events *bubble*: one that starts on a button's text goes on to the button, then the
/// list around it. So one observer on the list sees drags that began anywhere inside it.
fn drag_to_scroll(
    mut drag: On<PointerDrag>,
    mut areas: Query<(&ComputedNode, &mut ScrollPosition), With<ScrollArea>>,
    pressed: Query<Entity, (With<Pressed>, With<Button>)>,
    scale: Option<Res<UiScale>>,
    mut commands: Commands,
) {
    let Ok((node, mut position)) = areas.get_mut(drag.entity) else {
        return;
    };
    drag.propagate(false);
    let hidden = (node.content_size().y - node.size().y).max(0.0) * node.inverse_scale_factor;
    // Drags are in window pixels, scrolling in the UI's own (see `fit_ui_to_window`).
    let moved = drag.delta.y / scale.map_or(1.0, |scale| scale.0);
    position.y = (position.y - moved).clamp(0.0, hidden);
    if hidden > 0.0 && drag.distance.length() > DRAG_THRESHOLD {
        // Bevy's `Button` only counts a click if it's still `Pressed` when the finger lifts.
        for button in &pressed {
            commands.entity(button).remove::<Pressed>();
        }
    }
}

/// Scrolls the list around a button into place when focus moves to it with keys or a gamepad,
/// or when a screen opens with it focused (e.g. the level just played).
fn show_focused_row(
    focus: Res<InputFocus>,
    visible: Res<InputFocusVisible>,
    default: Query<(), With<DefaultFocus>>,
    mut commands: Commands,
) {
    if focus.is_changed()
        && let Some(entity) = focus.get()
        && (visible.0 || default.contains(entity))
    {
        commands.trigger(ScrollIntoView { entity });
    }
}

/// The menu is laid out for a window whose shorter side is 480, so on a phone it looks the same
/// size whichever way up it's held.
pub fn menu_scale_for(width: f32, height: f32) -> f32 {
    (width.min(height) / 480.0).clamp(0.5, 1.0)
}

/// The in-game screens are laid out for a 1280×720 window. On anything smaller (a short desktop
/// window, a phone held sideways) everything shrinks by this much so it still fits.
///
/// Never below half size: smaller text stops being readable, so lists clip instead.
pub fn ui_scale_for(width: f32, height: f32) -> f32 {
    (height / 720.0).min(width / 1280.0).clamp(0.5, 1.0)
}

/// Sets Bevy's [`UiScale`] (a multiplier on every `px` size in the UI) from the window size,
/// and from whether the menu or a game is showing.
fn fit_ui_to_window(
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    state: Option<Res<State<AppState>>>,
    scale: Option<ResMut<UiScale>>,
) {
    // Headless tests have no UI rendering plugin, hence no `UiScale` either.
    let (Some(mut scale), Some(window)) = (scale, windows.iter().next()) else {
        return;
    };
    let playing = state.is_some_and(|state| *state.get() == AppState::Playing);
    let fit = if playing {
        ui_scale_for(window.width(), window.height())
    } else {
        menu_scale_for(window.width(), window.height())
    };
    // Only written when it differs: a change lays the whole UI out again.
    if scale.0 != fit {
        scale.0 = fit;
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

/// Colours every button by its [`ButtonRole`], lighting up the focused one. (Tap buttons are
/// never focused, so they just keep their idle colour.)
fn show_focus(
    focus: Res<InputFocus>,
    mut buttons: Query<(Entity, &mut BackgroundColor, Option<&ButtonRole>), With<Button>>,
) {
    for (entity, mut colour, role) in &mut buttons {
        let wanted = button_colour(role.copied(), focus.get() == Some(entity));
        colour.set_if_neq(BackgroundColor(wanted));
    }
}

#[cfg(test)]
mod tests {
    use bevy::input_focus::InputFocus;

    use super::*;
    use crate::icons::{STAR, STAR_OUTLINE};

    #[derive(Event, Clone, Copy, Default)]
    struct Pressed;

    #[derive(Resource, Default)]
    struct Presses(u32);

    #[test]
    fn stars_are_icons() {
        assert_eq!(
            stars_text([true, false, true]),
            String::from_iter([STAR, STAR_OUTLINE, STAR])
        );
        assert_eq!(star_total(12), format!("12{STAR}"));
        assert_eq!(with_icon(STAR, "Best"), format!("{STAR} Best"));
    }

    #[test]
    fn button_colours_follow_the_role() {
        let channels = |c: Color| {
            let c = c.to_srgba();
            (c.red, c.green, c.blue)
        };
        let (r, g, b) = channels(button_colour(Some(ButtonRole::Go), false));
        assert!(g > r && g > b, "Go is green");
        let (r, g, b) = channels(button_colour(Some(ButtonRole::Redo), false));
        assert!(r > g && r > b, "Redo is red");
        let (r, g, b) = channels(button_colour(Some(ButtonRole::Menu), false));
        assert!(b > r && b > g, "Menu is blue");
        assert_eq!(button_colour(None, false), BUTTON_IDLE);
        // Neutral buttons are see-through white: focus makes them more opaque.
        assert!(button_colour(None, true).alpha() > button_colour(None, false).alpha());
        for role in [ButtonRole::Go, ButtonRole::Redo, ButtonRole::Menu] {
            let (idle, focused) = (
                button_colour(Some(role), false),
                button_colour(Some(role), true),
            );
            assert!(
                focused.luminance() > idle.luminance(),
                "{role:?} lightens on focus"
            );
        }
    }

    #[test]
    fn show_focus_colours_a_role_button() {
        let mut world = world();
        let button = world
            .spawn((Button, ButtonRole::Redo, BackgroundColor(Color::BLACK)))
            .id();
        world.run_system_cached(show_focus).unwrap();
        assert_eq!(
            world.get::<BackgroundColor>(button).unwrap().0,
            button_colour(Some(ButtonRole::Redo), false)
        );
        world
            .resource_mut::<InputFocus>()
            .set(button, FocusCause::Navigated);
        world.run_system_cached(show_focus).unwrap();
        assert_eq!(
            world.get::<BackgroundColor>(button).unwrap().0,
            button_colour(Some(ButtonRole::Redo), true)
        );
    }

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
    fn menu_scale_fits_the_shorter_side() {
        assert_eq!(menu_scale_for(390.0, 844.0), 0.8125);
        assert_eq!(menu_scale_for(844.0, 390.0), 0.8125);
        assert_eq!(menu_scale_for(1280.0, 720.0), 1.0);
        assert_eq!(menu_scale_for(200.0, 400.0), 0.5);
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

    /// A drag of `y` pixels on `entity`.
    fn drag(world: &mut World, entity: Entity, y: f32) {
        use bevy::{
            camera::NormalizedRenderTarget,
            picking::pointer::{Location, PointerId},
        };
        world.trigger(PointerDrag {
            entity,
            pointer: Pointer::new(
                PointerId::Mouse,
                Location {
                    target: NormalizedRenderTarget::None {
                        width: 1,
                        height: 1,
                    },
                    position: Vec2::ZERO,
                },
            ),
            button: PointerButton::Primary,
            distance: Vec2::new(0.0, y),
            delta: Vec2::new(0.0, y),
        });
        world.flush();
    }

    /// A 100 pixel high list with 250 pixels of content, and a pressed button in it.
    fn list(world: &mut World) -> (Entity, Entity) {
        let area = world.spawn(scroll_column(px(0))).id();
        world.entity_mut(area).insert(ComputedNode {
            size: Vec2::new(100.0, 100.0),
            content_size: Vec2::new(100.0, 250.0),
            ..ComputedNode::DEFAULT
        });
        let row = world.spawn((button("Row", Pressed), ChildOf(area))).id();
        world.entity_mut(row).insert(bevy::ui::Pressed);
        world.flush();
        (area, row)
    }

    #[test]
    fn dragging_scrolls_without_pressing() {
        let mut world = world();
        // Drags travel up from the row to the list, then the window: Bevy's search for the next
        // stop only works once `Window` is known, as it always is in the game.
        world.register_component::<Window>();
        let (area, row) = list(&mut world);
        let is_pressed = |world: &World| world.entity(row).contains::<bevy::ui::Pressed>();
        // A finger is never quite still: this is a press.
        drag(&mut world, row, -3.0);
        assert!(is_pressed(&world));
        drag(&mut world, row, -57.0);
        assert_eq!(world.get::<ScrollPosition>(area).unwrap().y, 60.0);
        assert!(!is_pressed(&world));
        // Not past either end.
        drag(&mut world, row, -500.0);
        assert_eq!(world.get::<ScrollPosition>(area).unwrap().y, 150.0);
        drag(&mut world, row, 500.0);
        assert_eq!(world.get::<ScrollPosition>(area).unwrap().y, 0.0);
    }

    #[test]
    fn focus_scrolls_into_view() {
        #[derive(Resource, Default)]
        struct Shown(Vec<Entity>);
        let mut world = world();
        world.init_resource::<Shown>();
        world.insert_resource(InputFocusVisible(true));
        world.add_observer(|show: On<ScrollIntoView>, mut shown: ResMut<Shown>| {
            shown.0.push(show.entity);
        });
        let row = world.spawn(button("Row", Pressed)).id();
        world
            .resource_mut::<InputFocus>()
            .set(row, FocusCause::Navigated);
        world.run_system_cached(show_focused_row).unwrap();
        // Focus hasn't moved: leave the list where the player dragged it.
        world.run_system_cached(show_focused_row).unwrap();
        assert_eq!(world.resource::<Shown>().0, [row]);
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
