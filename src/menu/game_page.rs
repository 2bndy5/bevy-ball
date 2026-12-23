//! A mini-game's page: its levels, all open, with the active profile's stars and bests, and
//! its other buttons below. [`MenuGame`] says which mini-game.
use bevy::prelude::*;

use super::{
    MenuGame, PlayLevel, ReturnFocus, ShowScreen,
    frame::{Header, spawn_frame, tile_grid, tile_line, tile_node},
};
use crate::{
    hud::format_time,
    icons,
    input::{MotionChoice, MotionReading, motion_wanted},
    level::{CurrentLevel, LevelEntry, LevelRules, LevelSet, LevelSets, TiltRules},
    minigames::MiniGameKind,
    party::MAX_PLAYERS,
    progress::{PuttHole, level_key},
    save::Save,
    state::MenuScreen,
    ui::{
        ButtonRole, DefaultFocus, button, button_sized, button_with, label, star_mark, stars_text,
        with_icon,
    },
};

/// Tags a level button with the level it plays (so tests can find it).
#[derive(Component, Debug, Clone, Copy)]
pub struct LevelButton(pub CurrentLevel);

/// Marks the Motion On/Off button.
#[derive(Component, Debug)]
pub struct MotionToggleButton;

/// Marks the Motion On/Off button's label, so its text can change in place.
#[derive(Component, Debug)]
pub struct MotionToggle;

/// Marks the footer that the Motion button goes in, on a page that has one.
#[derive(Component, Debug)]
pub struct MotionPlace;

/// Marks "Play the course".
#[derive(Component, Debug)]
pub struct CourseButton;

/// Flip motion control on or off.
#[derive(Event, Debug, Clone, Copy, Default)]
pub struct ToggleMotion;

fn motion_label(on: bool) -> String {
    with_icon(
        icons::MOTION,
        &format!("Motion: {}", if on { "On" } else { "Off" }),
    )
}

pub(super) fn build(app: &mut App) {
    app.add_systems(OnEnter(MenuScreen::Game), spawn)
        .add_systems(
            Update,
            add_motion_toggle
                .run_if(in_state(MenuScreen::Game))
                .run_if(resource_changed::<MotionReading>),
        )
        .add_observer(toggle_motion);
}

/// The Motion On/Off button.
fn motion_toggle_button(choice: MotionChoice, reading: &MotionReading) -> impl Bundle {
    let on = motion_wanted(choice, reading);
    (
        button_with((label(motion_label(on), 26.0), MotionToggle), ToggleMotion),
        MotionToggleButton,
        ButtonRole::Menu,
    )
}

/// A phone's browser only reports that it has motion sensors with its first reading, which can
/// come after the page is already showing. This adds the Motion button then, instead of
/// waiting for the screen to be rebuilt.
fn add_motion_toggle(
    mut commands: Commands,
    reading: Res<MotionReading>,
    choice: Res<MotionChoice>,
    rows: Query<Entity, With<MotionPlace>>,
    toggles: Query<(), With<MotionToggleButton>>,
) {
    if !reading.available || !toggles.is_empty() {
        return;
    }
    for row in &rows {
        commands
            .entity(row)
            .with_child(motion_toggle_button(*choice, &reading));
    }
}

/// Flips motion on or off. The choice is explicit from now on (no longer `Auto`), and the
/// player's input switches over at once (see `crate::input`).
fn toggle_motion(
    _toggle: On<ToggleMotion>,
    reading: Res<MotionReading>,
    mut choice: ResMut<MotionChoice>,
    mut labels: Query<&mut Text, With<MotionToggle>>,
) {
    let on = !motion_wanted(*choice, &reading);
    *choice = if on {
        MotionChoice::On
    } else {
        MotionChoice::Off
    };
    for mut text in &mut labels {
        text.0 = motion_label(on);
    }
}

/// A level's three star goals for its tile, each marked if earned, e.g.
/// three stars, each with "3 coins", "17 s" or "9 s" beside it. Goals are kept as seconds *left*; the tile shows
/// the time to finish within, to match the times taken shown everywhere else.
fn goals_text(rules: &TiltRules, earned: [bool; 3]) -> String {
    let mark = |i: usize| star_mark(earned[i]);
    let within = |left: f32| {
        let time = format_time(rules.time_limit - left);
        time.strip_suffix(".0").map(str::to_string).unwrap_or(time)
    };
    format!(
        "{} {} coins  {} {} s  {} {} s",
        mark(0),
        rules.stars.coins,
        mark(1),
        within(rules.stars.time),
        mark(2),
        within(rules.stars.time_hard),
    )
}

/// A putt hole's par, and the profile's fewest strokes.
fn hole_text(par: u32, record: Option<&PuttHole>) -> String {
    let best = record
        .and_then(|record| record.fewest_strokes)
        .map_or("-".to_string(), |strokes| strokes.to_string());
    format!("par {par}  best {best}")
}

/// A tile with a title, something at the other end of its line, and details below.
fn tile(
    title: impl Into<String>,
    right: impl Bundle,
    detail: String,
    event: impl Event<Trigger<'static>: Default> + Copy,
) -> impl Bundle {
    button_sized(
        (
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                ..default()
            },
            children![tile_line(label(title, 24.0), right), label(detail, 20.0)],
        ),
        event,
        tile_node(),
    )
}

#[allow(clippy::too_many_arguments)]
fn spawn(
    mut commands: Commands,
    save: Res<Save>,
    game: Res<MenuGame>,
    reading: Res<MotionReading>,
    choice: Res<MotionChoice>,
    sets: Option<Res<LevelSets>>,
    set_assets: Option<Res<Assets<LevelSet>>>,
    mut focus: ResMut<ReturnFocus>,
) {
    let kind = game.0;
    let levels = super::levels_of(kind, sets.as_deref(), set_assets.as_deref());
    let profile = save.0.active_profile.clone();
    // Focus what was just played, else the first tile.
    let focused = match std::mem::take(&mut *focus) {
        ReturnFocus::Level(level) if level.mini_game == kind && level.index < levels.len() => {
            Some(level.index)
        }
        _ if kind == MiniGameKind::Putt => None,
        _ => Some(0),
    };
    let frame = spawn_frame(
        &mut commands,
        MenuScreen::Game,
        Header {
            title: kind.name().into(),
            back: true,
            profile: profile.clone(),
        },
    );
    let grid = commands.spawn((tile_grid(), ChildOf(frame.list))).id();
    if kind == MiniGameKind::Putt && !levels.is_empty() {
        let par: u32 = levels.iter().filter_map(LevelEntry::par).sum();
        let detail = format!("{} holes  par {par}  1-{MAX_PLAYERS} players", levels.len());
        let mut course = commands.spawn((
            tile(
                with_icon(icons::PLAY, "Play the course"),
                (),
                detail,
                ShowScreen(MenuScreen::Party),
            ),
            CourseButton,
            ButtonRole::Go,
            ChildOf(grid),
        ));
        if focused.is_none() {
            course.insert(DefaultFocus);
        }
    }
    for (index, entry) in levels.iter().enumerate() {
        let key = level_key(kind, &entry.file);
        let level = CurrentLevel {
            mini_game: kind,
            index,
        };
        let (stars, detail) = match &entry.rules {
            LevelRules::Tilt(rules) => {
                let record = profile
                    .as_ref()
                    .and_then(|name| save.0.levels.get(&key)?.per_profile.get(name));
                let earned = record.map(|record| record.stars).unwrap_or_default();
                // Each goal has its star beside it, so the title's line needs none.
                (String::new(), goals_text(rules, earned))
            }
            LevelRules::Putt { par } => {
                let record = profile
                    .as_ref()
                    .and_then(|name| save.0.putt.holes.get(&key)?.get(name));
                let earned = record.map(|record| record.stars).unwrap_or_default();
                (stars_text(earned), hole_text(*par, record))
            }
        };
        let mut spawned = commands.spawn((
            tile(
                entry.title.clone(),
                label(stars, 24.0),
                detail,
                PlayLevel(level),
            ),
            LevelButton(level),
            ChildOf(grid),
        ));
        if focused == Some(index) {
            spawned.insert(DefaultFocus);
        }
    }
    commands.entity(frame.footer).with_child((
        button(
            with_icon(icons::STATS, "Stats"),
            ShowScreen(MenuScreen::Stats),
        ),
        ButtonRole::Menu,
    ));
    // Putt doesn't use tilt.
    if kind == MiniGameKind::Original {
        commands.entity(frame.footer).insert(MotionPlace);
        // Only on devices with motion sensors.
        if reading.available {
            commands
                .entity(frame.footer)
                .with_child(motion_toggle_button(*choice, &reading));
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::ui_widgets::Activate;

    use super::*;
    use crate::icons::{STAR, STAR_OUTLINE};
    use crate::menu::tests::{app_with_levels, app_with_putt, open_page, screen, settle, texts_in};

    #[test]
    fn putt_has_a_course_and_practice_holes() {
        let mut app = app_with_putt(&["Sam"]);
        let key = level_key(MiniGameKind::Putt, "02_y.map");
        app.world_mut()
            .resource_mut::<Save>()
            .0
            .record_hole(&key, "Sam", 3, 3, true);
        open_page(&mut app, MiniGameKind::Putt);
        let hole = |app: &mut App, index| {
            let tile = app
                .world_mut()
                .query::<(Entity, &LevelButton)>()
                .iter(app.world())
                .find(|(_, button)| button.0.index == index)
                .map(|(entity, _)| entity)
                .unwrap();
            texts_in(app, tile)
        };
        let shown =
            |stars, line: &str, name: &str| format!("{name}\n{}\n{line}", stars_text(stars));
        assert_eq!(hole(&mut app, 0), shown([false; 3], "par 2  best -", "X"));
        assert_eq!(
            hole(&mut app, 1),
            shown([true, true, false], "par 3  best 3", "Y")
        );
        let course = app
            .world_mut()
            .query_filtered::<Entity, With<CourseButton>>()
            .single(app.world())
            .unwrap();
        let text = texts_in(&app, course);
        assert!(text.contains("2 holes  par 5"), "{text}");
        app.world_mut().trigger(Activate { entity: course });
        settle(&mut app);
        assert_eq!(screen(&app), MenuScreen::Party);
    }

    #[test]
    fn goals_show_coins_and_finish_within_times() {
        let rules = TiltRules {
            stars: crate::progress::StarGoals {
                coins: 3,
                time: 28.0,
                time_hard: 36.0,
            },
            time_limit: 45.0,
            coins_required: 2,
        };
        assert_eq!(
            goals_text(&rules, [true, true, false]),
            format!("{STAR} 3 coins  {STAR} 17 s  {STAR_OUTLINE} 9 s")
        );
        assert!(goals_text(&rules, [false; 3]).starts_with(&format!("{STAR_OUTLINE} 3 coins")));
        // Halves keep their decimal.
        let rules = TiltRules {
            time_limit: 45.5,
            ..rules
        };
        assert!(goals_text(&rules, [false; 3]).contains(" 17.5 s"));
    }
    use crate::{level::CurrentLevel, state::AppState};

    #[test]
    fn choosing_a_level_plays_it() {
        let mut app = app_with_levels(&["a.map", "b.map", "c.map"], &["Sam"]);
        open_page(&mut app, MiniGameKind::Original);
        let button = app
            .world_mut()
            .query::<(Entity, &LevelButton)>()
            .iter(app.world())
            .find(|(_, level)| level.0.index == 2)
            .map(|(entity, _)| entity)
            .expect("a button for level 3");
        app.world_mut().trigger(Activate { entity: button });
        app.update();
        app.update();
        assert_eq!(app.world().resource::<CurrentLevel>().index, 2);
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::Playing
        );
    }
}
