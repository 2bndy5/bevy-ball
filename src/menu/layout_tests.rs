//! Whether the menu fits its window: these run Bevy's real UI layout, with the real font, but
//! draw nothing.
use bevy::{
    input_focus::InputFocus,
    prelude::*,
    ui_widgets::ScrollArea,
    window::{PrimaryWindow, WindowResized},
};

use super::{
    ShowScreen,
    frame::{FrameFooter, FrameHeader},
    game_page::LevelButton,
    tests::{menu_app, open_page, settle},
};
use crate::{
    minigames::MiniGameKind::{Original, Putt},
    state::MenuScreen,
};

/// A phone both ways up, and a desktop window.
pub(super) const SIZES: [(u32, u32); 3] = [(390, 844), (844, 390), (1280, 720)];
/// As wide as a name gets.
pub(super) const LONG_NAME: &str = "WWWWWWWWWWWW";

pub(super) fn resize(app: &mut App, (width, height): (u32, u32)) {
    let (width, height) = (width as f32, height as f32);
    let mut windows = app
        .world_mut()
        .query_filtered::<(Entity, &mut Window), With<PrimaryWindow>>();
    let (entity, mut window) = windows.single_mut(app.world_mut()).expect("a window");
    window.resolution.set(width, height);
    // The windowing system isn't running here; it would announce this to the camera.
    app.world_mut().write_message(WindowResized {
        window: entity,
        width,
        height,
    });
    // One update for the scale, one for the layout, and one for text to settle.
    for _ in 0..3 {
        app.update();
    }
}

/// The menu with as many levels as the game has, in a window of this size.
pub(super) fn laid_out(size: (u32, u32), profiles: &[&str]) -> App {
    let mut app = menu_app(
        true,
        &[
            "01_first_roll.map",
            "02_narrow_bridge.map",
            "03_ramp_up.map",
            "04_corner.map",
        ],
        &[
            "01_straight_putt.map",
            "02_dogleg.map",
            "03_over_the_hill.map",
            "04_watermill.map",
            "05_windmill.map",
            "06_tunnels.map",
            "07_the_works.map",
        ],
        profiles,
    );
    resize(&mut app, size);
    app
}

/// A node's box in the window, in pixels.
fn rect(node: &ComputedNode, place: &UiGlobalTransform) -> Rect {
    Rect::from_center_size(place.translation, node.size())
}

/// Checks the screen that's showing: nothing sticks out sideways, the header and footer are in
/// the window, and buttons are big enough to tap.
pub(super) fn assert_fits(app: &mut App, (width, height): (u32, u32), what: &str) {
    let window = Rect::new(-0.5, -0.5, width as f32 + 0.5, height as f32 + 0.5);
    let mut nodes = app.world_mut().query::<(
        Entity,
        &ComputedNode,
        &UiGlobalTransform,
        Option<&Text>,
        Has<bevy::ui_widgets::Button>,
        Has<FrameHeader>,
        Has<FrameFooter>,
    )>();
    let mut seen = 0;
    for (entity, node, place, text, button, header, footer) in nodes.iter(app.world()) {
        let rect = rect(node, place);
        let what = format!("{what} at {width}x{height}: {entity} {text:?} {rect:?}");
        assert!(
            rect.min.x >= window.min.x && rect.max.x <= window.max.x,
            "too wide: {what}"
        );
        if header || footer {
            assert!(
                rect.min.y >= window.min.y && rect.max.y <= window.max.y,
                "off screen: {what}"
            );
        }
        if button {
            assert!(
                rect.height() >= 43.0 || width.min(height) < 390,
                "too small: {what}"
            );
            seen += 1;
        }
    }
    assert!(seen > 0, "no buttons: {what}");
}

#[test]
fn home_and_pages_fit() {
    for size in SIZES {
        let mut app = laid_out(size, &[LONG_NAME]);
        assert_fits(&mut app, size, "Home");
        for kind in [Original, Putt] {
            open_page(&mut app, kind);
            app.update();
            assert_fits(&mut app, size, kind.name());
        }
    }
}

/// How many level tiles are on the first line.
fn columns(app: &mut App) -> usize {
    let mut tiles = app
        .world_mut()
        .query_filtered::<&UiGlobalTransform, With<LevelButton>>();
    let tops: Vec<f32> = tiles.iter(app.world()).map(|at| at.translation.y).collect();
    let first = tops.iter().copied().fold(f32::MAX, f32::min);
    tops.iter()
        .filter(|top| (**top - first).abs() < 1.0)
        .count()
}

#[test]
fn turning_the_phone_reflows() {
    let mut app = laid_out((390, 844), &["Sam"]);
    open_page(&mut app, Original);
    app.update();
    assert_eq!(columns(&mut app), 1);
    let focus = app.world().resource::<InputFocus>().get();
    assert!(focus.is_some());
    resize(&mut app, (844, 390));
    assert!(columns(&mut app) > 1);
    assert_eq!(app.world().resource::<InputFocus>().get(), focus);
    assert_fits(&mut app, (844, 390), "Original, turned");
}

#[test]
fn a_long_page_scrolls_between_header_and_footer() {
    let mut app = laid_out((844, 390), &["Sam"]);
    open_page(&mut app, Putt);
    app.update();
    let mut lists = app
        .world_mut()
        .query_filtered::<&ComputedNode, With<ScrollArea>>();
    let list = lists.single(app.world()).expect("one list");
    assert!(list.content_size().y > list.size().y, "nothing to scroll");
}

#[test]
fn the_scale_follows_the_state() {
    use super::{BackToMenu, PlayLevel};
    let mut app = laid_out((390, 844), &["Sam"]);
    assert_eq!(app.world().resource::<UiScale>().0, 0.8125);
    app.world_mut()
        .trigger(PlayLevel(crate::level::CurrentLevel {
            mini_game: Original,
            index: 0,
        }));
    settle(&mut app);
    assert_eq!(
        app.world().resource::<UiScale>().0,
        crate::ui::ui_scale_for(390.0, 844.0)
    );
    app.world_mut().trigger(BackToMenu);
    settle(&mut app);
    assert_eq!(app.world().resource::<UiScale>().0, 0.8125);
    app.world_mut().trigger(ShowScreen(MenuScreen::Stats));
    settle(&mut app);
}

/// Eight profiles, the first with the longest name possible.
fn many() -> [&'static str; 8] {
    [LONG_NAME, "Al", "Bo", "Cy", "Di", "Ed", "Flo", "Gus"]
}

#[test]
fn every_other_screen_fits() {
    use super::{party::PartyAction, profiles::ProfileAction, stats::StatsAction};
    use crate::{progress::StarGoals, save::Save};
    for size in SIZES {
        let mut app = laid_out(size, &many());
        {
            let save = &mut app.world_mut().resource_mut::<Save>().0;
            for i in 0..10 {
                // Slow runs have the longest times.
                let left = i as f32 / 10.0;
                save.record_win(
                    "original/01_first_roll.map",
                    LONG_NAME,
                    StarGoals::default(),
                    left,
                    10,
                );
                save.record_hole("putt/02_dogleg.map", LONG_NAME, 3, 10, true);
            }
        }
        for kind in [Original, Putt] {
            open_page(&mut app, kind);
            app.world_mut().trigger(ShowScreen(MenuScreen::Stats));
            settle(&mut app);
            app.update();
            assert_fits(&mut app, size, "Stats");
            app.world_mut().trigger(StatsAction::ShowTopTen(0));
            settle(&mut app);
            app.update();
            assert_fits(&mut app, size, "A top ten");
        }
        app.world_mut().trigger(ShowScreen(MenuScreen::Profiles));
        settle(&mut app);
        app.update();
        assert_fits(&mut app, size, "Profiles");
        app.world_mut().trigger(ProfileAction::Delete(0));
        settle(&mut app);
        app.update();
        assert_fits(&mut app, size, "Deleting a profile");
        app.world_mut().trigger(ShowScreen(MenuScreen::Party));
        settle(&mut app);
        app.world_mut().trigger(PartyAction::Toggle(1));
        settle(&mut app);
        app.update();
        assert_fits(&mut app, size, "Party");
    }
}

#[test]
fn long_lists_scroll_to_the_focus() {
    use super::{party::PartyAction, profiles::ProfileAction};
    let size = (844, 390);
    let mut app = laid_out(size, &many());
    app.world_mut()
        .resource_mut::<bevy::input_focus::InputFocusVisible>()
        .0 = true;
    for screen in [MenuScreen::Profiles, MenuScreen::Party] {
        app.world_mut().trigger(ShowScreen(screen));
        settle(&mut app);
        app.update();
        let last = if screen == MenuScreen::Party {
            let mut rows = app.world_mut().query::<(Entity, &PartyAction)>();
            let wanted = PartyAction::Toggle(7);
            rows.iter(app.world())
                .find(|(_, action)| **action == wanted)
                .map(|row| row.0)
        } else {
            let mut rows = app.world_mut().query::<(Entity, &ProfileAction)>();
            let wanted = ProfileAction::Select(7);
            rows.iter(app.world())
                .find(|(_, action)| **action == wanted)
                .map(|row| row.0)
        }
        .expect("the last profile's row");
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(last, bevy::input_focus::FocusCause::Navigated);
        for _ in 0..3 {
            app.update();
        }
        let mut lists = app
            .world_mut()
            .query_filtered::<(&ComputedNode, &UiGlobalTransform), With<ScrollArea>>();
        let (node, place) = lists.single(app.world()).expect("one list");
        let list = rect(node, place);
        let row = app.world().entity(last);
        let row = rect(
            row.get::<ComputedNode>().unwrap(),
            row.get::<UiGlobalTransform>().unwrap(),
        );
        assert!(
            row.min.y >= list.min.y - 1.0 && row.max.y <= list.max.y + 1.0,
            "{screen:?}: {row:?} outside {list:?}"
        );
    }
}

/// Checks that nothing showing sticks out sideways. For the screens in a game, which are drawn
/// smaller than the menu on a phone (see `ui_scale_for`), so their buttons are too.
fn assert_fits_sideways(app: &mut App, width: u32, what: &str) {
    // The menu's camera is gone, and the game's comes with the level, which tests don't load.
    app.world_mut().spawn(Camera2d);
    for _ in 0..3 {
        app.update();
    }
    let mut nodes = app
        .world_mut()
        .query::<(&ComputedNode, &UiGlobalTransform, Option<&Text>)>();
    for (node, place, text) in nodes.iter(app.world()) {
        let rect = rect(node, place);
        assert!(
            rect.min.x >= -0.5 && rect.max.x <= width as f32 + 0.5,
            "too wide: {what} at {width}: {text:?} {rect:?}"
        );
    }
}

#[test]
fn results_fit() {
    use crate::{
        minigames::original::{LevelGoals, OriginalPhase, Run, RunState},
        progress::StarGoals,
    };
    for size in SIZES {
        for won in [true, false] {
            let mut app = laid_out(size, &[LONG_NAME]);
            super::tests::playing(&mut app);
            app.insert_resource(LevelGoals(StarGoals::default()));
            let mut run = RunState::new(600.0, 0);
            if won {
                run.reach_goal();
            } else {
                run.fall();
            }
            app.insert_resource(Run(run));
            app.world_mut()
                .resource_mut::<NextState<OriginalPhase>>()
                .set(OriginalPhase::Results);
            settle(&mut app);
            let what = if won { "Won" } else { "Lost" };
            assert_eq!(
                *app.world().resource::<State<OriginalPhase>>().get(),
                OriginalPhase::Results
            );
            assert_fits_sideways(&mut app, size.0, what);
        }
    }
}

#[test]
fn putt_scorecards_fit() {
    use crate::minigames::putt::{PuttPhase, PuttRound, StartCourse, round::Round};
    for size in SIZES {
        let mut app = laid_out(size, &[LONG_NAME, "Al"]);
        app.insert_resource(crate::party::Party {
            members: [LONG_NAME, "Al"]
                .map(|name| crate::party::Member {
                    profile: name.into(),
                    device: crate::party::Device::Any,
                })
                .into(),
            current: 0,
        });
        app.world_mut().trigger(StartCourse);
        settle(&mut app);
        app.insert_resource(PuttRound(Round::new(2, vec![3; 7])));
        app.world_mut()
            .resource_mut::<NextState<PuttPhase>>()
            .set(PuttPhase::Scorecard);
        settle(&mut app);
        assert_eq!(
            *app.world().resource::<State<PuttPhase>>().get(),
            PuttPhase::Scorecard
        );
        assert_fits_sideways(&mut app, size.0, "Scorecard");
        // A line that wraps would break the columns.
        let scale = app.world().resource::<UiScale>().0;
        let mut texts = app.world_mut().query::<(&ComputedNode, &Text)>();
        let mut height = |start: &str| {
            texts
                .iter(app.world())
                .find(|(_, text)| text.0.starts_with(start))
                .map(|(node, _)| node.size().y)
                .expect("a line of the card")
        };
        // "Al" is short, but every line is padded to the same length.
        for line in ["Hole  ", LONG_NAME, "Al  "] {
            let height = height(line);
            // One line is about 1.2 times the text size of 26.
            assert!(
                height < 26.0 * 1.8 * scale,
                "wraps at {size:?}: {line} {height}"
            );
        }
    }
}
