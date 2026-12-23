//! Getting around the menu: where Back goes, and where leaving a game lands.
use bevy::{input_focus::InputFocus, prelude::*, ui_widgets::Activate};

use super::{
    Back, BackToMenu, MenuGame, OpenGame, PlayLevel, ShowScreen,
    frame::BackButton,
    game_page::{CourseButton, LevelButton},
    home::GameCard,
    party::PartyAction,
    profiles::ProfileAction,
    stats::StatsAction,
    tests::{app_with_levels, app_with_putt, open_page, screen, settle, texts_in},
};
use crate::{
    level::CurrentLevel,
    minigames::{
        MiniGameKind::{self, Original, Putt},
        original::NextLevel,
        putt::StartCourse,
    },
    save::Save,
    state::{AppState, MenuScreen, MiniGame},
};

fn send<'a, E: Event<Trigger<'a>: Default>>(app: &mut App, event: E) {
    app.world_mut().trigger(event);
    settle(app);
}

/// The component of type `T` on the focused button.
fn focused<T: Component + Clone>(app: &App) -> Option<T> {
    let entity = app.world().resource::<InputFocus>().get()?;
    app.world().get::<T>(entity).cloned()
}

fn find<T: Component>(app: &mut App, wanted: impl Fn(&T) -> bool) -> Entity {
    app.world_mut()
        .query::<(Entity, &T)>()
        .iter(app.world())
        .find(|(_, it)| wanted(it))
        .map(|(entity, _)| entity)
        .expect("a matching button")
}

#[test]
fn the_game_opens_on_home() {
    assert_eq!(
        screen(&app_with_levels(&["a.map"], &["Sam"])),
        MenuScreen::Home
    );
    let mut app = app_with_levels(&["a.map"], &[]);
    assert_eq!(screen(&app), MenuScreen::Profiles);
    send(&mut app, ProfileAction::QuickAdd);
    assert_eq!(screen(&app), MenuScreen::Home);
}

#[test]
fn a_card_opens_its_page() {
    let mut app = app_with_putt(&["Sam"]);
    let card = find(&mut app, |card: &GameCard| card.0 == Putt);
    app.world_mut().trigger(Activate { entity: card });
    settle(&mut app);
    assert_eq!(screen(&app), MenuScreen::Game);
    assert_eq!(app.world().resource::<MenuGame>().0, Putt);
}

#[test]
fn back_goes_up_one_level() {
    let mut app = app_with_putt(&["Sam"]);
    send(&mut app, Back);
    assert_eq!(screen(&app), MenuScreen::Home, "Home is the top");
    for (from, to) in [
        (MenuScreen::Stats, MenuScreen::Game),
        (MenuScreen::Party, MenuScreen::Game),
        (MenuScreen::Profiles, MenuScreen::Game),
        (MenuScreen::Game, MenuScreen::Home),
    ] {
        open_page(&mut app, Putt);
        send(&mut app, ShowScreen(from));
        assert_eq!(screen(&app), from);
        send(&mut app, Back);
        assert_eq!(screen(&app), to, "from {from:?}");
        assert_eq!(app.world().resource::<MenuGame>().0, Putt);
    }
    // Profiles opened from Home goes back there.
    send(&mut app, ShowScreen(MenuScreen::Profiles));
    send(&mut app, Back);
    assert_eq!(screen(&app), MenuScreen::Home);
}

#[test]
fn escape_and_east_mean_back() {
    let mut app = app_with_levels(&["a.map"], &["Sam"]);
    app.init_resource::<ButtonInput<KeyCode>>();
    open_page(&mut app, Original);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Escape);
    settle(&mut app);
    assert_eq!(screen(&app), MenuScreen::Home);

    open_page(&mut app, Original);
    let mut pad = Gamepad::default();
    pad.digital_mut().press(GamepadButton::East);
    app.world_mut().spawn(pad);
    settle(&mut app);
    assert_eq!(screen(&app), MenuScreen::Home);
}

#[test]
fn back_closes_the_innermost_thing_first() {
    let mut app = app_with_putt(&["Sam", "Al"]);
    open_page(&mut app, Putt);

    send(&mut app, ShowScreen(MenuScreen::Stats));
    send(&mut app, StatsAction::ShowTopTen(0));
    send(&mut app, Back);
    assert_eq!(screen(&app), MenuScreen::Stats);
    send(&mut app, Back);
    assert_eq!(screen(&app), MenuScreen::Game);

    send(&mut app, ShowScreen(MenuScreen::Profiles));
    send(&mut app, ProfileAction::Delete(1));
    send(&mut app, Back);
    assert_eq!(screen(&app), MenuScreen::Profiles);
    assert_eq!(app.world().resource::<Save>().0.profiles.len(), 2);
    send(&mut app, Back);
    assert_eq!(screen(&app), MenuScreen::Game);

    // With a gamepad connected, two players are asked for their controllers.
    app.world_mut().spawn(Gamepad::default());
    send(&mut app, ShowScreen(MenuScreen::Party));
    send(&mut app, PartyAction::Toggle(1));
    send(&mut app, PartyAction::TeeOff);
    send(&mut app, Back);
    assert_eq!(screen(&app), MenuScreen::Party);
    send(&mut app, Back);
    assert_eq!(screen(&app), MenuScreen::Game);
}

#[test]
fn back_waits_for_a_profile() {
    let mut app = app_with_putt(&["Sam", "Al"]);
    open_page(&mut app, Putt);
    send(&mut app, ShowScreen(MenuScreen::Profiles));
    let arrows = |app: &mut App| {
        let mut arrows = app.world_mut().query::<&BackButton>();
        arrows.iter(app.world()).count()
    };
    assert_eq!(arrows(&mut app), 1);
    send(&mut app, ProfileAction::Delete(0));
    send(&mut app, ProfileAction::ConfirmDelete(true));
    assert_eq!(arrows(&mut app), 0, "it would do nothing");
    send(&mut app, Back);
    assert_eq!(screen(&app), MenuScreen::Profiles);
    send(&mut app, ProfileAction::Select(0));
    assert_eq!(screen(&app), MenuScreen::Game);
    assert_eq!(app.world().resource::<MenuGame>().0, Putt);
}

#[test]
fn back_to_home_focuses_the_card() {
    let mut app = app_with_putt(&["Sam"]);
    assert_eq!(focused::<GameCard>(&app), Some(GameCard(Original)));
    open_page(&mut app, Putt);
    send(&mut app, Back);
    assert_eq!(focused::<GameCard>(&app), Some(GameCard(Putt)));
}

#[test]
fn leaving_a_level_focuses_it() {
    let mut app = app_with_putt(&["Sam"]);
    for mini_game in [Putt, Original] {
        let index = usize::from(mini_game == Putt);
        let level = CurrentLevel { mini_game, index };
        send(&mut app, PlayLevel(level));
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::Playing
        );
        send(&mut app, BackToMenu);
        assert_eq!(screen(&app), MenuScreen::Game);
        assert_eq!(app.world().resource::<MenuGame>().0, mini_game);
        assert_eq!(
            focused::<LevelButton>(&app).map(|button| button.0),
            Some(level)
        );
    }
    app.insert_resource(crate::party::Party::solo("Sam".into()));
    send(&mut app, StartCourse);
    assert_eq!(
        *app.world().resource::<State<MiniGame>>().get(),
        MiniGame::Putt
    );
    send(&mut app, BackToMenu);
    let course = find(&mut app, |_: &CourseButton| true);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(course));
}

#[test]
fn next_after_the_last_level_opens_its_page() {
    let mut app = app_with_levels(&["a.map", "b.map"], &["Sam"]);
    send(
        &mut app,
        PlayLevel(CurrentLevel {
            mini_game: Original,
            index: 1,
        }),
    );
    send(&mut app, NextLevel);
    assert_eq!(screen(&app), MenuScreen::Game);
    assert_eq!(app.world().resource::<MenuGame>().0, Original);
}

#[test]
fn a_page_shows_only_its_own_levels() {
    let mut app = app_with_putt(&["Sam"]);
    for (kind, count) in [(Original, 1), (Putt, 2)] {
        open_page(&mut app, kind);
        let mut levels = app.world_mut().query::<&LevelButton>();
        let shown: Vec<MiniGameKind> = levels
            .iter(app.world())
            .map(|button| button.0.mini_game)
            .collect();
        assert_eq!(shown, vec![kind; count]);
    }
}

fn card_text(app: &mut App, kind: MiniGameKind) -> String {
    let card = find(app, |card: &GameCard| card.0 == kind);
    texts_in(app, card)
}

#[test]
fn cards_total_their_own_stars() {
    let mut app = app_with_putt(&["Sam", "Al"]);
    app.world_mut()
        .resource_mut::<Save>()
        .0
        .record_hole("putt/02_y.map", "Sam", 3, 3, true);
    open_page(&mut app, Putt);
    send(&mut app, Back);
    let putt = card_text(&mut app, Putt);
    assert!(putt.contains("2 holes") && putt.contains("2 / 6"), "{putt}");
    let original = card_text(&mut app, Original);
    assert!(
        original.contains("1 levels") && original.contains("0 / 3"),
        "{original}"
    );
}

#[test]
fn switching_profile_updates_the_page() {
    let mut app = app_with_putt(&["Sam", "Al"]);
    app.world_mut()
        .resource_mut::<Save>()
        .0
        .record_hole("putt/02_y.map", "Al", 3, 3, true);
    let hole = |app: &mut App| {
        let tile = find(app, |button: &LevelButton| button.0.index == 1);
        texts_in(app, tile)
    };
    open_page(&mut app, Putt);
    assert!(hole(&mut app).contains("best -"));
    send(&mut app, ShowScreen(MenuScreen::Profiles));
    send(&mut app, ProfileAction::Select(1));
    assert_eq!(screen(&app), MenuScreen::Game);
    assert!(hole(&mut app).contains("best 3"));
}

#[test]
fn a_mini_game_without_levels_still_opens() {
    // There's no putt set at all here.
    let mut app = app_with_levels(&["a.map"], &["Sam"]);
    assert!(card_text(&mut app, Putt).contains("0 holes"));
    send(&mut app, OpenGame(Putt));
    assert_eq!(screen(&app), MenuScreen::Game);
    send(&mut app, Back);
    assert_eq!(screen(&app), MenuScreen::Home);
}
