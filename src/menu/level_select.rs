//! The level select screen: every level of every mini-game, all open, with the active
//! profile's stars and best time on each button.
use bevy::prelude::*;

use super::{PlayLevel, ShowScreen, screen_root};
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
    ui::{ButtonRole, DefaultFocus, button, button_with, label, scroll_column, star_mark, star_total, stars_text, with_icon},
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

/// Marks level select's row of Stats / Change profile / Motion buttons.
#[derive(Component, Debug)]
pub struct LevelSelectActions;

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
    app.add_systems(OnEnter(MenuScreen::LevelSelect), spawn)
        .add_systems(
            Update,
            add_motion_toggle
                .run_if(in_state(MenuScreen::LevelSelect))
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
/// come after level select is already showing. This adds the Motion button then, instead of
/// waiting for the screen to be rebuilt.
fn add_motion_toggle(
    mut commands: Commands,
    reading: Res<MotionReading>,
    choice: Res<MotionChoice>,
    rows: Query<Entity, With<LevelSelectActions>>,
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

/// A level button. Its text is smaller than other buttons', so that more levels fit on a short
/// screen.
fn tile(text: String, event: impl Event<Trigger<'static>: Default> + Copy) -> impl Bundle {
    button_with(label(text, 20.0), event)
}

/// A putt hole's par, and the profile's fewest strokes and stars.
fn hole_text(par: u32, record: Option<&PuttHole>) -> String {
    let best = record
        .and_then(|record| record.fewest_strokes)
        .map_or("-".to_string(), |strokes| strokes.to_string());
    let stars = stars_text(record.map(|record| record.stars).unwrap_or_default());
    format!("par {par}  best {best}  {stars}")
}

fn spawn(
    mut commands: Commands,
    save: Res<Save>,
    reading: Res<MotionReading>,
    choice: Res<MotionChoice>,
    sets: Option<Res<LevelSets>>,
    set_assets: Option<Res<Assets<LevelSet>>>,
) {
    let profile = save.0.active_profile.clone();
    let root = commands
        .spawn(screen_root(MenuScreen::LevelSelect))
        .with_child(label("bevy-ball", 64.0))
        .id();
    // The levels scroll when they don't fit, so the buttons below them stay on screen.
    let list = commands.spawn((scroll_column(px(16)), ChildOf(root))).id();
    let mut first = true;
    for kind in MiniGameKind::ALL {
        let Some(set) = sets
            .as_ref()
            .and_then(|sets| sets.0.get(&kind))
            .and_then(|handle| set_assets.as_ref()?.get(handle))
        else {
            continue;
        };
        commands.entity(list).with_children(|list| {
            list.spawn(label(kind.name(), 32.0));
            // A wrapping row: as many buttons per line as fit.
            list.spawn(Node {
                flex_wrap: FlexWrap::Wrap,
                justify_content: JustifyContent::Center,
                column_gap: px(12),
                row_gap: px(12),
                max_width: px(1240),
                ..default()
            })
            .with_children(|grid| {
                if kind == MiniGameKind::Putt {
                    let pars: u32 = set.levels.iter().filter_map(LevelEntry::par).sum();
                    let text = format!(
                        "Play the course\n{} holes  par {pars}  1-{MAX_PLAYERS} players",
                        set.levels.len()
                    );
                    grid.spawn((tile(text, ShowScreen(MenuScreen::Party)), ButtonRole::Go));
                }
                for (index, entry) in set.levels.iter().enumerate() {
                    let level_record = save.0.levels.get(&level_key(kind, &entry.file));
                    let record = profile
                        .as_ref()
                        .and_then(|profile| level_record?.per_profile.get(profile));
                    let earned = record.map_or([false; 3], |record| record.stars);
                    let detail = match &entry.rules {
                        LevelRules::Tilt(rules) => goals_text(rules, earned),
                        LevelRules::Putt { par } => {
                            let record = profile.as_ref().and_then(|profile| {
                                let key = level_key(kind, &entry.file);
                                save.0.putt.holes.get(&key)?.get(profile)
                            });
                            hole_text(*par, record)
                        }
                    };
                    let level = CurrentLevel {
                        mini_game: kind,
                        index,
                    };
                    let mut spawned = grid.spawn((
                        tile(format!("{}\n{detail}", entry.title), PlayLevel(level)),
                        LevelButton(level),
                    ));
                    if first {
                        // Focus starts on the first level.
                        spawned.insert(DefaultFocus);
                        first = false;
                    }
                }
            });
        });
    }
    let footer = match &profile {
        Some(name) => format!(
            "Playing as {name}  ({})",
            star_total(save.0.profile_star_total(name))
        ),
        None => "No profile".to_string(),
    };
    commands.entity(root).with_children(|root| {
        root.spawn(label(footer, 24.0));
        root.spawn((
            Node {
                column_gap: px(16),
                ..default()
            },
            LevelSelectActions,
        ))
        .with_children(|row| {
            row.spawn((
                button(with_icon(icons::STATS, "Stats"), ShowScreen(MenuScreen::Stats)),
                ButtonRole::Menu,
            ));
            row.spawn((
                button(with_icon(icons::PROFILE, "Change profile"), ShowScreen(MenuScreen::Profiles)),
                ButtonRole::Menu,
            ));
            // Only on devices with motion sensors.
            if reading.available {
                row.spawn(motion_toggle_button(*choice, &reading));
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use bevy::ui_widgets::Activate;

    use crate::icons::{STAR, STAR_OUTLINE};
    use super::*;

    #[test]
    fn putt_has_a_course_and_practice_holes() {
        let mut app = super::super::tests::app_with_putt(&["Sam"]);
        let key = level_key(MiniGameKind::Putt, "02_y.map");
        app.world_mut()
            .resource_mut::<Save>()
            .0
            .record_hole(&key, "Sam", 3, 3, true);
        for screen in [MenuScreen::Stats, MenuScreen::LevelSelect] {
            app.world_mut().trigger(ShowScreen(screen));
            app.update();
            app.update();
        }
        // Buttons with their text, in reading order within the putt group.
        let tiles: Vec<(Entity, String)> = app
            .world_mut()
            .query::<(&ChildOf, &Text)>()
            .iter(app.world())
            .map(|(parent, text)| (parent.parent(), text.0.clone()))
            .collect();
        let find = |start: &str| {
            tiles
                .iter()
                .find(|(_, text)| text.starts_with(start))
                .unwrap_or_else(|| panic!("no {start} in {tiles:?}"))
        };
        assert!(find("X\n").1.ends_with(&format!("par 2  best -  {}", stars_text([false; 3]))));
        assert!(find("Y\n").1.ends_with(&format!("par 3  best 3  {}", stars_text([true, true, false]))));
        let (course, text) = find("Play the course");
        assert!(text.contains("2 holes  par 5"), "{text}");
        let entity = *course;
        app.world_mut().trigger(Activate { entity });
        app.update();
        app.update();
        assert_eq!(
            *app.world().resource::<State<MenuScreen>>().get(),
            MenuScreen::Party
        );
    }

    #[test]
    fn the_level_select_scrolls() {
        use bevy::ui_widgets::ScrollArea;
        let mut app = super::super::tests::app_with_putt(&["Sam"]);
        let areas: Vec<Entity> = app
            .world_mut()
            .query_filtered::<Entity, With<ScrollArea>>()
            .iter(app.world())
            .collect();
        assert_eq!(areas.len(), 1);
        let entities: Vec<Entity> = app
            .world_mut()
            .query::<Entity>()
            .iter(app.world())
            .collect();
        let inside = |entity: Entity| {
            let mut at = entity;
            while let Some(parent) = app.world().get::<ChildOf>(at) {
                at = parent.parent();
                if at == areas[0] {
                    return true;
                }
            }
            false
        };
        let (mut levels, mut fixed) = (0, 0);
        for entity in entities {
            if app.world().get::<LevelButton>(entity).is_some() {
                assert!(inside(entity));
                levels += 1;
            }
            if let Some(text) = app.world().get::<Text>(entity)
                && ["bevy-ball", "Stats", "Change profile"]
                    .iter()
                    .any(|fixed| text.0.ends_with(fixed))
            {
                assert!(!inside(entity), "{} scrolls away", text.0);
                fixed += 1;
            }
        }
        assert!(levels > 2);
        assert_eq!(fixed, 3);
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
        let mut app = super::super::tests::app_with_levels(&["a.map", "b.map", "c.map"], &["Sam"]);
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
