//! What the screen shows about hopping and pickups: buttons for touch screens, and for everyone
//! else a line that says which key does what.
//!
//! The mini-games say what there is to show, in [`ActionStatus`]; this module knows nothing else
//! about them. It tells [`crate::actions`] where the buttons are, in [`ActionZones`].
use bevy::{prelude::*, window::PrimaryWindow};

use crate::{
    actions::{ActionZones, Controls},
    icons,
    level::PickupKind,
    state::AppState,
    ui::{TEXT, label},
};

/// A button's size, and how far it is from the window's edges, which phones use for gestures of
/// their own. On a phone the UI is drawn at half this size (see [`crate::ui::ui_scale_for`]).
const SIZE: f32 = 152.0;
const MARGIN: f32 = 56.0;
/// For things that can't be used now.
const DIM: Color = Color::srgba(0.95, 0.95, 0.95, 0.35);

/// What the player can do right now. The mini-game being played keeps this up to date.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct ActionStatus {
    /// `None` while there's no hopping at all, such as between attempts.
    pub hop: Option<HopStatus>,
    /// What the ball holds. `None` if this game has no pickups; `Some(None)` is empty hands.
    pub held: Option<Option<PickupKind>>,
    /// Seconds left of the effect the ball is under.
    pub effect: Option<f32>,
    /// What the current player plays with, if the mini-game knows. Otherwise it's whatever was
    /// used last.
    pub controls: Option<Controls>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct HopStatus {
    /// How many hops are left. `None`: as many as you like.
    pub left: Option<u32>,
}

/// The on-screen buttons.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionButton {
    Hop,
    Spend,
}

/// The texts on a button: a big icon, and a small line under it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Icon(ActionButton),
    Note(ActionButton),
}

/// The line that says which keys to press.
#[derive(Component)]
struct HintLine;

pub struct ActionHudPlugin;

impl Plugin for ActionHudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ActionStatus>()
            .init_resource::<ActionZones>()
            .init_resource::<Controls>()
            .add_systems(OnEnter(AppState::Playing), spawn)
            .add_systems(OnExit(AppState::Playing), forget)
            .add_systems(
                Update,
                (show_buttons, show_texts, show_hint).run_if(in_state(AppState::Playing)),
            );
    }
}

fn spawn(mut commands: Commands) {
    for button in [ActionButton::Hop, ActionButton::Spend] {
        // Hop is under the right thumb.
        let (left, right) = match button {
            ActionButton::Hop => (auto(), px(MARGIN)),
            ActionButton::Spend => (px(MARGIN), auto()),
        };
        // It only looks like a button: see `actions` for why.
        commands.spawn((
            Name::new("Action button"),
            button,
            DespawnOnExit(AppState::Playing),
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                left,
                right,
                bottom: px(MARGIN),
                width: px(SIZE),
                height: px(SIZE),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(px(4)),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BorderColor::all(DIM),
            BackgroundColor(Color::srgba(0.05, 0.08, 0.15, 0.4)),
            children![
                (Part::Icon(button), label("", 64.0)),
                (Part::Note(button), label("", 28.0)),
            ],
        ));
    }
    commands.spawn((
        Name::new("Action hint"),
        DespawnOnExit(AppState::Playing),
        Node {
            position_type: PositionType::Absolute,
            top: percent(92),
            left: px(0),
            right: px(0),
            justify_content: JustifyContent::Center,
            ..default()
        },
        children![(HintLine, label("", 24.0))],
    ));
}

fn forget(mut status: ResMut<ActionStatus>, mut zones: ResMut<ActionZones>) {
    *status = default();
    *zones = default();
}

/// Shows the buttons to players who touch the screen, and notes where they are.
fn show_buttons(
    controls: Res<Controls>,
    status: Res<ActionStatus>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut buttons: Query<(
        &ActionButton,
        &mut Visibility,
        &ComputedNode,
        &UiGlobalTransform,
    )>,
    mut zones: ResMut<ActionZones>,
) {
    let touch = status.controls.unwrap_or(*controls) == Controls::Touch;
    let mut now = ActionZones::default();
    for (button, mut visibility, node, place) in &mut buttons {
        let (show, zone) = match button {
            ActionButton::Hop => (touch && status.hop.is_some(), &mut now.hop),
            ActionButton::Spend => (touch && status.held.is_some(), &mut now.spend),
        };
        visibility.set_if_neq(if show {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if let Some(window) = windows.iter().next().filter(|_| show) {
            // UI layout is in physical pixels; the cursor and touches are in logical ones.
            let scale = window.scale_factor();
            *zone = Some(Rect::from_center_size(
                place.translation / scale,
                node.size() / scale,
            ));
        }
    }
    zones.set_if_neq(now);
}

fn icon(kind: PickupKind) -> char {
    match kind {
        PickupKind::DoubleHop => icons::DOUBLE_HOP,
        PickupKind::Boost => icons::BOOST,
    }
}

/// "7 s", rounded up so that it never says 0 while there's some left.
fn seconds(left: f32) -> String {
    format!("{} s", left.ceil())
}

fn show_texts(status: Res<ActionStatus>, mut texts: Query<(&Part, &mut Text, &mut TextColor)>) {
    if !status.is_changed() {
        return;
    }
    let hops = status.hop.and_then(|hop| hop.left);
    for (part, mut text, mut colour) in &mut texts {
        let (new, usable) = match part {
            Part::Icon(ActionButton::Hop) => (icons::HOP.to_string(), hops != Some(0)),
            Part::Note(ActionButton::Hop) => (
                hops.map(|left| left.to_string()).unwrap_or_default(),
                hops != Some(0),
            ),
            // Dim while another effect has to end first.
            Part::Icon(ActionButton::Spend) => (
                status
                    .held
                    .flatten()
                    .map(|kind| icon(kind).to_string())
                    .unwrap_or_default(),
                status.effect.is_none(),
            ),
            Part::Note(ActionButton::Spend) => {
                (status.effect.map(seconds).unwrap_or_default(), true)
            }
        };
        text.set_if_neq(Text(new));
        colour.set_if_neq(TextColor(if usable { TEXT } else { DIM }));
    }
}

fn show_hint(
    controls: Res<Controls>,
    status: Res<ActionStatus>,
    mut lines: Query<&mut Text, With<HintLine>>,
) {
    if controls.is_changed() || status.is_changed() {
        for mut line in &mut lines {
            line.set_if_neq(Text(hint(status.controls.unwrap_or(*controls), &status)));
        }
    }
}

/// The line of keys. Empty with [`Controls::Touch`]: the buttons say it all.
pub fn hint(controls: Controls, status: &ActionStatus) -> String {
    let (hop_key, spend_key) = match controls {
        Controls::Keyboard => ("Space", "F"),
        Controls::Gamepad => ("A", "X"),
        Controls::Touch => return String::new(),
    };
    let mut parts = Vec::new();
    match status.hop {
        Some(HopStatus { left: None }) => parts.push(format!("{hop_key}: hop")),
        Some(HopStatus { left: Some(0) }) => parts.push("No hops left".into()),
        Some(HopStatus { left: Some(left) }) => {
            parts.push(format!("{hop_key}: hop ({left} left)"));
        }
        None => {}
    }
    if let Some(kind) = status.held.flatten() {
        parts.push(format!("{spend_key}: {}", icon(kind)));
    }
    parts.extend(status.effect.map(seconds));
    parts.join("    ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icons::BOOST;

    #[test]
    fn hints_name_the_right_button() {
        let original = |held, effect| ActionStatus {
            hop: Some(HopStatus { left: None }),
            held: Some(held),
            effect,
            ..default()
        };
        let boost = Some(PickupKind::Boost);
        let hint_for = |controls, status| hint(controls, &status);
        use Controls::{Gamepad, Keyboard, Touch};
        assert_eq!(hint_for(Keyboard, original(None, None)), "Space: hop");
        assert_eq!(
            hint_for(Keyboard, original(boost, None)),
            format!("Space: hop    F: {BOOST}")
        );
        assert_eq!(
            hint_for(Gamepad, original(boost, None)),
            format!("A: hop    X: {BOOST}")
        );
        assert_eq!(
            hint_for(Keyboard, original(None, Some(6.4))),
            "Space: hop    7 s"
        );
        assert_eq!(hint_for(Touch, original(boost, Some(6.4))), "");

        let putt = |left| ActionStatus {
            hop: Some(HopStatus { left: Some(left) }),
            ..default()
        };
        assert_eq!(hint_for(Keyboard, putt(2)), "Space: hop (2 left)");
        assert_eq!(hint_for(Gamepad, putt(1)), "A: hop (1 left)");
        assert_eq!(hint_for(Keyboard, putt(0)), "No hops left");
        assert_eq!(hint_for(Keyboard, ActionStatus::default()), "");
    }
}
