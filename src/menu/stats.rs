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
    hud::format_elapsed,
    level::{LevelSet, LevelSets, display_name},
    minigames::MiniGameKind,
    progress::{level_key, star_count},
    save::Save,
    state::MenuScreen,
    ui::{ButtonRole, DefaultFocus, button, label, stars_text},
};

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

/// Every level, in level-select order.
fn all_levels(sets: &LevelSets, set_assets: &Assets<LevelSet>) -> Vec<(MiniGameKind, String)> {
    MiniGameKind::ALL
        .into_iter()
        .filter_map(|kind| Some((kind, set_assets.get(sets.0.get(&kind)?)?)))
        .flat_map(|(kind, set)| set.levels.iter().map(move |file| (kind, file.clone())))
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
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(6),
                    // On a short screen the table is cut off at the bottom so Back stays on
                    // screen (see the profiles list).
                    min_height: px(0),
                    overflow: Overflow::clip_y(),
                    ..default()
                },
            ),
            (
                button("Back  (Esc)", ShowScreen(MenuScreen::LevelSelect)),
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
    let levels = match (&sets, &set_assets) {
        (Some(sets), Some(set_assets)) => all_levels(sets, set_assets),
        _ => Vec::new(),
    };
    let profile = save.0.profiles.get(view.profile).cloned();
    let record = |kind: MiniGameKind, file: &str| {
        let profile = profile.as_ref()?;
        save.0
            .levels
            .get(&level_key(kind, file))?
            .per_profile
            .get(profile)
    };

    let time_limit =
        |kind: MiniGameKind, file: &str| save.0.levels.get(&level_key(kind, file))?.time_limit;

    let earned: u32 = levels
        .iter()
        .filter_map(|(kind, file)| record(*kind, file))
        .map(|record| star_count(record.stars))
        .sum();
    for mut text in &mut profile_text {
        text.0 = profile.clone().unwrap_or_else(|| "No profiles".into());
    }
    for mut text in &mut total_text {
        text.0 = format!("{earned} / {} stars", levels.len() * 3);
    }

    commands.entity(content).despawn_related::<Children>();
    commands.entity(content).with_children(|content| {
        if let Some((kind, file)) = view.top_ten.and_then(|i| levels.get(i)) {
            content.spawn(label(format!("Top ten: {}", display_name(file)), 28.0));
            let top_ten = save
                .0
                .levels
                .get(&level_key(*kind, file))
                .map(|level| (level.top_ten.clone(), level.time_limit))
                .unwrap_or_default();
            let (top_ten, time_limit) = top_ten;
            if top_ten.is_empty() {
                content.spawn(label("Nobody has won this level yet.", 22.0));
            }
            for (i, entry) in top_ten.iter().enumerate() {
                content.spawn(label(
                    format!(
                        "{:>2}. {:<12} {}* {:>7}  {} coins",
                        i + 1,
                        entry.profile,
                        entry.stars,
                        format_elapsed(time_limit, entry.time_left),
                        entry.coins
                    ),
                    22.0,
                ));
            }
            content.spawn((
                action_button("Close", StatsAction::CloseTopTen),
                ButtonRole::Menu,
                DefaultFocus,
            ));
            return;
        }
        // Same size and side padding as the row buttons below, so the columns line up.
        content.spawn((
            label(
                format!("{:<14} {:<9} {:>9}  {}", "Level", "Stars", "Best", "Coins"),
                26.0,
            ),
            Node {
                padding: UiRect::horizontal(px(24)),
                ..default()
            },
        ));
        for (i, (kind, file)) in levels.iter().enumerate() {
            let row = match record(*kind, file) {
                Some(record) => format!(
                    "{:<14} {:<9} {:>9}  {:<5}",
                    display_name(file),
                    stars_text(record.stars),
                    format_elapsed(time_limit(*kind, file), record.best_time_left),
                    record.most_coins
                ),
                None => format!(
                    "{:<14} {:<9} {:>9}  {:<5}",
                    display_name(file),
                    stars_text([false; 3]),
                    "-",
                    "-"
                ),
            };
            let mut row = content.spawn(action_button(row, StatsAction::ShowTopTen(i)));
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
    use bevy::ui_widgets::Activate;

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
            save.0.note_time_limit(&key, 60.0);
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
