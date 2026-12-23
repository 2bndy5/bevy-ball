//! The party screen: who's playing the putt course, in what order, and on which controllers.
//!
//! First you pick up to four profiles. Then, if there's more than one player and a gamepad is
//! connected, each player presses a button on what they'll use; two may press the same one, to
//! share it. What the screen shows is rebuilt from [`PartySetup`] whenever that changes.
use bevy::prelude::*;

use super::{ShowScreen, screen_root};
use crate::{
    icons,
    minigames::putt::StartCourse,
    party::{Device, MAX_PLAYERS, Member, Party, pressed_device},
    save::Save,
    state::MenuScreen,
    ui::{ButtonRole, DefaultFocus, button, label, with_icon},
};

/// What this screen's buttons do; also a component on each, so tests can find them.
#[derive(Event, Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartyAction {
    /// Profile `n` (index into `SaveData::profiles`) joins, or leaves again.
    Toggle(usize),
    /// Everyone's in.
    TeeOff,
}

/// The party so far.
#[derive(Resource, Debug, Default)]
struct PartySetup {
    /// Profile names, in playing order.
    picked: Vec<String>,
    /// While asking for controllers: the ones chosen so far, in the same order.
    devices: Option<Vec<Device>>,
    /// The profile row to focus when the list is rebuilt.
    last_row: usize,
}

/// Where the list, or the question about controllers, goes.
#[derive(Component)]
struct PartyContent;

pub(super) fn build(app: &mut App) {
    app.init_resource::<PartySetup>()
        .add_observer(on_action)
        .add_systems(OnEnter(MenuScreen::Party), spawn)
        .add_systems(
            Update,
            (
                go_back,
                ask_for_devices,
                // Before `keep_focus`, so the new list's `DefaultFocus` is there in time.
                rebuild.before(crate::ui::keep_focus),
            )
                .chain()
                .run_if(in_state(MenuScreen::Party)),
        );
}

fn spawn(mut commands: Commands, save: Res<Save>, mut setup: ResMut<PartySetup>) {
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
    };
    commands.spawn((
        screen_root(MenuScreen::Party),
        children![
            label("Who's playing?", 48.0),
            (
                PartyContent,
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(10),
                    min_height: px(0),
                    ..default()
                },
            ),
        ],
    ));
}

fn rebuild(
    save: Res<Save>,
    setup: Res<PartySetup>,
    contents: Query<Entity, With<PartyContent>>,
    mut commands: Commands,
) {
    let Ok(content) = contents.single() else {
        return;
    };
    if !setup.is_changed() {
        return;
    }
    commands.entity(content).despawn_related::<Children>();
    commands.entity(content).with_children(|content| {
        if let Some(name) = setup
            .devices
            .as_ref()
            .and_then(|devices| setup.picked.get(devices.len()))
        {
            // No buttons here: any press answers the question.
            content.spawn(label(
                format!("{name}: press a button on the controller you'll use"),
                32.0,
            ));
            content.spawn(label(
                "Gamepad, keyboard, mouse or touch. You can share one.   (Esc: back)",
                22.0,
            ));
            return;
        }
        content.spawn(label("Up to four, in playing order", 22.0));
        content
            .spawn(Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(8),
                // As on the profiles screen: a long list is cut off, not the buttons below.
                min_height: px(0),
                overflow: Overflow::clip_y(),
                ..default()
            })
            .with_children(|list| {
                for (i, name) in save.0.profiles.iter().enumerate() {
                    let place = setup.picked.iter().position(|picked| picked == name);
                    let text = match place {
                        Some(place) => format!("{}. {name}", place + 1),
                        None => format!("   {name}"),
                    };
                    let action = PartyAction::Toggle(i);
                    let mut row = list.spawn((button(text, action), action));
                    if place.is_some() {
                        row.insert(ButtonRole::Go);
                    }
                    if i == setup.last_row {
                        row.insert(DefaultFocus);
                    }
                }
            });
        content
            .spawn(Node {
                column_gap: px(16),
                margin: UiRect::top(px(12)),
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|row| {
                if !setup.picked.is_empty() {
                    let action = PartyAction::TeeOff;
                    row.spawn((button(with_icon(icons::PLAY, "Tee off"), action), action, ButtonRole::Go));
                }
                row.spawn((
                    button(with_icon(icons::BACK, "Back"), ShowScreen(MenuScreen::LevelSelect)),
                    ButtonRole::Menu,
                ));
            });
    });
}

fn start(commands: &mut Commands, picked: &[String], devices: &[Device]) {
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
    });
    commands.trigger(StartCourse);
}

fn on_action(
    action: On<PartyAction>,
    save: Res<Save>,
    gamepads: Query<(), With<Gamepad>>,
    mut setup: ResMut<PartySetup>,
    mut commands: Commands,
) {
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
        PartyAction::TeeOff => match setup.picked.len() {
            0 => {}
            1 => start(&mut commands, &setup.picked, &[Device::Any]),
            // Nothing to choose between: everyone shares the keyboard, mouse or screen.
            count if gamepads.is_empty() => start(
                &mut commands,
                &setup.picked,
                &vec![Device::KeyboardPointer; count],
            ),
            _ => setup.devices = Some(Vec::new()),
        },
    }
}

/// Asks each player in turn to press something on the controller they'll use.
fn ask_for_devices(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    touches: Option<Res<Touches>>,
    gamepads: Query<(Entity, &Gamepad)>,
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
    let PartySetup {
        picked,
        devices: Some(devices),
        ..
    } = &mut *setup
    else {
        return;
    };
    devices.push(device);
    if devices.len() == picked.len() {
        start(&mut commands, picked, devices);
    }
}

/// Esc goes back: from the controllers to the players, then to level select. Gamepad East does
/// too, except while asking for controllers, where any gamepad button is an answer.
fn go_back(
    mut keys: Option<ResMut<ButtonInput<KeyCode>>>,
    gamepads: Query<&Gamepad>,
    mut setup: ResMut<PartySetup>,
    mut commands: Commands,
) {
    // `clear_just_pressed` also uses the press up, so it doesn't answer a question as well.
    let escape = keys
        .as_mut()
        .is_some_and(|keys| keys.clear_just_pressed(KeyCode::Escape));
    let east = gamepads
        .iter()
        .any(|pad| pad.just_pressed(GamepadButton::East));
    if setup.devices.is_some() {
        if escape {
            setup.devices = None;
        }
    } else if escape || east {
        commands.trigger(ShowScreen(MenuScreen::LevelSelect));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        level::CurrentLevel,
        menu::tests::app_with_putt,
        minigames::MiniGameKind,
        state::{AppState, MiniGame},
    };

    fn party_app(profiles: &[&str]) -> App {
        let mut app = app_with_putt(profiles);
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<Touches>();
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
}
