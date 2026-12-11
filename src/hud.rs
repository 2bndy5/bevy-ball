//! The heads-up display while playing "original": level title, clock and coins along the top,
//! and the results panel when an attempt ends.
//!
//! Bevy UI is made of entities too: a [`Node`] is a box laid out with flexbox rules, [`Text`]
//! draws text, and children nest inside their parent's box. A marker component
//! ([`HudField`]) lets a system find the pieces it updates.
use bevy::prelude::*;

use crate::{
    menu::BackToMenu,
    minigames::original::{
        FailReason, LevelTitle, NextLevel, OriginalPhase, Outcome, RetryLevel, Run,
    },
    state::MiniGame,
    ui::{DefaultFocus, TEXT, button, label},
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
            (HudField::Title, label("", 28.0)),
            (HudField::Clock, label("", 40.0)),
            (HudField::Coins, label("", 28.0)),
        ],
    ));
}

/// Empties a text, without marking it changed (and re-laid-out) every frame when already empty.
fn clear(text: &mut Mut<Text>) {
    if !text.0.is_empty() {
        text.0.clear();
    }
}

fn update_hud(
    run: Option<Res<Run>>,
    title: Option<Res<LevelTitle>>,
    mut fields: Query<(&HudField, &mut Text, &mut TextColor)>,
) {
    for (field, mut text, mut color) in &mut fields {
        match field {
            HudField::Title => match &title {
                Some(title) if title.is_changed() => text.0.clone_from(&title.0),
                Some(_) => {}
                None => clear(&mut text),
            },
            HudField::Clock => {
                // Between attempts (after Retry/Next, before the level is ready) show nothing
                // rather than the last attempt's numbers.
                let Some(run) = &run else {
                    clear(&mut text);
                    continue;
                };
                text.0 = format_time(run.0.time_left);
                color.0 = if run.0.time_left < HURRY_SECONDS {
                    HURRY
                } else {
                    TEXT
                };
            }
            HudField::Coins => {
                let Some(run) = &run else {
                    clear(&mut text);
                    continue;
                };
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
                // Focus starts on Next after a win, Retry after a loss, so Enter / gamepad
                // South does the obvious thing.
                if won {
                    buttons.spawn((button("Next  (Enter)", NextLevel), DefaultFocus));
                    buttons.spawn(button("Retry  (R)", RetryLevel));
                } else {
                    buttons.spawn((button("Retry  (Enter / R)", RetryLevel), DefaultFocus));
                }
                buttons.spawn(button("Menu  (Esc)", BackToMenu));
            });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hud_clears_without_a_run() {
        let mut world = World::new();
        let clock = world.spawn((HudField::Clock, label("12.3", 40.0))).id();
        let coins = world
            .spawn((HudField::Coins, label("Coins 1 / 2", 28.0)))
            .id();
        let title = world
            .spawn((HudField::Title, label("Old level", 28.0)))
            .id();
        world.run_system_cached(update_hud).unwrap();
        for field in [clock, coins, title] {
            assert_eq!(world.get::<Text>(field).unwrap().0, "");
        }
    }

    #[test]
    fn time_format() {
        assert_eq!(format_time(9.94), "9.9");
        assert_eq!(format_time(65.0), "65.0");
        assert_eq!(format_time(-0.2), "0.0");
    }
}
