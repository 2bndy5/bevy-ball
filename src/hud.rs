//! The heads-up display while playing "original": level title, clock and coins along the top,
//! and the results panel when an attempt ends.
//!
//! Bevy UI is made of entities too: a [`Node`] is a box laid out with flexbox rules, [`Text`]
//! draws text, and children nest inside their parent's box. A marker component
//! ([`HudField`]) lets a system find the pieces it updates.
use bevy::prelude::*;
use bevy::ui_widgets::observe;

use crate::{
    minigames::original::{
        FailReason, LevelTitle, NextLevel, OriginalPhase, Outcome, RetryLevel, Run,
    },
    state::MiniGame,
};

/// Seconds shown with one decimal, rounded *down* so "0.0" only shows when time is really up.
pub fn format_time(seconds: f32) -> String {
    let tenths = (seconds.max(0.0) * 10.0).floor() / 10.0;
    format!("{tenths:.1}")
}

/// Which piece of the HUD a text is, so one system can update them all.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
enum HudField {
    Title,
    Clock,
    Coins,
}

/// Below this many seconds the clock turns red.
const HURRY_SECONDS: f32 = 10.0;

const TEXT: Color = Color::srgb(0.95, 0.95, 0.95);
const HURRY: Color = Color::srgb(1.0, 0.35, 0.3);
const OPEN: Color = Color::srgb(0.4, 1.0, 0.55);

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(MiniGame::Original), spawn_hud)
            .add_systems(Update, update_hud.run_if(in_state(MiniGame::Original)))
            .add_systems(OnEnter(OriginalPhase::Results), spawn_results);
    }
}

fn label(text: String, size: f32) -> impl Bundle {
    (
        Text::new(text),
        TextFont {
            font_size: size.into(),
            ..default()
        },
        TextColor(TEXT),
        // A dark outline-ish shadow keeps text readable over the bright floor.
        TextShadow::default(),
    )
}

fn spawn_hud(mut commands: Commands) {
    commands.spawn((
        Name::new("HUD"),
        // Removed automatically when "original" stops being played.
        DespawnOnExit(MiniGame::Original),
        Node {
            width: percent(100),
            padding: UiRect::all(px(16)),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Start,
            ..default()
        },
        children![
            (HudField::Title, label(String::new(), 28.0)),
            (HudField::Clock, label(String::new(), 40.0)),
            (HudField::Coins, label(String::new(), 28.0)),
        ],
    ));
}

fn update_hud(
    run: Option<Res<Run>>,
    title: Option<Res<LevelTitle>>,
    mut fields: Query<(&HudField, &mut Text, &mut TextColor)>,
) {
    for (field, mut text, mut color) in &mut fields {
        match field {
            HudField::Title => {
                if let Some(title) = title.as_ref().filter(|t| t.is_changed()) {
                    text.0.clone_from(&title.0);
                }
            }
            HudField::Clock => {
                let Some(run) = &run else { continue };
                text.0 = format_time(run.0.time_left);
                color.0 = if run.0.time_left < HURRY_SECONDS {
                    HURRY
                } else {
                    TEXT
                };
            }
            HudField::Coins => {
                let Some(run) = &run else { continue };
                let run = &run.0;
                text.0 = if run.goal_unlocked() {
                    format!("Coins {}  ·  Goal open!", run.coins)
                } else {
                    format!("Coins {} / {}", run.coins, run.coins_required)
                };
                color.0 = if run.goal_unlocked() { OPEN } else { TEXT };
            }
        }
    }
}

/// A clickable button that triggers `event` (the same thing its keyboard shortcut does).
fn button(text: &str, event: impl Event<Trigger<'static>: Default> + Copy) -> impl Bundle {
    (
        Node {
            padding: UiRect::axes(px(24), px(12)),
            border_radius: BorderRadius::all(px(8)),
            ..default()
        },
        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.15)),
        children![label(text.to_string(), 26.0)],
        // `observe` adds an *entity* observer: it runs only when this button is clicked.
        // (A bare `Observer` component here would instead turn the button itself into a global
        // observer of every click.)
        observe(move |_: On<PointerClick>, mut commands: Commands| {
            commands.trigger(event);
        }),
    )
}

fn spawn_results(run: Option<Res<Run>>, mut commands: Commands) {
    let Some(outcome) = run.as_ref().and_then(|run| run.0.outcome().copied()) else {
        return;
    };
    let (heading, detail) = match outcome {
        Outcome::Won { time_left, coins } => (
            "Goal!".to_string(),
            format!(
                "{} seconds to spare  ·  {coins} coins",
                format_time(time_left)
            ),
        ),
        Outcome::Failed(FailReason::TimeUp) => ("Time up".to_string(), String::new()),
        Outcome::Failed(FailReason::Fell) => ("Fell off!".to_string(), String::new()),
    };
    let won = matches!(outcome, Outcome::Won { .. });

    let panel = commands
        .spawn((
            Name::new("Results"),
            DespawnOnExit(OriginalPhase::Results),
            Node {
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: px(16),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)),
        ))
        .id();
    commands.entity(panel).with_children(|panel| {
        panel.spawn(label(heading, 64.0));
        if !detail.is_empty() {
            panel.spawn(label(detail, 28.0));
        }
        panel
            .spawn(Node {
                column_gap: px(16),
                ..default()
            })
            .with_children(|buttons| {
                if won {
                    buttons.spawn(button("Next  (Enter)", NextLevel));
                    buttons.spawn(button("Retry  (R)", RetryLevel));
                } else {
                    buttons.spawn(button("Retry  (Enter / R)", RetryLevel));
                }
            });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fake click on `target`, as the picking backend would send it.
    fn click(target: Entity) -> PointerClick {
        use bevy::camera::NormalizedRenderTarget;
        use bevy::picking::backend::HitData;
        use bevy::picking::pointer::{Location, PointerButton, PointerId};
        let location = Location {
            target: NormalizedRenderTarget::None {
                width: 1,
                height: 1,
            },
            position: Vec2::ZERO,
        };
        PointerClick {
            entity: target,
            pointer: Pointer::new(PointerId::Mouse, location),
            button: PointerButton::Primary,
            hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
            duration: std::time::Duration::ZERO,
            count: 1,
        }
    }

    #[derive(Resource, Default)]
    struct Retries(u32);

    #[test]
    fn clicking_a_button_triggers_its_event() {
        let mut world = World::new();
        world.init_resource::<Retries>();
        world.add_observer(|_: On<RetryLevel>, mut retries: ResMut<Retries>| retries.0 += 1);
        let retry = world.spawn(button("Retry", RetryLevel)).id();
        let other = world.spawn(Node::default()).id();

        // A click elsewhere must not retry...
        world.trigger(click(other));
        world.flush();
        assert_eq!(
            world.resource::<Retries>().0,
            0,
            "a click elsewhere retried"
        );

        // ...but clicking the button must.
        world.trigger(click(retry));
        world.flush();
        assert_eq!(
            world.resource::<Retries>().0,
            1,
            "clicking Retry did not retry"
        );
    }

    #[test]
    fn time_format() {
        assert_eq!(format_time(9.94), "9.9");
        assert_eq!(format_time(65.0), "65.0");
        assert_eq!(format_time(-0.2), "0.0");
    }
}
