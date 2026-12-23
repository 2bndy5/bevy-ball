//! A mini-game's stats: stars, bests and top tens, per profile.
//!
//! Below the header, the profile's name and stars between Prev and Next; then either a table of
//! the levels (press a row to see that level's top ten) or one level's top ten with a Close
//! button. [`MenuGame`] says which mini-game.
//!
//! As on the profiles screen, the table/top-ten area is rebuilt whenever what it shows
//! changes; the buttons around it stay put so focus doesn't jump while cycling profiles.
use bevy::{ecs::relationship::RelatedSpawner, prelude::*};

use super::{
    MenuGame,
    frame::{Header, spawn_frame},
};
use crate::{
    hud::format_elapsed,
    icons,
    level::{LevelEntry, LevelRules, LevelSet, LevelSets},
    minigames::MiniGameKind,
    progress::{SaveData, Stars, course_key, level_key, star_count},
    save::Save,
    state::MenuScreen,
    ui::{
        BUTTON_HEIGHT, ButtonRole, DefaultFocus, button, button_sized, icon_button, label,
        star_total, stars_text, with_icon,
    },
};

/// The table's text size.
const ROW_TEXT: f32 = 20.0;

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
pub(super) struct StatsView {
    /// Index into `SaveData::profiles`.
    profile: usize,
    top_ten: Option<usize>,
    /// The row to focus when the table comes back after closing a top ten.
    last_row: usize,
}

impl StatsView {
    pub(super) fn top_ten_open(&self) -> bool {
        self.top_ten.is_some()
    }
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

/// The table's rows: the mini-game's levels in order, and for putt the course.
fn all_rows(kind: MiniGameKind, levels: &[LevelEntry]) -> Vec<StatsRow> {
    let course = (kind == MiniGameKind::Putt && !levels.is_empty()).then(|| {
        let files: Vec<&str> = levels.iter().map(|hole| hole.file.as_str()).collect();
        let par = levels.iter().filter_map(LevelEntry::par).sum();
        StatsRow::Course(course_key(&files), par)
    });
    levels
        .iter()
        .map(|entry| StatsRow::Level(kind, entry.clone()))
        .chain(course)
        .collect()
}

/// One line of the table: title, stars, best, and (not for putt) coins.
struct Cells {
    title: String,
    stars: String,
    best: String,
    coins: Option<String>,
}

/// Lays a line of the table out. Every column but the first has a set width, so they line up
/// from row to row; the title gets the rest.
fn table_line(cells: Cells) -> impl Bundle {
    (
        Node {
            width: percent(100),
            column_gap: px(8),
            align_items: AlignItems::Center,
            ..default()
        },
        Children::spawn(SpawnWith(move |row: &mut RelatedSpawner<ChildOf>| {
            let mut cell = |text: String, width: Val, grow: f32, justify: Justify| {
                row.spawn((
                    label(text, ROW_TEXT),
                    TextLayout::justify(justify),
                    Node {
                        width,
                        flex_grow: grow,
                        flex_shrink: 0.0,
                        ..default()
                    },
                ));
            };
            cell(cells.title, auto(), 1.0, Justify::Left);
            cell(cells.stars, px(84), 0.0, Justify::Left);
            // Putt's "24 (par 21)" is longer, but putt has no coins.
            let best = if cells.coins.is_some() { 110 } else { 136 };
            cell(cells.best, px(best), 0.0, Justify::Right);
            if let Some(coins) = cells.coins {
                cell(coins, px(36), 0.0, Justify::Right);
            }
        })),
    )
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

/// A row's line for `profile`.
fn row_cells(row: &StatsRow, save: &SaveData, profile: &str) -> Cells {
    let strokes = |strokes: Option<u32>, par: u32| {
        strokes.map_or("-".to_string(), |strokes| format!("{strokes} (par {par})"))
    };
    let (kind, entry) = match row {
        StatsRow::Course(key, par) => {
            let best = save.putt.courses.get(key).and_then(|c| c.best.get(profile));
            return Cells {
                title: "Whole course".into(),
                stars: String::new(),
                best: strokes(best.copied(), *par),
                coins: None,
            };
        }
        StatsRow::Level(kind, entry) => (*kind, entry),
    };
    let key = level_key(kind, &entry.file);
    let (best, coins) = match &entry.rules {
        LevelRules::Putt { par } => {
            let mine = save.putt.holes.get(&key).and_then(|hole| hole.get(profile));
            (
                strokes(mine.and_then(|mine| mine.fewest_strokes), *par),
                None,
            )
        }
        LevelRules::Tilt(rules) => {
            let mine = save
                .levels
                .get(&key)
                .and_then(|level| level.per_profile.get(profile));
            let best = mine.map_or("-".into(), |mine| {
                format_elapsed(rules.time_limit, mine.best_time_left)
            });
            let coins = mine.map_or("-".into(), |mine| mine.most_coins.to_string());
            (best, Some(coins))
        }
    };
    Cells {
        title: entry.title.clone(),
        stars: stars_text(row_stars(row, save, profile)),
        best,
        coins,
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
                    "{:>2}. {:<12} {} {:>7}  {} {}",
                    i + 1,
                    entry.profile,
                    star_total(entry.stars),
                    format_elapsed(time_limit, entry.time_left),
                    entry.coins,
                    icons::COIN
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
            (
                format!("Top ten: whole course (par {par})"),
                lines.collect(),
            )
        }
    }
}

fn action_button(text: impl Into<String>, action: StatsAction) -> impl Bundle {
    (button(text, action), action)
}

fn arrow(icon: char, action: StatsAction) -> impl Bundle {
    (icon_button(icon, action), action, ButtonRole::Menu)
}

fn spawn(
    mut commands: Commands,
    save: Res<Save>,
    game: Res<MenuGame>,
    mut view: ResMut<StatsView>,
) {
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
    let frame = spawn_frame(
        &mut commands,
        MenuScreen::Stats,
        Header {
            title: format!("{} stats", game.0.name()),
            back: true,
            profile: None,
        },
    );
    commands.entity(frame.list).insert(StatsContent);
    let profile = commands
        .spawn((
            Node {
                column_gap: px(16),
                align_items: AlignItems::Center,
                flex_shrink: 0.0,
                ..default()
            },
            children![
                arrow(icons::PREV, StatsAction::PrevProfile),
                (
                    Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        // Room for the longest name, so the arrows don't move between profiles.
                        width: px(200),
                        ..default()
                    },
                    children![
                        (StatsProfile, label("", 26.0)),
                        (StatsTotal, label("", 20.0))
                    ],
                ),
                arrow(icons::NEXT, StatsAction::NextProfile),
            ],
        ))
        .id();
    // Between the header and the list, so it stays put.
    commands.entity(frame.root).insert_children(1, &[profile]);
}

#[allow(clippy::too_many_arguments)]
fn rebuild(
    save: Res<Save>,
    game: Res<MenuGame>,
    view: Res<StatsView>,
    sets: Option<Res<LevelSets>>,
    set_assets: Option<Res<Assets<LevelSet>>>,
    mut contents: Query<(Entity, Ref<StatsContent>, &mut ScrollPosition)>,
    mut profile_text: Query<&mut Text, (With<StatsProfile>, Without<StatsTotal>)>,
    mut total_text: Query<&mut Text, (With<StatsTotal>, Without<StatsProfile>)>,
    mut commands: Commands,
) {
    let Ok((content, marker, mut scroll)) = contents.single_mut() else {
        return;
    };
    if !(marker.is_added() || save.is_changed() || view.is_changed()) {
        return;
    }
    let levels = super::levels_of(game.0, sets.as_deref(), set_assets.as_deref());
    let rows = all_rows(game.0, levels);
    let profile = save.0.profiles.get(view.profile).cloned();
    let earned: u32 = profile.as_ref().map_or(0, |name| {
        rows.iter()
            .map(|row| star_count(row_stars(row, &save.0, name)))
            .sum()
    });
    for mut text in &mut profile_text {
        text.0 = profile.clone().unwrap_or_else(|| "No profiles".into());
    }
    for mut text in &mut total_text {
        text.0 = format!("{earned} / {}", star_total(levels.len() as u32 * 3));
    }

    commands.entity(content).despawn_related::<Children>();
    commands.entity(content).with_children(|content| {
        if let Some(row) = view.top_ten.and_then(|i| rows.get(i)) {
            // It takes the table's place, which may have been scrolled down.
            scroll.0 = Vec2::ZERO;
            let (heading, lines) = top_ten(row, &rows, &save.0);
            content.spawn(label(heading, 24.0));
            if lines.is_empty() {
                content.spawn(label("Nobody has finished this yet.", ROW_TEXT));
            }
            for line in lines {
                content.spawn(label(line, ROW_TEXT));
            }
            content.spawn((
                action_button(with_icon(icons::CLOSE, "Close"), StatsAction::CloseTopTen),
                ButtonRole::Menu,
                DefaultFocus,
            ));
            return;
        }
        let table = Node {
            width: percent(100),
            max_width: px(720),
            flex_shrink: 0.0,
            align_items: AlignItems::Center,
            padding: UiRect::axes(px(16), px(6)),
            ..default()
        };
        // The same side padding as the row buttons below, so the columns line up.
        content.spawn((
            table.clone(),
            children![table_line(Cells {
                title: if game.0 == MiniGameKind::Putt {
                    "Hole"
                } else {
                    "Level"
                }
                .into(),
                stars: "Stars".into(),
                best: "Best".into(),
                coins: (game.0 == MiniGameKind::Original).then(|| icons::COIN.into()),
            })],
        ));
        let profile = profile.unwrap_or_default();
        for (i, row) in rows.iter().enumerate() {
            let action = StatsAction::ShowTopTen(i);
            let line = table_line(row_cells(row, &save.0, &profile));
            let mut row = content.spawn((
                button_sized(
                    line,
                    action,
                    Node {
                        min_height: px(BUTTON_HEIGHT),
                        border_radius: BorderRadius::all(px(8)),
                        ..table.clone()
                    },
                ),
                action,
            ));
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

/// Q/E or the shoulder buttons cycle profiles.
fn stats_keys(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    gamepads: Query<&Gamepad>,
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
    }
}

#[cfg(test)]
mod tests {
    use bevy::ui_widgets::{Activate, ScrollArea};

    use super::*;
    use crate::menu::{
        ShowScreen,
        layout_tests::laid_out,
        tests::{app_with_putt, open_page, settle, texts_in},
    };
    use crate::{
        progress::{StarGoals, level_key},
        save::Save,
        state::MenuScreen,
    };

    /// Opens a mini-game's stats.
    fn open_stats(app: &mut App, kind: MiniGameKind) {
        open_page(app, kind);
        app.world_mut().trigger(ShowScreen(MenuScreen::Stats));
        settle(app);
    }

    /// The table's rows (without its heading), or a top ten's lines, with the text of each
    /// on one line.
    fn lines(app: &mut App) -> Vec<String> {
        let list = app
            .world_mut()
            .query_filtered::<Entity, With<StatsContent>>()
            .single(app.world())
            .expect("the list");
        let children = app.world().get::<Children>(list).expect("rows");
        children
            .iter()
            .skip(1)
            .map(|row| {
                let text = texts_in(app, row);
                text.split_whitespace().collect::<Vec<_>>().join(" ")
            })
            .collect()
    }

    fn stats_app(profiles: &[&str]) -> App {
        let mut app =
            super::super::tests::app_with_levels(&["a.map", "b.map", "c.map", "d.map"], profiles);
        open_stats(&mut app, MiniGameKind::Original);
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
        open_stats(&mut app, MiniGameKind::Original);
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
        open_stats(&mut app, MiniGameKind::Original);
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
    fn stats_show_one_mini_game() {
        let mut app = app_with_putt(&["Ana", "Bo"]);
        {
            let save = &mut app.world_mut().resource_mut::<Save>().0;
            save.record_hole("putt/02_y.map", "Ana", 3, 2, true);
            save.record_course("01_x.map+02_y.map", "Bo", 6);
            save.record_course("01_x.map+02_y.map", "Ana", 4);
        }
        open_stats(&mut app, MiniGameKind::Original);
        assert_eq!(
            lines(&mut app),
            [format!("A {} - -", stars_text([false; 3]))]
        );
        assert_eq!(
            text_of::<StatsTotal>(&mut app),
            format!("0 / {}", star_total(3))
        );

        open_stats(&mut app, MiniGameKind::Putt);
        let table = lines(&mut app);
        assert_eq!(
            table,
            [
                format!("X {} -", stars_text([false; 3])),
                format!("Y {} 2 (par 3)", stars_text([true; 3])),
                "Whole course 4 (par 5)".into(),
            ]
        );
        assert_eq!(
            text_of::<StatsTotal>(&mut app),
            format!("3 / {}", star_total(6))
        );
        // Any row opens the course's top ten.
        for row in [0, 2] {
            app.world_mut().trigger(StatsAction::ShowTopTen(row));
            settle(&mut app);
            let shown = lines(&mut app);
            assert_eq!(&shown[..2], ["1. Ana 4 strokes", "2. Bo 6 strokes"]);
        }
    }

    #[test]
    fn a_top_ten_opens_at_the_top() {
        let mut app = laid_out((844, 390), &["Ana"]);
        open_stats(&mut app, MiniGameKind::Putt);
        app.update();
        let list = app
            .world_mut()
            .query_filtered::<Entity, With<StatsContent>>()
            .single(app.world())
            .unwrap();
        app.world_mut().get_mut::<ScrollPosition>(list).unwrap().0.y = 100.0;
        app.update();
        app.world_mut().trigger(StatsAction::ShowTopTen(5));
        settle(&mut app);
        assert_eq!(app.world().get::<ScrollPosition>(list).unwrap().0.y, 0.0);
        app.world_mut().trigger(StatsAction::CloseTopTen);
        settle(&mut app);
        let focus = app
            .world()
            .resource::<bevy::input_focus::InputFocus>()
            .get();
        assert_eq!(
            app.world().get::<StatsAction>(focus.unwrap()),
            Some(&StatsAction::ShowTopTen(5))
        );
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
