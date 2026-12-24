//! The party screen: who's playing the putt course, in what order, and on which controllers.
//!
//! First you pick up to four profiles. Then, if there's more than one player and a gamepad is
//! connected, each player presses a button on what they'll use; two may press the same one, to
//! share it. What the screen shows is rebuilt from [`PartySetup`] whenever that changes.
use bevy::{prelude::*, ui::Pressed};

use super::frame::{BackButton, Header, spawn_frame, tile_node};
use crate::{
    icons,
    minigames::putt::StartCourse,
    party::{Device, MAX_PLAYERS, Member, Party, TurnOrder, default_order, pressed_device},
    save::Save,
    state::MenuScreen,
    ui::{
        ButtonRole, DefaultFocus, Focusable, button, button_sized, button_with, label, with_icon,
    },
};

/// What this screen's buttons do; also a component on each, so tests can find them.
#[derive(Event, Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartyAction {
    /// Profile `n` (index into `SaveData::profiles`) joins, or leaves again.
    Toggle(usize),
    /// The other turn order.
    Turns,
    /// Everyone's in.
    TeeOff,
}

/// The party so far.
#[derive(Resource, Debug, Default)]
pub(super) struct PartySetup {
    /// Profile names, in playing order.
    picked: Vec<String>,
    /// While asking for controllers: the ones chosen so far, in the same order.
    devices: Option<Vec<Device>>,
    /// The turn order that was showing when they pressed Tee off.
    order: TurnOrder,
    /// The profile row to focus when the list is rebuilt.
    last_row: usize,
}

/// The turn order somebody chose, if they have. Until then it follows the gamepads.
///
/// Not part of [`PartySetup`]: a change to that rebuilds the list, which moves the focus.
#[derive(Resource, Debug, Default)]
struct OrderChoice(Option<TurnOrder>);

impl OrderChoice {
    fn order(&self, gamepads: usize) -> TurnOrder {
        self.0.unwrap_or(default_order(gamepads))
    }
}

/// The text on the Turns button.
#[derive(Component)]
struct TurnsLabel;

impl PartySetup {
    /// Whether players are being asked for their controllers.
    pub(super) fn asking(&self) -> bool {
        self.devices.is_some()
    }

    /// How many players have answered so far, if they're being asked.
    #[cfg(test)]
    pub(super) fn answers(&self) -> Option<usize> {
        self.devices.as_ref().map(Vec::len)
    }

    /// Goes back to picking players.
    pub(super) fn stop_asking(&mut self) {
        self.devices = None;
    }
}

/// Where the list, or the question about controllers, goes.
#[derive(Component)]
struct PartyContent;

/// Where Tee off goes.
#[derive(Component)]
struct PartyFooter;

pub(super) fn build(app: &mut App) {
    app.init_resource::<PartySetup>()
        .init_resource::<OrderChoice>()
        .add_observer(on_action)
        .add_systems(OnEnter(MenuScreen::Party), spawn)
        .add_systems(
            Update,
            (
                // Back first: it may call the question off.
                ask_for_devices.after(super::back_keys),
                // Before `keep_focus`, so the new list's `DefaultFocus` is there in time.
                rebuild.before(crate::ui::keep_focus),
                show_turns,
            )
                .chain()
                .run_if(in_state(MenuScreen::Party)),
        );
}

fn spawn(
    mut commands: Commands,
    save: Res<Save>,
    mut setup: ResMut<PartySetup>,
    mut choice: ResMut<OrderChoice>,
) {
    choice.0 = None;
    let active = save.0.active_profile.clone();
    *setup = PartySetup {
        last_row: save
            .0
            .profiles
            .iter()
            .position(|name| Some(name) == active.as_ref())
            .unwrap_or(0),
        picked: active.into_iter().collect(),
        devices: None,
        order: TurnOrder::default(),
    };
    let frame = spawn_frame(
        &mut commands,
        MenuScreen::Party,
        Header {
            title: "Who's playing?".into(),
            back: true,
            profile: None,
        },
    );
    commands.entity(frame.list).insert(PartyContent);
    commands.entity(frame.footer).insert(PartyFooter);
}

fn rebuild(
    save: Res<Save>,
    setup: Res<PartySetup>,
    contents: Query<Entity, With<PartyContent>>,
    footers: Query<Entity, With<PartyFooter>>,
    back: Query<Entity, With<BackButton>>,
    mut commands: Commands,
) {
    let (Ok(content), Ok(footer)) = (contents.single(), footers.single()) else {
        return;
    };
    if !setup.is_changed() {
        return;
    }
    commands.entity(content).despawn_related::<Children>();
    commands.entity(footer).despawn_related::<Children>();
    if let Some(name) = setup
        .devices
        .as_ref()
        .and_then(|devices| setup.picked.get(devices.len()))
    {
        // Any press answers the question, so nothing may have focus: Enter or a gamepad's A
        // would press that too. (Back can still be clicked.)
        for back in &back {
            commands.entity(back).remove::<Focusable>();
        }
        commands.entity(content).with_children(|content| {
            for (text, size) in [
                (
                    format!("{name}: press a button on the controller you'll use"),
                    30.0,
                ),
                (
                    "Gamepad, keyboard, mouse or touch. You can share one.".into(),
                    20.0,
                ),
                ("Esc: back".into(), 20.0),
            ] {
                content.spawn((label(text, size), TextLayout::justify(Justify::Center)));
            }
        });
        return;
    }
    for back in &back {
        commands.entity(back).insert(Focusable);
    }
    commands.entity(content).with_children(|list| {
        list.spawn(label("Up to four, in playing order", 20.0));
        for (i, name) in save.0.profiles.iter().enumerate() {
            let place = setup.picked.iter().position(|picked| picked == name);
            let text = match place {
                Some(place) => format!("{}. {name}", place + 1),
                None => format!("   {name}"),
            };
            let action = PartyAction::Toggle(i);
            let mut row = list.spawn((
                button_sized(
                    label(text, 24.0),
                    action,
                    Node {
                        width: percent(100),
                        max_width: px(560),
                        flex_shrink: 0.0,
                        ..tile_node()
                    },
                ),
                action,
            ));
            if place.is_some() {
                row.insert(ButtonRole::Go);
            }
            if i == setup.last_row {
                row.insert(DefaultFocus);
            }
        }
    });
    if setup.picked.len() > 1 {
        let action = PartyAction::Turns;
        commands.entity(footer).with_child((
            // `show_turns` fills in the text.
            button_with((TurnsLabel, label("", 26.0)), action),
            action,
            ButtonRole::Menu,
        ));
    }
    if !setup.picked.is_empty() {
        let action = PartyAction::TeeOff;
        commands.entity(footer).with_child((
            button(with_icon(icons::PLAY, "Tee off"), action),
            action,
            ButtonRole::Go,
        ));
    }
}

/// Keeps the Turns button's text right, also when a gamepad comes or goes.
fn show_turns(
    choice: Res<OrderChoice>,
    gamepads: Query<(), With<Gamepad>>,
    mut labels: Query<&mut Text, With<TurnsLabel>>,
) {
    let text = match choice.order(gamepads.iter().count()) {
        TurnOrder::OneAtATime => "Turns: One at a time",
        TurnOrder::Bumping => "Turns: Bumping",
    };
    for mut label in &mut labels {
        label.set_if_neq(Text(text.into()));
    }
}

fn start(commands: &mut Commands, picked: &[String], devices: &[Device], order: TurnOrder) {
    commands.insert_resource(Party {
        members: picked
            .iter()
            .zip(devices)
            .map(|(profile, &device)| Member {
                profile: profile.clone(),
                device,
            })
            .collect(),
        current: 0,
        order,
    });
    commands.trigger(StartCourse);
}

fn on_action(
    action: On<PartyAction>,
    save: Res<Save>,
    gamepads: Query<(), With<Gamepad>>,
    mut setup: ResMut<PartySetup>,
    mut choice: ResMut<OrderChoice>,
    mut commands: Commands,
) {
    let shown = choice.order(gamepads.iter().count());
    match *action.event() {
        PartyAction::Toggle(i) => {
            let Some(name) = save.0.profiles.get(i) else {
                return;
            };
            setup.last_row = i;
            if let Some(place) = setup.picked.iter().position(|picked| picked == name) {
                setup.picked.remove(place);
            } else if setup.picked.len() < MAX_PLAYERS {
                setup.picked.push(name.clone());
            }
        }
        PartyAction::Turns => {
            choice.0 = Some(match shown {
                TurnOrder::OneAtATime => TurnOrder::Bumping,
                TurnOrder::Bumping => TurnOrder::OneAtATime,
            });
        }
        PartyAction::TeeOff => match setup.picked.len() {
            0 => {}
            1 => start(
                &mut commands,
                &setup.picked,
                &[Device::Any],
                TurnOrder::OneAtATime,
            ),
            // Nothing to choose between: everyone shares the keyboard, mouse or screen.
            count if gamepads.is_empty() => start(
                &mut commands,
                &setup.picked,
                &vec![Device::KeyboardPointer; count],
                shown,
            ),
            _ => {
                setup.order = shown;
                setup.devices = Some(Vec::new());
            }
        },
    }
}

/// Asks each player in turn to press something on the controller they'll use.
fn ask_for_devices(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    touches: Option<Res<Touches>>,
    gamepads: Query<(Entity, &Gamepad)>,
    pressed_buttons: Query<(), With<Pressed>>,
    mut setup: ResMut<PartySetup>,
    mut commands: Commands,
) {
    // Skip the frame a question appears in: the press that brought it up is still "just
    // pressed" then, and would answer it too.
    if setup.is_changed() || setup.devices.is_none() {
        return;
    }
    let (Some(keys), Some(mouse), Some(touches)) = (keys, mouse, touches) else {
        return;
    };
    let Some(device) = pressed_device(&keys, &mouse, &touches, &gamepads) else {
        return;
    };
    // A click or tap on the Back button isn't an answer.
    if device == Device::KeyboardPointer && !pressed_buttons.is_empty() {
        return;
    }
    let PartySetup {
        picked,
        devices: Some(devices),
        order,
        ..
    } = &mut *setup
    else {
        return;
    };
    devices.push(device);
    if devices.len() == picked.len() {
        start(&mut commands, picked, devices, *order);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        level::CurrentLevel,
        menu::ShowScreen,
        menu::tests::app_with_putt,
        minigames::MiniGameKind,
        state::{AppState, MiniGame},
    };

    fn party_app(profiles: &[&str]) -> App {
        let mut app = app_with_putt(profiles);
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<Touches>();
        app.world_mut()
            .trigger(crate::menu::OpenGame(MiniGameKind::Putt));
        app.update();
        app.world_mut().trigger(ShowScreen(MenuScreen::Party));
        app.update();
        app.update();
        app
    }

    fn act(app: &mut App, action: PartyAction) {
        app.world_mut().trigger(action);
        app.update();
        app.update();
    }

    fn picked(app: &App) -> &[String] {
        &app.world().resource::<PartySetup>().picked
    }

    fn started(app: &App) -> Option<Vec<(&str, Device)>> {
        app.world().get_resource::<Party>().map(|party| {
            party
                .members
                .iter()
                .map(|member| (member.profile.as_str(), member.device))
                .collect()
        })
    }

    /// What the Turns button says, if it's there.
    fn turns_text(app: &mut App) -> Option<String> {
        let mut buttons = app.world_mut().query::<(&PartyAction, &Children)>();
        let (_, children) = buttons
            .iter(app.world())
            .find(|(action, _)| **action == PartyAction::Turns)?;
        children
            .iter()
            .find_map(|child| app.world().get::<Text>(child))
            .map(|text| text.0.clone())
    }

    fn focused(app: &App) -> Option<Entity> {
        app.world()
            .get_resource::<bevy::input_focus::InputFocus>()?
            .get()
    }

    const ONE_AT_A_TIME: Option<&str> = Some("Turns: One at a time");
    const BUMPING: Option<&str> = Some("Turns: Bumping");

    #[test]
    fn the_turns_button_needs_two_players() {
        let mut app = party_app(&["Ana", "Bo"]);
        assert_eq!(turns_text(&mut app), None);
        act(&mut app, PartyAction::Toggle(1));
        assert_eq!(turns_text(&mut app).as_deref(), ONE_AT_A_TIME);
    }

    #[test]
    fn the_default_follows_the_gamepads_until_someone_chooses() {
        let mut app = party_app(&["Ana", "Bo"]);
        act(&mut app, PartyAction::Toggle(1));
        let focus = focused(&app);
        assert!(focus.is_some());
        let pads = [(); 2].map(|_| app.world_mut().spawn(Gamepad::default()).id());
        app.update();
        assert_eq!(turns_text(&mut app).as_deref(), BUMPING);
        assert_eq!(focused(&app), focus, "the list wasn't rebuilt");
        act(&mut app, PartyAction::Turns);
        assert_eq!(turns_text(&mut app).as_deref(), ONE_AT_A_TIME);
        act(&mut app, PartyAction::Turns);
        app.world_mut().despawn(pads[0]);
        app.update();
        assert_eq!(turns_text(&mut app).as_deref(), BUMPING, "they chose it");
        // The choice lasts until they leave the screen.
        app.world_mut().trigger(ShowScreen(MenuScreen::Home));
        app.update();
        app.world_mut().trigger(ShowScreen(MenuScreen::Party));
        app.update();
        app.update();
        act(&mut app, PartyAction::Toggle(1));
        assert_eq!(turns_text(&mut app).as_deref(), ONE_AT_A_TIME);
    }

    #[test]
    fn the_party_gets_the_order_shown() {
        let mut app = party_app(&["Ana", "Bo"]);
        act(&mut app, PartyAction::Toggle(1));
        act(&mut app, PartyAction::Turns);
        act(&mut app, PartyAction::TeeOff);
        assert_eq!(app.world().resource::<Party>().order, TurnOrder::Bumping);
    }

    #[test]
    fn the_order_survives_the_question_about_controllers() {
        let mut app = party_app(&["Ana", "Bo"]);
        act(&mut app, PartyAction::Toggle(1));
        let pads = [(); 2].map(|_| app.world_mut().spawn(Gamepad::default()).id());
        app.update();
        act(&mut app, PartyAction::TeeOff);
        app.world_mut().despawn(pads[0]);
        press_key(&mut app, KeyCode::Space);
        press_key(&mut app, KeyCode::Space);
        assert_eq!(app.world().resource::<Party>().order, TurnOrder::Bumping);
    }

    #[test]
    fn alone_its_never_bumping() {
        let mut app = party_app(&["Ana", "Bo"]);
        act(&mut app, PartyAction::Toggle(1));
        act(&mut app, PartyAction::Turns);
        act(&mut app, PartyAction::Toggle(1));
        act(&mut app, PartyAction::TeeOff);
        assert_eq!(app.world().resource::<Party>().order, TurnOrder::OneAtATime);
    }

    fn press_key(app: &mut App, code: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(code);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.update();
    }

    #[test]
    fn players_join_and_leave_in_order() {
        let mut app = party_app(&["Ana", "Bo", "Cy", "Di", "Ed"]);
        assert_eq!(picked(&app), ["Ana"], "the active profile is in");
        act(&mut app, PartyAction::Toggle(0));
        assert!(picked(&app).is_empty());
        act(&mut app, PartyAction::TeeOff);
        assert!(started(&app).is_none(), "nobody is playing");
        for i in [1, 0, 2, 3, 4] {
            act(&mut app, PartyAction::Toggle(i));
        }
        assert_eq!(picked(&app), ["Bo", "Ana", "Cy", "Di"], "four at most");
        act(&mut app, PartyAction::Toggle(0));
        assert_eq!(picked(&app), ["Bo", "Cy", "Di"]);
    }

    #[test]
    fn without_gamepads_the_course_starts_at_once() {
        let mut app = party_app(&["Ana", "Bo"]);
        act(&mut app, PartyAction::Toggle(1));
        act(&mut app, PartyAction::TeeOff);
        let shared = Device::KeyboardPointer;
        assert_eq!(started(&app), Some(vec![("Ana", shared), ("Bo", shared)]));
        let state = app.world().resource::<State<MiniGame>>();
        assert_eq!(*state.get(), MiniGame::Putt);
        let level = app.world().resource::<CurrentLevel>();
        assert_eq!((level.mini_game, level.index), (MiniGameKind::Putt, 0));
    }

    #[test]
    fn one_player_uses_anything() {
        let mut app = party_app(&["Ana"]);
        app.world_mut().spawn(Gamepad::default());
        act(&mut app, PartyAction::TeeOff);
        assert_eq!(started(&app), Some(vec![("Ana", Device::Any)]));
    }

    #[test]
    fn with_gamepads_each_player_picks_theirs() {
        let mut app = party_app(&["Ana", "Bo", "Cy"]);
        let pad = app.world_mut().spawn(Gamepad::default()).id();
        act(&mut app, PartyAction::Toggle(1));
        act(&mut app, PartyAction::Toggle(2));
        // Tee off with the gamepad: that press must not also answer for Ana.
        let press = |app: &mut App, pressed: bool| {
            let mut pad = app.world_mut().get_mut::<Gamepad>(pad).unwrap();
            if pressed {
                pad.digital_mut().press(GamepadButton::East);
            } else {
                pad.digital_mut().reset_all();
            }
        };
        press(&mut app, true);
        app.world_mut().trigger(PartyAction::TeeOff);
        app.update();
        press(&mut app, false);
        app.update();
        let chosen = |app: &App| app.world().resource::<PartySetup>().devices.clone();
        assert_eq!(chosen(&app), Some(vec![]));

        // Esc goes back to the players, not out of the screen.
        press_key(&mut app, KeyCode::Escape);
        assert_eq!(chosen(&app), None);
        assert_eq!(
            *app.world().resource::<State<MenuScreen>>().get(),
            MenuScreen::Party
        );

        act(&mut app, PartyAction::TeeOff);
        press(&mut app, true);
        app.update();
        press(&mut app, false);
        app.update();
        assert_eq!(chosen(&app), Some(vec![Device::Gamepad(pad)]));
        press_key(&mut app, KeyCode::KeyX);
        assert!(started(&app).is_none());
        press_key(&mut app, KeyCode::Space);
        let keys = Device::KeyboardPointer;
        assert_eq!(
            started(&app),
            Some(vec![
                ("Ana", Device::Gamepad(pad)),
                ("Bo", keys),
                ("Cy", keys)
            ])
        );
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::Playing
        );
    }

    #[test]
    fn the_a_button_answers_too() {
        let mut app = party_app(&["Ana", "Bo", "Cy"]);
        let pad = app.world_mut().spawn(Gamepad::default()).id();
        act(&mut app, PartyAction::Toggle(1));
        act(&mut app, PartyAction::Toggle(2));
        act(&mut app, PartyAction::TeeOff);
        app.world_mut()
            .get_mut::<Gamepad>(pad)
            .unwrap()
            .digital_mut()
            .press(GamepadButton::South);
        app.update();
        let devices = &app.world().resource::<PartySetup>().devices;
        assert_eq!(*devices, Some(vec![Device::Gamepad(pad)]));
    }
}
