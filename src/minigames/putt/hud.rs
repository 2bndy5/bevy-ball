//! Everything putt shows on screen: whose stroke it is, short announcements, "pass to Bo", and
//! the scorecard.
use bevy::{prelude::*, window::PrimaryWindow};

use super::{
    Levels, NextHole, PlayAgain, PuttCourse, PuttPhase, PuttRound, TakeTurn,
    aim::{Aiming, CancelZone, Devices},
    round::{HoleScore, Round},
};
use crate::{
    icons,
    menu::BackToMenu,
    party::{Device, Party, colour},
    progress::stars_for_hole,
    state::MiniGame,
    ui::{
        ButtonRole, DefaultFocus, TEXT, button, coloured_label, label, stars_text, tap_button,
        with_icon,
    },
};

/// How wide a player's coloured dot is.
const SWATCH_SIZE: f32 = 14.0;
/// How long an announcement stays up, in seconds.
const ANNOUNCE_SECS: f32 = 2.0;
const GOLD: Color = Color::srgb(1.0, 0.85, 0.3);

/// Show a short message for a moment.
#[derive(Event, Debug, Clone)]
pub struct Announce(pub String);

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
enum HudField {
    Title,
    Turn,
    Hint,
}

/// Calls off the shot being aimed.
#[derive(Component)]
struct CancelButton;

/// The announcement text, and how much longer it shows.
#[derive(Component, Debug, Default)]
struct Banner {
    left: f32,
}

pub fn build(app: &mut App) {
    app.add_observer(announce)
        .add_systems(OnEnter(MiniGame::Putt), spawn_hud)
        .add_systems(OnEnter(PuttPhase::Handover), spawn_handover)
        .add_systems(OnEnter(PuttPhase::Scorecard), spawn_scorecard)
        .add_systems(
            Update,
            ((update_hud, show_turn_swatch), show_cancel, fade_banner)
                .run_if(in_state(MiniGame::Putt)),
        );
}

/// A full-width box at `top`, out of the way of the layout, with its text centred.
fn strip(top: Val) -> Node {
    Node {
        position_type: PositionType::Absolute,
        top,
        left: px(0),
        right: px(0),
        justify_content: JustifyContent::Center,
        ..default()
    }
}

fn spawn_hud(mut commands: Commands) {
    commands.spawn((
        Name::new("Putt HUD"),
        DespawnOnExit(MiniGame::Putt),
        Node {
            width: percent(100),
            padding: UiRect::all(px(16)),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Start,
            ..default()
        },
        children![
            (HudField::Title, label("", 28.0)),
            (
                Node {
                    align_items: AlignItems::Center,
                    column_gap: px(8),
                    ..default()
                },
                children![(TurnSwatch, swatch(0)), (HudField::Turn, label("", 32.0)),],
            ),
            // Tap-only (see `tap_button`): Space or a gamepad's South must not quit.
            (
                tap_button(with_icon(icons::MENU, "Menu"), BackToMenu),
                ButtonRole::Menu
            ),
        ],
    ));
    commands.spawn((
        Name::new("Putt banner"),
        DespawnOnExit(MiniGame::Putt),
        strip(percent(22)),
        children![(Banner::default(), coloured_label("", 48.0, GOLD))],
    ));
    // Only looks like a button: `aim` reads presses on it itself, since the finger that ends a
    // drag here pressed somewhere else. At the left, clear of where a full pull can reach.
    commands.spawn((
        Name::new("Putt cancel"),
        CancelButton,
        DespawnOnExit(MiniGame::Putt),
        Visibility::Hidden,
        Node {
            position_type: PositionType::Absolute,
            left: px(24),
            top: percent(42),
            padding: UiRect::axes(px(28), px(24)),
            border_radius: BorderRadius::all(px(8)),
            ..default()
        },
        BackgroundColor(Color::srgb(0.65, 0.2, 0.18)),
        children![label(with_icon(icons::CLOSE, "Cancel"), 30.0)],
    ));
    commands.spawn((
        Name::new("Putt hint"),
        DespawnOnExit(MiniGame::Putt),
        strip(percent(92)),
        children![(
            HudField::Hint,
            label("", 22.0),
            // On a phone held upright it takes two lines.
            TextLayout::justify(Justify::Center)
        )],
    ));
}

fn announce(announce: On<Announce>, mut banners: Query<(&mut Banner, &mut Text)>) {
    for (mut banner, mut text) in &mut banners {
        banner.left = ANNOUNCE_SECS;
        text.0.clone_from(&announce.0);
    }
}

fn fade_banner(time: Res<Time>, mut banners: Query<(&mut Banner, &mut Text)>) {
    for (mut banner, mut text) in &mut banners {
        if banner.left > 0.0 {
            banner.left -= time.delta_secs();
            if banner.left <= 0.0 {
                text.0.clear();
            }
        }
    }
}

/// Shows Cancel during a swing, and tells `aim` where it is.
fn show_cancel(
    aiming: Res<Aiming>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut buttons: Query<(&mut Visibility, &ComputedNode, &UiGlobalTransform), With<CancelButton>>,
    mut zone: ResMut<CancelZone>,
) {
    let show = aiming.can_cancel();
    let mut place = None;
    for (mut visibility, node, transform) in &mut buttons {
        visibility.set_if_neq(if show {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if let Some(window) = windows.iter().next().filter(|_| show) {
            // UI layout is in physical pixels; the cursor and touches are in logical ones.
            let scale = window.scale_factor();
            place = Some(Rect::from_center_size(
                transform.translation / scale,
                node.size() / scale,
            ));
        }
    }
    zone.set_if_neq(CancelZone(place));
}

fn hint(device: Device, any_gamepad: bool) -> &'static str {
    match device {
        Device::Gamepad(_) => "Pull the left stick back, then press A",
        Device::Any if any_gamepad => {
            "Pull the left stick back and press A, or drag back from the ball"
        }
        Device::Any | Device::KeyboardPointer => {
            "Drag back from the ball and let go, or use the arrows and Space"
        }
    }
}

fn update_hud(
    round: Option<Res<PuttRound>>,
    party: Option<Res<Party>>,
    levels: Levels,
    phase: Res<State<PuttPhase>>,
    devices: Devices,
    aiming: Res<Aiming>,
    mut fields: Query<(&HudField, &mut Text)>,
) {
    let (Some(round), Some(party)) = (round, party) else {
        return;
    };
    let round = &round.0;
    let title = levels.entry().map_or("", |entry| entry.title.as_str());
    let playing = matches!(phase.get(), PuttPhase::Aiming | PuttPhase::Rolling);
    for (field, mut text) in &mut fields {
        let new = match field {
            HudField::Title => format!("{title}\nPar {}", round.par(round.hole())),
            HudField::Turn if playing => {
                // While aiming, count the stroke they're about to take.
                let taken = round.strokes(party.current);
                let stroke = taken + (*phase.get() == PuttPhase::Aiming) as u32;
                format!("{}   Stroke {stroke}", party.members[party.current].profile)
            }
            HudField::Hint if aiming.is_pulling() => "Let go to putt, or on Cancel to stop".into(),
            HudField::Hint if *phase.get() == PuttPhase::Aiming => {
                hint(devices.current(), devices.any_gamepad()).into()
            }
            HudField::Turn | HudField::Hint => String::new(),
        };
        // Only marks the text changed (and re-laid-out) when it differs.
        text.set_if_neq(Text(new));
    }
}

/// Shows the current player's colour next to their name, if there's more than one player.
fn show_turn_swatch(
    party: Option<Res<Party>>,
    phase: Res<State<PuttPhase>>,
    mut swatches: Query<(&mut Swatch, &mut Node, &mut BackgroundColor), With<TurnSwatch>>,
) {
    let Some(party) = party else { return };
    let playing = matches!(phase.get(), PuttPhase::Aiming | PuttPhase::Rolling);
    for (mut swatch, mut node, mut background) in &mut swatches {
        let display = if playing && party.members.len() > 1 {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        if swatch.set_if_neq(Swatch(party.current)) {
            background.0 = colour(party.current);
        }
    }
}

/// A round dot in a player's colour, next to their name.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Swatch(pub usize);

/// The [`Swatch`] in the turn line.
#[derive(Component, Debug)]
pub struct TurnSwatch;

fn swatch_node() -> Node {
    Node {
        width: px(SWATCH_SIZE),
        height: px(SWATCH_SIZE),
        flex_shrink: 0.0,
        border_radius: BorderRadius::MAX,
        ..default()
    }
}

fn swatch(player: usize) -> impl Bundle {
    (
        Swatch(player),
        swatch_node(),
        BackgroundColor(colour(player)),
    )
}

/// A dimmed full-window panel that lasts as long as `phase`.
fn panel(name: &'static str, phase: PuttPhase) -> impl Bundle {
    (
        Name::new(name),
        DespawnOnExit(phase),
        // Taps go through to the HUD's Menu button beneath (this panel's buttons still work).
        Pickable::IGNORE,
        Node {
            // Over the HUD, which stays where it is.
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            row_gap: px(16),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.8)),
    )
}

fn spawn_handover(party: Res<Party>, mut commands: Commands) {
    let name = &party.members[party.current].profile;
    commands.spawn((
        panel("Handover", PuttPhase::Handover),
        children![
            label(format!("Pass to {name}"), 56.0),
            (
                button(with_icon(icons::PLAY, "Ready"), TakeTurn),
                ButtonRole::Go,
                DefaultFocus
            ),
        ],
    ));
}

/// "Ana", "Ana and Bo", "Ana, Bo and Cy".
fn list_names(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [name] => name.to_string(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}

fn result_text(round: &Round, party: &Party) -> Option<String> {
    if party.members.len() < 2 {
        return None;
    }
    let winners: Vec<&str> = round
        .winners()
        .into_iter()
        .map(|member| party.members[member].profile.as_str())
        .collect();
    Some(match winners.as_slice() {
        [winner] => format!("{winner} wins!"),
        winners => format!("{} tie!", list_names(winners)),
    })
}

/// A score as shown on the card: `3`, `10×` for a hole that wasn't sunk, `-` for one not
/// played yet.
fn score_text(score: Option<HoleScore>) -> String {
    match score {
        Some(HoleScore {
            strokes,
            sunk: true,
        }) => strokes.to_string(),
        Some(HoleScore { strokes, .. }) => format!("{strokes}×"),
        None => "-".into(),
    }
}

/// The scorecard's lines: holes, pars, then a line per player. The UI font is monospaced, so
/// padding lines the columns up. Seven holes just fit a phone held upright.
fn scorecard(round: &Round, names: &[&str]) -> Vec<String> {
    let line = |name: &str, cells: Vec<String>, total: String| {
        let cells: String = cells.iter().map(|cell| format!("{cell:>4}")).collect();
        format!("{name:<12}{cells}{total:>6}")
    };
    let holes = 0..round.holes();
    let par_total: u32 = holes.clone().map(|hole| round.par(hole)).sum();
    let mut lines = vec![
        line(
            "Hole",
            holes.clone().map(|hole| (hole + 1).to_string()).collect(),
            "Total".into(),
        ),
        line(
            "Par",
            holes
                .clone()
                .map(|hole| round.par(hole).to_string())
                .collect(),
            par_total.to_string(),
        ),
    ];
    lines.extend(names.iter().enumerate().map(|(player, name)| {
        line(
            name,
            holes
                .clone()
                .map(|hole| score_text(round.score(player, hole)))
                .collect(),
            round.total(player).to_string(),
        )
    }));
    lines
}

fn spawn_scorecard(
    round: Res<PuttRound>,
    party: Res<Party>,
    course: Option<Res<PuttCourse>>,
    levels: Levels,
    mut commands: Commands,
) {
    let round = &round.0;
    let over = round.on_last_hole();
    let sunk = round.score(0, 0).is_some_and(|score| score.sunk);
    let mut root = commands.spawn(panel("Scorecard", PuttPhase::Scorecard));
    root.with_children(|root| {
        if course.is_none() {
            // Practice: one hole, one player.
            let score = round.score(0, 0).unwrap_or(HoleScore {
                strokes: 0,
                sunk: false,
            });
            let heading = match score {
                HoleScore { sunk: false, .. } => "Out of strokes".into(),
                HoleScore { strokes: 1, .. } => "1 stroke".into(),
                HoleScore { strokes, .. } => format!("{strokes} strokes"),
            };
            root.spawn(label(heading, 56.0));
            root.spawn(label(format!("Par {}", round.par(0)), 28.0));
            let stars = stars_for_hole(round.par(0), score.strokes, score.sunk);
            root.spawn(coloured_label(stars_text(stars), 48.0, GOLD));
        } else {
            let heading = if over {
                result_text(round, &party).unwrap_or_else(|| "Course done".into())
            } else {
                format!("Hole {} of {}", round.hole() + 1, round.holes())
            };
            root.spawn(label(heading, 48.0));
            let names: Vec<&str> = party
                .members
                .iter()
                .map(|member| member.profile.as_str())
                .collect();
            let winners = if over { round.winners() } else { Vec::new() };
            root.spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                ..default()
            })
            .with_children(|card| {
                for (i, line) in scorecard(round, &names).into_iter().enumerate() {
                    // The first two lines are the heading and the pars.
                    let won = i >= 2 && winners.contains(&(i - 2));
                    card.spawn(Node {
                        align_items: AlignItems::Center,
                        column_gap: px(6),
                        ..default()
                    })
                    .with_children(|row| {
                        // Every line has something in front, so the columns line up.
                        match i.checked_sub(2) {
                            Some(player) if names.len() > 1 => row.spawn(swatch(player)),
                            _ => row.spawn(swatch_node()),
                        };
                        row.spawn(coloured_label(line, 24.0, if won { GOLD } else { TEXT }));
                    });
                }
            });
        }
        root.spawn(Node {
            column_gap: px(16),
            row_gap: px(12),
            // On a phone held upright they may not fit side by side.
            flex_wrap: FlexWrap::Wrap,
            justify_content: JustifyContent::Center,
            margin: UiRect::top(px(12)),
            ..default()
        })
        .with_children(|row| {
            if !over {
                row.spawn((
                    button(with_icon(icons::SKIP, "Next hole"), NextHole),
                    ButtonRole::Go,
                    DefaultFocus,
                ));
            } else if course.is_some() {
                row.spawn((
                    button(with_icon(icons::PLAY, "Play again"), PlayAgain),
                    ButtonRole::Go,
                    DefaultFocus,
                ));
            } else {
                // Practice: on to the next hole, or another go at this one. Focus starts on
                // whichever they more likely want.
                let has_next = levels.has_next();
                if has_next {
                    let mut next = row.spawn((
                        button(with_icon(icons::SKIP, "Next hole"), NextHole),
                        ButtonRole::Go,
                    ));
                    if sunk {
                        next.insert(DefaultFocus);
                    }
                }
                let mut retry = row.spawn((
                    button(with_icon(icons::RETRY, "Retry"), PlayAgain),
                    ButtonRole::Redo,
                ));
                if !(has_next && sunk) {
                    retry.insert(DefaultFocus);
                }
            }
            row.spawn((
                button(with_icon(icons::MENU, "Menu"), BackToMenu),
                ButtonRole::Menu,
            ));
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::party::Member;

    /// Three players on two holes; the first is played: 2, 10 without sinking, 2.
    fn round() -> Round {
        let mut round = Round::new(3, vec![2, 3]);
        for (player, strokes) in [(0, 2), (1, 10), (2, 2)] {
            for _ in 0..strokes {
                round.shoot(player);
            }
            if player != 1 {
                round.sink(player);
            }
            round.settle(player, &[]);
        }
        round
    }

    #[test]
    fn the_card_lines_up() {
        assert_eq!(
            scorecard(&round(), &["Ana", "Bo", "Maximiliana1"]),
            [
                "Hole           1   2 Total",
                "Par            2   3     5",
                "Ana            2   -     2",
                "Bo           10×   -    10",
                "Maximiliana1   2   -     2",
            ]
        );
    }

    #[test]
    fn hints_name_what_the_player_can_use() {
        let pad = Device::Gamepad(Entity::PLACEHOLDER);
        assert!(hint(pad, true).contains("stick") && !hint(pad, true).contains("rag"));
        let keys = hint(Device::KeyboardPointer, true);
        assert!(keys.contains("rag") && keys.contains("arrows") && !keys.contains("stick"));
        assert!(hint(Device::Any, true).contains("stick"));
        assert!(!hint(Device::Any, false).contains("stick"));
    }

    #[test]
    fn results_name_the_winners() {
        let party = |names: &[&str]| Party {
            members: names
                .iter()
                .map(|name| Member {
                    profile: name.to_string(),
                    device: Device::Any,
                })
                .collect(),
            current: 0,
            order: crate::party::TurnOrder::OneAtATime,
        };
        assert_eq!(
            result_text(&round(), &party(&["Ana", "Bo", "Cy"])),
            Some("Ana and Cy tie!".into())
        );
        let mut two = Round::new(2, vec![2]);
        two.shoot(0);
        two.shoot(0);
        two.sink(0);
        two.shoot(1);
        two.sink(1);
        assert_eq!(
            result_text(&two, &party(&["Ana", "Bo"])),
            Some("Bo wins!".into())
        );
        assert_eq!(result_text(&Round::new(1, vec![2]), &party(&["Ana"])), None);
        assert_eq!(list_names(&["A", "B", "C"]), "A, B and C");
    }
}
