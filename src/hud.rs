//! The heads-up display while playing "original": level title, clock and coins along the top,
//! and the results panel when an attempt ends.
//!
//! Bevy UI is made of entities too: a [`Node`] is a box laid out with flexbox rules, [`Text`]
//! draws text, and children nest inside their parent's box. A marker component
//! ([`HudField`]) lets a system find the pieces it updates.
use bevy::prelude::*;

use crate::{
    icons,
    input::{Calibrate, CalibrationCountdown, InputSource, Player, SetLevelNow},
    menu::BackToMenu,
    minigames::original::{
        FailReason, LastWin, LevelTitle, NextLevel, OriginalPhase, Outcome, RetryLevel, Run,
        record_win_once,
    },
    progress::star_count,
    save::Save,
    state::MiniGame,
    ui::{
        ButtonRole, DefaultFocus, PressGuard, TEXT, button, coloured_label, label, star_mark,
        star_total, tap_button, with_icon,
    },
};

/// Seconds shown with one decimal, rounded *down* so "0.0" only shows when time is really up.
pub fn format_time(seconds: f32) -> String {
    let tenths = (seconds.max(0.0) * 10.0).floor() / 10.0;
    format!("{tenths:.1}")
}

/// How long a run took, given the level's time limit and the seconds it had left, with its
/// unit ("15.0 s"). Records keep the time *left* (that's what star goals measure); players
/// read a time taken more easily.
pub fn format_elapsed(time_limit: f32, time_left: f32) -> String {
    format!("{} s", format_time(time_limit - time_left))
}

/// Which piece of the HUD a text is, so one system can update them all.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
enum HudField {
    Title,
    Clock,
    Coins,
}

/// The HUD's Menu button: leaves the run, like Esc (for touch screens, which have no Esc).
#[derive(Component, Debug)]
pub struct HudMenuButton;

/// The HUD's Calibrate button: makes the phone's current pose count as level. Only shown to
/// motion (phone) players.
#[derive(Component, Debug)]
pub struct HudCalibrateButton;

/// The "hold the phone the way you'll play" prompt shown during a [`CalibrationCountdown`].
#[derive(Component, Debug)]
struct CalibrationPrompt;

/// The prompt's text, which counts the seconds down.
#[derive(Component, Debug)]
struct CalibrationPromptText;

/// Below this many seconds the clock turns red.
const HURRY_SECONDS: f32 = 10.0;

const HURRY: Color = Color::srgb(1.0, 0.35, 0.3);
const OPEN: Color = Color::srgb(0.4, 1.0, 0.55);

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(MiniGame::Original), spawn_hud)
            .add_systems(
                Update,
                (update_hud, show_calibrate, show_calibration_prompt)
                    .run_if(in_state(MiniGame::Original)),
            )
            .add_systems(OnEnter(OriginalPhase::Results), guard_results)
            // After the win is recorded, so the panel can show its stars and top-ten place.
            .add_systems(
                OnEnter(OriginalPhase::Results),
                spawn_results.after(record_win_once),
            );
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
            (
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::End,
                    row_gap: px(12),
                    ..default()
                },
                children![
                    (HudField::Coins, label("", 28.0)),
                    (
                        Node {
                            column_gap: px(12),
                            ..default()
                        },
                        children![
                            // Tap-only (see `tap_button`): a gamepad's South must not quit.
                            (
                                tap_button(with_icon(icons::CALIBRATE, "Calibrate"), Calibrate),
                                ButtonRole::Menu,
                                HudCalibrateButton,
                            ),
                            (
                                tap_button(with_icon(icons::MENU, "Menu"), BackToMenu),
                                ButtonRole::Menu,
                                HudMenuButton
                            ),
                        ],
                    ),
                ],
            ),
        ],
    ));

    // The calibration prompt: a box across the middle of the screen, hidden until a
    // `CalibrationCountdown` starts. `PositionType::Absolute` takes it out of the HUD's row
    // layout, placing it by `top`/`left`/`right` instead.
    commands.spawn((
        Name::new("Calibration prompt"),
        DespawnOnExit(MiniGame::Original),
        CalibrationPrompt,
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            top: percent(30),
            left: px(0),
            right: px(0),
            justify_content: JustifyContent::Center,
            ..default()
        },
        children![(
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(16),
                padding: UiRect::all(px(24)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.7)),
            children![
                (CalibrationPromptText, label("", 32.0)),
                // Tap-only like the HUD buttons; skips the rest of the wait.
                (tap_button("Set level now", SetLevelNow), ButtonRole::Menu),
            ],
        )],
    ));
}

/// Shows the calibration prompt, counting down, while players settle their phones.
fn show_calibration_prompt(
    countdown: Option<Res<CalibrationCountdown>>,
    mut prompts: Query<&mut Node, With<CalibrationPrompt>>,
    mut texts: Query<&mut Text, With<CalibrationPromptText>>,
) {
    let display = if countdown.is_some() {
        Display::Flex
    } else {
        Display::None
    };
    for mut node in &mut prompts {
        if node.display != display {
            node.display = display;
        }
    }
    if let Some(countdown) = countdown {
        let message = format!(
            "Hold the phone the way you'll play\nLevel is set in {}",
            countdown.seconds_left()
        );
        for mut text in &mut texts {
            // `set_if_neq` only marks the text changed (and re-laid-out) when it differs.
            text.set_if_neq(Text(message.clone()));
        }
    }
}

/// Shows the Calibrate button only while player 0 tilts with the phone.
fn show_calibrate(
    players: Query<(&Player, &InputSource)>,
    mut buttons: Query<&mut Node, With<HudCalibrateButton>>,
) {
    let motion = players
        .iter()
        .any(|(player, source)| player.index == 0 && *source == InputSource::MotionSensor);
    let display = if motion { Display::Flex } else { Display::None };
    for mut node in &mut buttons {
        // Only write on change, so the layout isn't redone every frame.
        if node.display != display {
            node.display = display;
        }
    }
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
                text.0 = coins_text(run.coins, run.coins_required, run.goal_unlocked());
                color.0 = if run.goal_unlocked() { OPEN } else { TEXT };
            }
        }
    }
}

/// The coins line: how many of those needed, then just how many once the goal is open.
fn coins_text(coins: u32, required: u32, open: bool) -> String {
    if open {
        format!("{} {coins}  {}", icons::COIN, icons::OPEN)
    } else {
        format!("{} {coins} / {required}", icons::COIN)
    }
}

/// Gold for stars earned for the first time.
const NEW_STAR: Color = Color::srgb(1.0, 0.82, 0.25);
/// Dim for stars not earned, and for other people's top-ten rows next to yours.
const DIM: Color = Color::srgba(0.95, 0.95, 0.95, 0.35);

/// Text that keeps its size when space runs out (flexbox would otherwise squash it).
fn fixed(text: impl Bundle) -> impl Bundle {
    (
        text,
        Node {
            flex_shrink: 0.0,
            ..default()
        },
    )
}

/// How long the results ignore buttons, in seconds. Players may still be hopping when they win.
const RESULTS_GUARD: f32 = 0.5;

fn guard_results(mut guard: ResMut<PressGuard>) {
    guard.0 = RESULTS_GUARD;
}

fn spawn_results(
    run: Option<Res<Run>>,
    last_win: Option<Res<LastWin>>,
    save: Res<Save>,
    mut commands: Commands,
) {
    let Some(outcome) = run.as_ref().and_then(|run| run.0.outcome().copied()) else {
        return;
    };
    let (heading, detail) = match outcome {
        Outcome::Won { time_left, coins } => (
            "Goal!".to_string(),
            format!(
                "Time {}  ({} s to spare)  -  {coins} coins",
                format_elapsed(run.as_ref().map_or(0.0, |run| run.0.time_limit), time_left),
                format_time(time_left)
            ),
        ),
        Outcome::Failed(FailReason::TimeUp) => ("Time up".to_string(), String::new()),
        Outcome::Failed(FailReason::Fell) => ("Fell off!".to_string(), String::new()),
    };
    let won = matches!(outcome, Outcome::Won { .. });
    let top_ten = last_win
        .as_ref()
        .and_then(|win| save.0.levels.get(&win.level_key))
        .map(|level| level.top_ten.clone())
        .unwrap_or_default();
    // Every top-ten run is on this level, so all share the time limit of this run.
    let time_limit = run.as_ref().map_or(0.0, |run| run.0.time_limit);

    let panel = commands
        .spawn((
            Name::new("Results"),
            DespawnOnExit(OriginalPhase::Results),
            Node {
                width: percent(100),
                height: percent(100),
                // Without this the panel would grow to fit its contents in a short window
                // (a flex item's minimum height defaults to its content height), and the
                // top ten below could never shrink.
                min_height: px(0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: px(12),
                padding: UiRect::all(px(24)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
        ))
        .id();
    commands.entity(panel).with_children(|panel| {
        panel.spawn(fixed(label(heading, 64.0)));
        if !detail.is_empty() {
            panel.spawn(fixed(label(detail, 28.0)));
        }

        if let Some(win) = &last_win {
            let report = win.report;
            // This run's stars: gold if new, white if earned before, dim if missed.
            panel
                .spawn(Node {
                    column_gap: px(12),
                    align_items: AlignItems::Center,
                    flex_shrink: 0.0,
                    ..default()
                })
                .with_children(|row| {
                    for (i, name) in ["coins", "time", "fast"].into_iter().enumerate() {
                        let colour = if report.new_stars[i] {
                            NEW_STAR
                        } else if report.run_stars[i] {
                            TEXT
                        } else {
                            DIM
                        };
                        row.spawn(coloured_label(
                            with_icon(star_mark(report.run_stars[i]), name),
                            28.0,
                            colour,
                        ));
                    }
                    row.spawn(label(
                        format!("   {} / 3 on this level", star_count(report.level_stars)),
                        22.0,
                    ));
                });

            // The top ten. This box is the one thing allowed to shrink: in a short window its
            // rows are cut off from the bottom (`Overflow::clip_y`) instead of squashing the
            // heading or pushing the buttons off screen.
            panel
                .spawn(Node {
                    flex_direction: FlexDirection::Column,
                    flex_shrink: 1.0,
                    min_height: px(0),
                    overflow: Overflow::clip_y(),
                    row_gap: px(4),
                    ..default()
                })
                .with_children(|list| {
                    list.spawn(fixed(label("Top ten", 24.0)));
                    for (i, entry) in top_ten.iter().enumerate() {
                        let mine = report.rank == Some(i);
                        let row = format!(
                            "{:>2}. {:<12} {} {:>7}  {} coins",
                            i + 1,
                            entry.profile,
                            star_total(entry.stars),
                            format_elapsed(time_limit, entry.time_left),
                            entry.coins
                        );
                        list.spawn(fixed(coloured_label(
                            row,
                            22.0,
                            if mine { NEW_STAR } else { TEXT },
                        )));
                    }
                });
        }

        panel
            .spawn(Node {
                column_gap: px(16),
                row_gap: px(12),
                // On a phone held upright they don't fit side by side.
                flex_wrap: FlexWrap::Wrap,
                justify_content: JustifyContent::Center,
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|buttons| {
                // Focus starts on Next after a win, Retry after a loss, so Enter / gamepad
                // South does the obvious thing.
                if won {
                    buttons.spawn((
                        button(with_icon(icons::SKIP, "Next  (Enter)"), NextLevel),
                        ButtonRole::Go,
                        DefaultFocus,
                    ));
                    buttons.spawn((
                        button(with_icon(icons::RETRY, "Retry  (R)"), RetryLevel),
                        ButtonRole::Redo,
                    ));
                } else {
                    buttons.spawn((
                        button(with_icon(icons::RETRY, "Retry  (Enter / R)"), RetryLevel),
                        ButtonRole::Redo,
                        DefaultFocus,
                    ));
                }
                buttons.spawn((
                    button(with_icon(icons::MENU, "Menu  (Esc)"), BackToMenu),
                    ButtonRole::Menu,
                ));
            });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icons::{COIN, OPEN};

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
    fn calibrate_button_shows_only_for_motion_players() {
        use crate::input::{InputSource, Player};
        let mut world = World::new();
        let player = world
            .spawn((Player { index: 0 }, InputSource::KeyboardMouse))
            .id();
        let button = world.spawn((HudCalibrateButton, Node::default())).id();
        world.run_system_cached(show_calibrate).unwrap();
        assert_eq!(world.get::<Node>(button).unwrap().display, Display::None);
        world.entity_mut(player).insert(InputSource::MotionSensor);
        world.run_system_cached(show_calibrate).unwrap();
        assert_ne!(world.get::<Node>(button).unwrap().display, Display::None);
    }

    #[test]
    fn calibration_prompt_counts_down_while_calibrating() {
        use crate::input::CalibrationCountdown;
        let mut world = World::new();
        let prompt = world.spawn((CalibrationPrompt, Node::default())).id();
        let text = world.spawn((CalibrationPromptText, label("", 28.0))).id();
        world.run_system_cached(show_calibration_prompt).unwrap();
        assert_eq!(world.get::<Node>(prompt).unwrap().display, Display::None);

        let mut countdown = CalibrationCountdown(Timer::from_seconds(4.0, TimerMode::Once));
        countdown.0.tick(std::time::Duration::from_secs_f32(1.5));
        world.insert_resource(countdown);
        world.run_system_cached(show_calibration_prompt).unwrap();
        assert_ne!(world.get::<Node>(prompt).unwrap().display, Display::None);
        assert!(world.get::<Text>(text).unwrap().0.contains("3"));

        world.remove_resource::<CalibrationCountdown>();
        world.run_system_cached(show_calibration_prompt).unwrap();
        assert_eq!(world.get::<Node>(prompt).unwrap().display, Display::None);
    }

    #[test]
    fn coins_and_the_open_goal_are_icons() {
        assert_eq!(coins_text(2, 3, false), format!("{COIN} 2 / 3"));
        assert_eq!(coins_text(3, 3, true), format!("{COIN} 3  {OPEN}"));
    }

    #[test]
    fn elapsed_format() {
        assert_eq!(format_elapsed(60.0, 44.95), "15.0 s");
    }

    #[test]
    fn time_format() {
        assert_eq!(format_time(9.94), "9.9");
        assert_eq!(format_time(65.0), "65.0");
        assert_eq!(format_time(-0.2), "0.0");
    }
}
