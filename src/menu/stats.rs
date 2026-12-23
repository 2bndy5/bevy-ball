//! The stats screen: stars, bests and top tens, per profile.
//!
//! Top to bottom: Prev / profile name / Next; the profile's total stars; then either a table
//! of every level (stars, best time left, most coins; press a row to see that level's top
//! ten) or one level's top ten with a Close button; and Back.
//!
//! As on the profiles screen, the table/top-ten area is rebuilt whenever what it shows
//! changes; the buttons around it stay put so focus doesn't jump while cycling profiles.
use bevy::prelude::*;

use super::{ShowScreen, screen_root};
use crate::{
    icons,
    hud::format_elapsed,
    level::{LevelEntry, LevelRules, LevelSet, LevelSets},
    minigames::MiniGameKind,
    progress::{SaveData, Stars, course_key, level_key, star_count},
    save::Save,
    state::MenuScreen,
    ui::{ButtonRole, DefaultFocus, button, button_with, label, scroll_column, star_total, stars_text, with_icon},
};

/// The table's text size.
const ROW_TEXT: f32 = 22.0;

/// What the stats screen's buttons do; also a component on each, so tests can find them.
#[derive(Event, Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatsAction {
    PrevProfile,
    NextProfile,
    /// Show the top ten of level `n` in the table's order.
    ShowTopTen(usize),
    CloseTopTen,
}

/// Which profile is shown, and whether a level's top ten is open.
#[derive(Resource, Default)]
struct StatsView {
    /// Index into `SaveData::profiles`.
    profile: usize,
    top_ten: Option<usize>,
    /// The row to focus when the table comes back after closing a top ten.
    last_row: usize,
}

/// The profile name line.
#[derive(Component)]
pub struct StatsProfile;

/// The "7 / 12 stars" line.
#[derive(Component)]
pub struct StatsTotal;

/// Where the table (or a top ten) goes.
#[derive(Component)]
struct StatsContent;

pub(super) fn build(app: &mut App) {
    app.init_resource::<StatsView>()
        .add_observer(on_action)
        .add_systems(OnEnter(MenuScreen::Stats), spawn)
        .add_systems(
            Update,
            (
                stats_keys,
                // Before `keep_focus`, so a rebuilt screen's `DefaultFocus` is there in time.
                rebuild.before(crate::ui::keep_focus),
            )
                .chain()
                .run_if(in_state(MenuScreen::Stats)),
        );
}

/// One row of the table.
#[derive(Debug, Clone)]
enum StatsRow {
    Level(MiniGameKind, LevelEntry),
    /// The whole putt course: its save key and its par.
    Course(String, u32),
}

/// The table's rows: every level in level-select order, then the putt course.
fn all_rows(sets: &LevelSets, set_assets: &Assets<LevelSet>) -> Vec<StatsRow> {
    let levels = all_levels(sets, set_assets);
    let holes: Vec<&LevelEntry> = levels
        .iter()
        .filter(|(kind, _)| *kind == MiniGameKind::Putt)
        .map(|(_, entry)| entry)
        .collect();
    let course = (!holes.is_empty()).then(|| {
        let files: Vec<&str> = holes.iter().map(|hole| hole.file.as_str()).collect();
        let par = holes.iter().filter_map(|hole| hole.par()).sum();
        StatsRow::Course(course_key(&files), par)
    });
    levels
        .iter()
        .map(|(kind, entry)| StatsRow::Level(*kind, entry.clone()))
        .chain(course)
        .collect()
}

/// One line of the table, its columns lined up (the UI font is monospaced).
fn table_line(title: &str, stars: &str, best: &str, coins: &str) -> String {
    format!("{title:<14} {stars:<5} {best:>10}  {coins:<5}")
}

/// The stars `profile` holds on a row's level.
fn row_stars(row: &StatsRow, save: &SaveData, profile: &str) -> Stars {
    let StatsRow::Level(kind, entry) = row else {
        return Stars::default();
    };
    let key = level_key(*kind, &entry.file);
    let level = save
        .levels
        .get(&key)
        .and_then(|l| l.per_profile.get(profile));
    let hole = save.putt.holes.get(&key).and_then(|hole| hole.get(profile));
    level
        .map(|mine| mine.stars)
        .or(hole.map(|mine| mine.stars))
        .unwrap_or_default()
}

/// A row's text for `profile`.
fn row_text(row: &StatsRow, save: &SaveData, profile: &str) -> String {
    let strokes = |strokes: Option<u32>, par: u32| {
        strokes.map_or("-".to_string(), |strokes| format!("{strokes} (par {par})"))
    };
    let stars = stars_text(row_stars(row, save, profile));
    match row {
        StatsRow::Course(key, par) => {
            let best = save.putt.courses.get(key).and_then(|c| c.best.get(profile));
            table_line("Putt course", "", &strokes(best.copied(), *par), "")
        }
        StatsRow::Level(kind, entry) => {
            let key = level_key(*kind, &entry.file);
            match &entry.rules {
                LevelRules::Putt { par } => {
                    let mine = save.putt.holes.get(&key).and_then(|hole| hole.get(profile));
                    let best = strokes(mine.and_then(|mine| mine.fewest_strokes), *par);
                    table_line(&entry.title, &stars, &best, "")
                }
                LevelRules::Tilt(rules) => {
                    let mine = save
                        .levels
                        .get(&key)
                        .and_then(|l| l.per_profile.get(profile));
                    let best = mine.map_or("-".into(), |mine| {
                        format_elapsed(rules.time_limit, mine.best_time_left)
                    });
                    let coins = mine.map_or("-".into(), |mine| mine.most_coins.to_string());
                    table_line(&entry.title, &stars, &best, &coins)
                }
            }
        }
    }
}

/// The heading and lines of the top ten behind a row. Putt keeps one for the whole course, so
/// its holes show that.
fn top_ten(row: &StatsRow, rows: &[StatsRow], save: &SaveData) -> (String, Vec<String>) {
    match row {
        StatsRow::Level(MiniGameKind::Original, entry) => {
            let time_limit = entry.tilt().map_or(0.0, |rules| rules.time_limit);
            let record = save
                .levels
                .get(&level_key(MiniGameKind::Original, &entry.file));
            let lines = record.map_or(&[][..], |record| &record.top_ten);
            let lines = lines.iter().enumerate().map(|(i, entry)| {
                format!(
                    "{:>2}. {:<12} {} {:>7}  {} coins",
                    i + 1,
                    entry.profile,
                    star_total(entry.stars),
                    format_elapsed(time_limit, entry.time_left),
                    entry.coins
                )
            });
            (format!("Top ten: {}", entry.title), lines.collect())
        }
        StatsRow::Level(MiniGameKind::Putt, _) => rows
            .iter()
            .find(|row| matches!(row, StatsRow::Course(..)))
            .map(|course| top_ten(course, rows, save))
            .unwrap_or_default(),
        StatsRow::Course(key, par) => {
            let lines = save.putt.courses.get(key);
            let lines = lines.map_or(&[][..], |course| &course.top_ten);
            let lines = lines.iter().enumerate().map(|(i, entry)| {
                format!(
                    "{:>2}. {:<12} {:>3} strokes",
                    i + 1,
                    entry.profile,
                    entry.total
                )
            });
            (format!("Top ten: Putt course (par {par})"), lines.collect())
        }
    }
}

/// Every level, in level-select order.
fn all_levels(sets: &LevelSets, set_assets: &Assets<LevelSet>) -> Vec<(MiniGameKind, LevelEntry)> {
    MiniGameKind::ALL
        .into_iter()
        .filter_map(|kind| Some((kind, set_assets.get(sets.0.get(&kind)?)?)))
        .flat_map(|(kind, set)| set.levels.iter().map(move |entry| (kind, entry.clone())))
        .collect()
}

fn action_button(text: impl Into<String>, action: StatsAction) -> impl Bundle {
    (button(text, action), action)
}

fn spawn(mut commands: Commands, save: Res<Save>, mut view: ResMut<StatsView>) {
    // Start on the active profile.
    *view = StatsView {
        profile: save
            .0
            .active_profile
            .as_ref()
            .and_then(|active| save.0.profiles.iter().position(|name| name == active))
            .unwrap_or(0),
        ..default()
    };
    commands.spawn((
        screen_root(MenuScreen::Stats),
        children![
            label("Stats", 48.0),
            (
                Node {
                    column_gap: px(16),
                    align_items: AlignItems::Center,
                    ..default()
                },
                children![
                    (
                        action_button("< (Q)", StatsAction::PrevProfile),
                        ButtonRole::Menu
                    ),
                    (StatsProfile, label("", 32.0)),
                    (
                        action_button("(E) >", StatsAction::NextProfile),
                        ButtonRole::Menu
                    ),
                ],
            ),
            (StatsTotal, label("", 26.0)),
            (
                StatsContent,
                // On a short screen the table scrolls, so Back stays on screen.
                scroll_column(px(6)),
            ),
            (
                button(with_icon(icons::BACK, "Back  (Esc)"), ShowScreen(MenuScreen::LevelSelect)),
                ButtonRole::Menu,
            ),
        ],
    ));
}

#[allow(clippy::too_many_arguments)]
fn rebuild(
    save: Res<Save>,
    view: Res<StatsView>,
    sets: Option<Res<LevelSets>>,
    set_assets: Option<Res<Assets<LevelSet>>>,
    contents: Query<(Entity, Ref<StatsContent>)>,
    mut profile_text: Query<&mut Text, (With<StatsProfile>, Without<StatsTotal>)>,
    mut total_text: Query<&mut Text, (With<StatsTotal>, Without<StatsProfile>)>,
    mut commands: Commands,
) {
    let Ok((content, marker)) = contents.single() else {
        return;
    };
    if !(marker.is_added() || save.is_changed() || view.is_changed()) {
        return;
    }
    let rows = match (&sets, &set_assets) {
        (Some(sets), Some(set_assets)) => all_rows(sets, set_assets),
        _ => Vec::new(),
    };
    let profile = save.0.profiles.get(view.profile).cloned();
    let levels = rows
        .iter()
        .filter(|row| matches!(row, StatsRow::Level(..)))
        .count();
    let earned: u32 = profile.as_ref().map_or(0, |name| {
        rows.iter()
            .map(|row| star_count(row_stars(row, &save.0, name)))
            .sum()
    });
    for mut text in &mut profile_text {
        text.0 = profile.clone().unwrap_or_else(|| "No profiles".into());
    }
    for mut text in &mut total_text {
        text.0 = format!("{earned} / {} stars", levels * 3);
    }

    commands.entity(content).despawn_related::<Children>();
    commands.entity(content).with_children(|content| {
        if let Some(row) = view.top_ten.and_then(|i| rows.get(i)) {
            let (heading, lines) = top_ten(row, &rows, &save.0);
            content.spawn(label(heading, 28.0));
            if lines.is_empty() {
                content.spawn(label("Nobody has finished this yet.", 22.0));
            }
            for line in lines {
                content.spawn(label(line, 22.0));
            }
            content.spawn((
                action_button(with_icon(icons::CLOSE, "Close"), StatsAction::CloseTopTen),
                ButtonRole::Menu,
                DefaultFocus,
            ));
            return;
        }
        // Same size and side padding as the row buttons below, so the columns line up.
        content.spawn((
            label(table_line("Level", "Stars", "Best", "Coins"), ROW_TEXT),
            Node {
                padding: UiRect::horizontal(px(24)),
                ..default()
            },
        ));
        let profile = profile.unwrap_or_default();
        for (i, row) in rows.iter().enumerate() {
            let text = row_text(row, &save.0, &profile);
            let action = StatsAction::ShowTopTen(i);
            let mut row = content.spawn((button_with(label(text, ROW_TEXT), action), action));
            // Slimmer than other buttons, so every row fits on the screen.
            row.insert(Node {
                padding: UiRect::axes(px(24), px(6)),
                border_radius: BorderRadius::all(px(8)),
                ..default()
            });
            if i == view.last_row {
                row.insert(DefaultFocus);
            }
        }
    });
}

fn on_action(action: On<StatsAction>, save: Res<Save>, mut view: ResMut<StatsView>) {
    let count = save.0.profiles.len().max(1);
    match *action.event() {
        StatsAction::PrevProfile => view.profile = (view.profile + count - 1) % count,
        StatsAction::NextProfile => view.profile = (view.profile + 1) % count,
        StatsAction::ShowTopTen(i) => {
            view.top_ten = Some(i);
            view.last_row = i;
        }
        StatsAction::CloseTopTen => view.top_ten = None,
    }
}

/// Q/E or the shoulder buttons cycle profiles; Esc/East closes a top ten, else goes back.
fn stats_keys(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    gamepads: Query<&Gamepad>,
    view: Res<StatsView>,
    mut commands: Commands,
) {
    let pressed = |key: KeyCode, button: GamepadButton| {
        keys.as_ref().is_some_and(|keys| keys.just_pressed(key))
            || gamepads.iter().any(|pad| pad.just_pressed(button))
    };
    if pressed(KeyCode::KeyQ, GamepadButton::LeftTrigger) {
        commands.trigger(StatsAction::PrevProfile);
    } else if pressed(KeyCode::KeyE, GamepadButton::RightTrigger) {
        commands.trigger(StatsAction::NextProfile);
    } else if pressed(KeyCode::Escape, GamepadButton::East) {
        if view.top_ten.is_some() {
            commands.trigger(StatsAction::CloseTopTen);
        } else {
            commands.trigger(ShowScreen(MenuScreen::LevelSelect));
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::ui_widgets::{Activate, ScrollArea};

    use super::*;
    use crate::{
        progress::{StarGoals, level_key},
        save::Save,
        state::MenuScreen,
    };

    fn stats_app(profiles: &[&str]) -> App {
        let mut app =
            super::super::tests::app_with_levels(&["a.map", "b.map", "c.map", "d.map"], profiles);
        app.world_mut()
            .resource_mut::<NextState<MenuScreen>>()
            .set(MenuScreen::Stats);
        app.update();
        app.update();
        app
    }

    fn text_of<M: Component>(app: &mut App) -> String {
        app.world_mut()
            .query_filtered::<&Text, With<M>>()
            .single(app.world())
            .expect("one text with that marker")
            .0
            .clone()
    }

    #[test]
    fn stats_total_counts_every_star() {
        let mut app =
            super::super::tests::app_with_levels(&["a.map", "b.map", "c.map", "d.map"], &["Sam"]);
        {
            let mut save = app.world_mut().resource_mut::<Save>();
            // Coins (0 needed) and the easy time: 2 stars on each of two levels.
            let goals = StarGoals {
                coins: 0,
                time: 10.0,
                time_hard: 50.0,
            };
            for file in ["a.map", "b.map"] {
                let key = level_key(crate::minigames::MiniGameKind::Original, file);
                save.0.record_win(&key, "Sam", goals, 20.0, 0);
            }
        }
        app.world_mut()
            .resource_mut::<NextState<MenuScreen>>()
            .set(MenuScreen::Stats);
        app.update();
        app.update();
        assert!(
            text_of::<StatsTotal>(&mut app).contains("4 / 12"),
            "{}",
            text_of::<StatsTotal>(&mut app)
        );
    }

    #[test]
    fn stats_show_time_taken() {
        let mut app = super::super::tests::app_with_levels(&["a.map", "b.map"], &["Sam"]);
        {
            let mut save = app.world_mut().resource_mut::<Save>();
            let key = level_key(crate::minigames::MiniGameKind::Original, "a.map");
            save.0
                .record_win(&key, "Sam", StarGoals::default(), 20.0, 0);
        }
        app.world_mut()
            .resource_mut::<NextState<MenuScreen>>()
            .set(MenuScreen::Stats);
        app.update();
        app.update();
        let texts: Vec<String> = app
            .world_mut()
            .query::<&Text>()
            .iter(app.world())
            .map(|text| text.0.clone())
            .collect();
        // 60 s allowed, 20 s left: 40 s taken.
        assert!(texts.iter().any(|t| t.contains("40.0 s")), "{texts:?}");
        assert!(!texts.iter().any(|t| t.contains("20.0 s")), "{texts:?}");
    }

    #[test]
    fn stats_show_putt() {
        let mut app = super::super::tests::app_with_putt(&["Ana", "Bo"]);
        {
            let save = &mut app.world_mut().resource_mut::<Save>().0;
            save.record_hole("putt/02_y.map", "Ana", 3, 2, true);
            save.record_course("01_x.map+02_y.map", "Bo", 6);
            save.record_course("01_x.map+02_y.map", "Ana", 4);
        }
        app.world_mut().trigger(ShowScreen(MenuScreen::Stats));
        app.update();
        app.update();
        let texts = |app: &mut App| -> Vec<String> {
            let mut query = app.world_mut().query::<&Text>();
            query.iter(app.world()).map(|text| text.0.clone()).collect()
        };
        let squeeze = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
        let has = |texts: &[String], wanted: &str| {
            assert!(
                texts.iter().any(|text| squeeze(text) == wanted),
                "no {wanted:?} in {texts:?}"
            );
        };
        let table = texts(&mut app);
        has(&table, &format!("X {} -", stars_text([false; 3])));
        has(&table, &format!("Y {} 2 (par 3)", stars_text([true; 3])));
        has(&table, "Putt course 4 (par 5)");
        has(&table, "3 / 9 stars");
        // Any putt row opens the course's top ten: here the first hole (row 1).
        for row in [1, 3] {
            app.world_mut().trigger(StatsAction::ShowTopTen(row));
            app.update();
            app.update();
            let shown = texts(&mut app);
            has(&shown, "1. Ana 4 strokes");
            has(&shown, "2. Bo 6 strokes");
        }
    }

    #[test]
    fn the_stats_list_scrolls() {
        let mut app = stats_app(&["Ana"]);
        let mut lists = app
            .world_mut()
            .query_filtered::<(&Node, &Children), (With<StatsContent>, With<ScrollArea>)>();
        let (node, rows) = lists.single(app.world()).expect("a scrolling list");
        assert_eq!(node.overflow, Overflow::scroll_y());
        assert_eq!(rows.len(), 5, "the heading and four levels");
    }

    #[test]
    fn stats_cycles_through_profiles() {
        let mut app = stats_app(&["Ana", "Bo"]);
        assert!(text_of::<StatsProfile>(&mut app).contains("Ana"));
        let next = app
            .world_mut()
            .query::<(Entity, &StatsAction)>()
            .iter(app.world())
            .find(|(_, action)| **action == StatsAction::NextProfile)
            .map(|(entity, _)| entity)
            .expect("a Next profile button");
        for expected in ["Bo", "Ana"] {
            app.world_mut().trigger(Activate { entity: next });
            app.update();
            app.update();
            assert!(text_of::<StatsProfile>(&mut app).contains(expected));
        }
    }
}
