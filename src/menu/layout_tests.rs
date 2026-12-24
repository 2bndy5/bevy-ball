//! Whether the menu fits its window: these run Bevy's real UI layout, with the real font, but
//! draw nothing.
use bevy::{
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
        mouse::MouseButtonInput,
        touch::{TouchInput, TouchPhase},
    },
    input_focus::InputFocus,
    prelude::*,
    text::EditableText,
    ui_widgets::ScrollArea,
    window::{PrimaryWindow, WindowResized},
};

use super::{
    ShowScreen,
    frame::{FrameFooter, FrameHeader},
    game_page::LevelButton,
    profiles::{NameBox, TextPrompt},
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
            "05_hop_to_it.map",
            "06_double_up.map",
            "07_long_jump.map",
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
        // The longer of the two turn orders is showing: there's no gamepad.
        let mut texts = app.world_mut().query::<&Text>();
        let shown = |text: &Text| text.0 == "Turns: One at a time";
        assert!(texts.iter(app.world()).any(shown));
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
        let mut app = laid_out(size, &[LONG_NAME, "Al", "Bo", "Cy"]);
        app.insert_resource(crate::party::Party {
            members: [LONG_NAME, "Al", "Bo", "Cy"]
                .map(|name| crate::party::Member {
                    profile: name.into(),
                    device: crate::party::Device::Any,
                })
                .into(),
            current: 0,
            order: crate::party::TurnOrder::OneAtATime,
        });
        app.world_mut().trigger(StartCourse);
        settle(&mut app);
        app.insert_resource(PuttRound(Round::new(4, vec![3; 7])));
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
            // One line is about 1.2 times the text size of 24.
            assert!(
                height < 24.0 * 1.8 * scale,
                "wraps at {size:?}: {line} {height}"
            );
        }
    }
}

/// A press or release of a key, sent the way the windowing system does, so that whatever
/// listens for keys gets it.
fn key(app: &mut App, key_code: KeyCode, logical_key: Key, state: ButtonState) {
    let window = window(app);
    app.world_mut().write_message(KeyboardInput {
        key_code,
        logical_key,
        state,
        text: None,
        repeat: false,
        window,
    });
    app.update();
}

/// A press or release of the mouse, likewise.
fn click(app: &mut App, state: ButtonState) {
    let input = MouseButtonInput {
        button: MouseButton::Left,
        state,
        window: window(app),
    };
    app.world_mut().write_message(input);
    app.world_mut()
        .write_message(bevy::window::WindowEvent::from(input));
    app.update();
}

fn window(app: &mut App) -> Entity {
    app.world_mut()
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(app.world())
        .expect("a window")
}

/// Two players, asked which controller the first will use.
fn asking() -> App {
    use super::party::PartyAction;
    let mut app = laid_out((844, 390), &["Ana", "Bo"]);
    app.world_mut().spawn(Gamepad::default());
    open_page(&mut app, Putt);
    app.world_mut().trigger(ShowScreen(MenuScreen::Party));
    settle(&mut app);
    app.world_mut().trigger(PartyAction::Toggle(1));
    settle(&mut app);
    app.world_mut().trigger(PartyAction::TeeOff);
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(answers(&app), Some(0));
    app
}

/// How many players have answered, if they're being asked.
fn answers(app: &App) -> Option<usize> {
    app.world().resource::<super::party::PartySetup>().answers()
}

#[test]
fn enter_and_space_answer_the_controller_question() {
    for (code, logical) in [(KeyCode::Enter, Key::Enter), (KeyCode::Space, Key::Space)] {
        let mut app = asking();
        key(&mut app, code, logical.clone(), ButtonState::Pressed);
        key(&mut app, code, logical, ButtonState::Released);
        assert_eq!(answers(&app), Some(1), "{code:?}");
    }
}

#[test]
fn clicking_back_does_not_answer_the_controller_question() {
    let mut app = asking();
    // Ana answers with a key; Bo clicks Back.
    key(
        &mut app,
        KeyCode::KeyX,
        Key::Character("x".into()),
        ButtonState::Pressed,
    );
    key(
        &mut app,
        KeyCode::KeyX,
        Key::Character("x".into()),
        ButtonState::Released,
    );
    assert_eq!(answers(&app), Some(1));
    let window = window(&mut app);
    // On the Back arrow, at the top left.
    let moved = CursorMoved {
        window,
        position: Vec2::new(35.0, 35.0),
        delta: None,
    };
    app.world_mut().write_message(moved.clone());
    app.world_mut()
        .write_message(bevy::window::WindowEvent::from(moved));
    app.update();
    app.update();
    click(&mut app, ButtonState::Pressed);
    click(&mut app, ButtonState::Released);
    app.update();
    assert_eq!(answers(&app), None, "back to the players");
    assert!(
        app.world().get_resource::<crate::party::Party>().is_none(),
        "the course must not start"
    );
}

#[test]
fn putt_bests_stay_on_one_line() {
    use crate::save::Save;
    let mut app = laid_out((390, 844), &["Ana"]);
    let holes: Vec<String> = {
        let sets = app.world().resource::<crate::level::LevelSets>();
        let assets = app.world().resource::<Assets<crate::level::LevelSet>>();
        super::levels_of(Putt, Some(sets), Some(assets))
            .iter()
            .map(|hole| hole.file.clone())
            .collect()
    };
    let course = crate::progress::course_key(&holes.iter().map(String::as_str).collect::<Vec<_>>());
    let save = &mut app.world_mut().resource_mut::<Save>().0;
    save.record_course(&course, "Ana", 24);
    open_page(&mut app, Putt);
    app.world_mut().trigger(ShowScreen(MenuScreen::Stats));
    settle(&mut app);
    app.update();
    let scale = app.world().resource::<UiScale>().0;
    let mut texts = app.world_mut().query::<(&ComputedNode, &Text)>();
    let (node, text) = texts
        .iter(app.world())
        .find(|(_, text)| text.0.starts_with("24 (par"))
        .expect("the course's best");
    assert!(
        node.size().y < 20.0 * 1.8 * scale,
        "{} wraps: {}",
        text.0,
        node.size().y
    );
}

#[test]
fn profiles_opens_with_the_active_one_in_view() {
    use super::profiles::ProfileAction;
    use crate::save::Save;
    let mut app = laid_out((844, 390), &many());
    app.world_mut().resource_mut::<Save>().0.active_profile = Some("Gus".into());
    app.world_mut().trigger(ShowScreen(MenuScreen::Profiles));
    settle(&mut app);
    for _ in 0..3 {
        app.update();
    }
    let mut lists = app
        .world_mut()
        .query_filtered::<(&ComputedNode, &UiGlobalTransform), With<ScrollArea>>();
    let (node, place) = lists.single(app.world()).expect("one list");
    let list = rect(node, place);
    let mut rows = app
        .world_mut()
        .query::<(&ProfileAction, &ComputedNode, &UiGlobalTransform)>();
    let (_, node, place) = rows
        .iter(app.world())
        .find(|(action, ..)| **action == ProfileAction::Select(7))
        .expect("the last profile's row");
    let row = rect(node, place);
    assert!(row.max.y <= list.max.y + 1.0, "{row:?} outside {list:?}");
}

/// Touches the middle of the name box and lets go, sent the way the windowing system does.
fn tap_name_box(app: &mut App) {
    let position = app
        .world_mut()
        .query_filtered::<&UiGlobalTransform, With<NameBox>>()
        .single(app.world())
        .expect("a name box")
        .translation;
    let window = window(app);
    for phase in [TouchPhase::Started, TouchPhase::Ended] {
        let touch = TouchInput {
            phase,
            position,
            window,
            force: None,
            id: 1,
        };
        app.world_mut().write_message(touch);
        app.world_mut()
            .write_message(bevy::window::WindowEvent::from(touch));
        app.update();
    }
    for _ in 0..3 {
        app.update();
    }
}

fn typed(app: &mut App) -> String {
    app.world_mut()
        .query_filtered::<&EditableText, With<NameBox>>()
        .single(app.world())
        .expect("a name box")
        .value()
        .to_string()
}

/// The profiles screen at phone size, where the pop-up gives this answer.
fn prompting(answer: fn(&str, &str) -> Option<String>) -> App {
    let mut app = laid_out((390, 844), &["Ana"]);
    app.insert_resource(TextPrompt(answer));
    app.world_mut().trigger(ShowScreen(MenuScreen::Profiles));
    settle(&mut app);
    app.update();
    app
}

#[test]
fn a_name_typed_in_the_prompt_is_added() {
    use crate::save::Save;
    let mut app = prompting(|_, _| Some("Zoë".into()));
    tap_name_box(&mut app);
    let save = &app.world().resource::<Save>().0;
    assert_eq!(save.profiles, ["Ana", "Zoë"]);
    assert_eq!(save.active_profile.as_deref(), Some("Zoë"));
    assert_eq!(super::tests::screen(&app), MenuScreen::Home);
}

#[test]
fn a_refused_name_stays_to_be_corrected() {
    use super::profiles::ProfileError;
    use crate::save::Save;
    // Longer than a name may be; the second time, it's there to shorten.
    let mut app = prompting(|_, so_far| {
        Some(if so_far.is_empty() {
            "Maximiliana the Great".into()
        } else {
            so_far.chars().take(11).collect()
        })
    });
    tap_name_box(&mut app);
    assert_eq!(app.world().resource::<Save>().0.profiles, ["Ana"]);
    assert_eq!(typed(&mut app), "Maximiliana the Great");
    let drawn = app
        .world_mut()
        .query_filtered::<&bevy::text::TextLayoutInfo, With<NameBox>>()
        .single(app.world())
        .expect("a name box");
    assert!(!drawn.glyphs.is_empty(), "the name isn't drawn");
    let offset = app
        .world_mut()
        .query_filtered::<&EditableText, With<NameBox>>()
        .single(app.world())
        .expect("a name box")
        .viewport
        .offset;
    assert_eq!(offset, Vec2::ZERO, "it shows the start of the name");
    let mut errors = app
        .world_mut()
        .query_filtered::<&Text, With<ProfileError>>();
    let error = &errors.single(app.world()).expect("the error line").0;
    assert!(error.contains("at most"), "{error:?}");
    assert_fits(&mut app, (390, 844), "A refused name");
    tap_name_box(&mut app);
    let save = &app.world().resource::<Save>().0;
    assert_eq!(save.profiles, ["Ana", "Maximiliana"]);
}

#[test]
fn cancelling_the_prompt_changes_nothing() {
    use super::profiles::ProfileError;
    use crate::save::Save;
    let mut app = prompting(|question, _| {
        assert!(question.contains("name"), "{question}");
        None
    });
    tap_name_box(&mut app);
    assert_eq!(app.world().resource::<Save>().0.profiles, ["Ana"]);
    assert_eq!(super::tests::screen(&app), MenuScreen::Profiles);
    let mut errors = app
        .world_mut()
        .query_filtered::<&Text, With<ProfileError>>();
    assert_eq!(errors.single(app.world()).expect("the error line").0, "");
}

#[test]
fn a_mouse_click_types_in_the_box_itself() {
    use crate::save::Save;
    let mut app = prompting(|_, _| Some("Zoë".into()));
    let (entity, place) = app
        .world_mut()
        .query_filtered::<(Entity, &UiGlobalTransform), With<NameBox>>()
        .single(app.world())
        .expect("a name box");
    let position = place.translation;
    let moved = CursorMoved {
        window: window(&mut app),
        position,
        delta: None,
    };
    app.world_mut()
        .write_message(bevy::window::WindowEvent::from(moved));
    app.update();
    app.update();
    click(&mut app, ButtonState::Pressed);
    click(&mut app, ButtonState::Released);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(entity));
    assert_eq!(app.world().resource::<Save>().0.profiles, ["Ana"]);
}

/// Playing "original" in a window of this size, by touch, with a pickup in hand.
fn playing(size: (u32, u32)) -> App {
    use crate::{
        abilities::pickup::Holding,
        ball::Ball,
        level::{CurrentLevel, PickupKind},
        menu::PlayLevel,
        minigames::original::{Run, RunState},
    };
    let mut app = laid_out(size, &["Sam"]);
    app.world_mut().trigger(PlayLevel(CurrentLevel {
        mini_game: Original,
        index: 0,
    }));
    settle(&mut app);
    app.insert_resource(Run(RunState::new(60.0, 3)));
    let mut players = app
        .world_mut()
        .query_filtered::<Entity, With<crate::input::Player>>();
    let player = players.single(app.world()).expect("one player");
    app.world_mut().spawn((
        Ball { player },
        Transform::default(),
        Holding(PickupKind::Boost),
    ));
    // The UI is laid out for a camera; a real ball brings one along.
    app.world_mut().spawn(Camera3d::default());
    app.insert_resource(crate::actions::Controls::Touch);
    resize(&mut app, size);
    app
}

#[test]
fn action_buttons_fit_and_stay_apart() {
    use crate::{action_hud::ActionButton, actions::ActionZones};
    for size in SIZES {
        let mut app = playing(size);
        let zones = *app.world().resource::<ActionZones>();
        let (hop, spend) = (zones.hop.expect("Hop"), zones.spend.expect("Spend"));
        let window = Rect::new(0.0, 0.0, size.0 as f32, size.1 as f32);
        for zone in [hop, spend] {
            let inside = window.inflate(-24.0);
            assert_eq!(zone.intersect(inside), zone, "{size:?}: {zone:?}");
            assert!(zone.width() >= 72.0 && zone.height() >= 72.0, "{zone:?}");
        }
        assert!(hop.intersect(spend).is_empty(), "{size:?}");
        assert!(hop.center().x > spend.center().x, "hop is on the right");
        // Nor over any text or button of the rest of the HUD.
        let mut others = app.world_mut().query_filtered::<(
            Entity,
            &ComputedNode,
            &UiGlobalTransform,
            &InheritedVisibility,
        ), Or<(With<Text>, With<bevy::ui_widgets::Button>)>>(
        );
        let mut parents = app.world_mut().query::<&ChildOf>();
        let mut actions = app.world_mut().query::<&ActionButton>();
        let world = app.world();
        for (entity, node, place, visible) in others.iter(world) {
            let mine = parents
                .get(world, entity)
                .is_ok_and(|parent| actions.get(world, parent.parent()).is_ok());
            let other = rect(node, place);
            if mine || !visible.get() || other.is_empty() {
                continue;
            }
            for zone in [hop, spend] {
                assert!(zone.intersect(other).is_empty(), "{size:?}: {other:?}");
            }
        }
    }
}

#[test]
fn action_buttons_only_show_with_touch() {
    use crate::{
        action_hud::ActionButton,
        actions::{ActionZones, Controls},
    };
    let mut app = playing((390, 844));
    let shown = |app: &mut App| {
        let mut buttons = app
            .world_mut()
            .query_filtered::<&InheritedVisibility, With<ActionButton>>();
        buttons
            .iter(app.world())
            .filter(|shown| shown.get())
            .count()
    };
    assert_eq!(shown(&mut app), 2);
    for controls in [Controls::Keyboard, Controls::Gamepad] {
        app.insert_resource(controls);
        app.update();
        assert_eq!(shown(&mut app), 0);
        assert_eq!(
            *app.world().resource::<ActionZones>(),
            ActionZones::default()
        );
    }
}

#[test]
fn touching_hop_hops() {
    use crate::{abilities::hop::Hopper, actions::ActionZones};
    let mut app = playing((844, 390));
    let position = app.world().resource::<ActionZones>().hop.unwrap().center();
    let window = window(&mut app);
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Started,
        position,
        window,
        force: None,
        id: 1,
    });
    app.update();
    let mut hoppers = app.world_mut().query::<&Hopper>();
    assert!(hoppers.single(app.world()).unwrap().pressed());
}

/// Hop is also the button for "Next": mashing it at the goal mustn't skip the results.
#[test]
fn mashing_hop_keeps_the_results() {
    use crate::{
        minigames::original::{OriginalPhase, Run},
        state::AppState,
    };
    use bevy::time::TimeUpdateStrategy;
    let mut app = playing((844, 390));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_millis(50),
    ));
    app.world_mut().resource_mut::<Run>().0.fall();
    app.update();
    app.update();
    let over = |app: &App| {
        app.world()
            .get_resource::<State<OriginalPhase>>()
            .is_some_and(|phase| *phase.get() == OriginalPhase::Results)
    };
    let pad = app.world_mut().spawn(Gamepad::default()).id();
    let press = |app: &mut App| {
        use bevy::input::gamepad::{RawGamepadButtonChangedEvent, RawGamepadEvent};
        for value in [1.0, 0.0] {
            let change = RawGamepadButtonChangedEvent::new(pad, GamepadButton::South, value);
            app.world_mut()
                .write_message(RawGamepadEvent::Button(change));
            app.update();
        }
    };
    assert!(over(&app));
    press(&mut app);
    press(&mut app);
    assert!(over(&app), "0.2 s in, a press does nothing");
    for _ in 0..10 {
        app.update();
    }
    press(&mut app);
    app.update();
    assert!(!over(&app), "but later it does");
    assert_eq!(
        *app.world().resource::<State<AppState>>().get(),
        AppState::Playing
    );
}
