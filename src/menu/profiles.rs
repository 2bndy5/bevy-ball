//! The profiles screen: pick, add or delete a profile.
//!
//! Layout, top to bottom: a title; the profile list (each row: the name, which selects it, and
//! Delete); a name box with Add; Quick add (for gamepads, which can't type); a line for name
//! errors; and the save notice, if loading the save had a problem.
//!
//! The list is rebuilt from [`Save`] whenever it (or a pending delete) changes, which is simpler
//! than patching rows. The name box sits outside the list so a rebuild never loses typing.
use bevy::{
    input_focus::{InputFocus, tab_navigation::TabIndex},
    prelude::*,
    text::{EditableText, TextEdit},
    ui::auto_directional_navigation::AutoDirectionalNavigation,
    ui_widgets::TextInput,
};

use super::{
    ProfilesReturn, ShowScreen,
    frame::{BackButton, Header, spawn_frame, tile_line, tile_node},
};
use crate::{
    icons,
    progress::MAX_NAME_LEN,
    save::{Save, SaveNotice},
    state::MenuScreen,
    ui::{
        ButtonRole, DefaultFocus, Focusable, button, button_sized, coloured_label, icon_button,
        label, star_total, with_icon,
    },
};

/// Everything a button on this screen can do. It's both the event the button triggers and a
/// component on the button (so tests can find "the Delete button for profile 0").
#[derive(Event, Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileAction {
    /// Make profile `n` (index into `SaveData::profiles`) active and go back to where the player came from.
    Select(usize),
    /// Ask to delete profile `n`.
    Delete(usize),
    /// Answer the "delete?" question.
    ConfirmDelete(bool),
    /// Add the name typed in the [`NameBox`].
    Add,
    /// Add "Player N".
    QuickAdd,
}

/// The profile waiting for a yes/no before it's deleted. (Back cancels it: see
/// `super::go_back`.)
#[derive(Resource, Default)]
pub(super) struct PendingDelete(pub(super) Option<usize>);

/// Where focus goes once the list is rebuilt after a delete question is answered, so a
/// gamepad or keyboard player isn't left on nothing (or thrown back to the top).
#[derive(Resource, Default)]
struct FocusAfterRebuild(Option<FocusTarget>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FocusTarget {
    /// Profile `n`'s name button (clamped to the last profile).
    Select(usize),
    /// Profile `n`'s Delete button.
    Delete(usize),
    /// The name box (when no profiles are left).
    NameBox,
}

/// Where the profile rows go.
#[derive(Component)]
struct ProfileList;

/// The text box for a new profile's name.
#[derive(Component)]
pub struct NameBox;

/// Asks for a line of text in a pop-up: given a question and the text so far, returns the new
/// text, or `None` if the player cancelled. Only there in the browser.
///
/// A phone only shows its keyboard for a text box of the web page, and [`NameBox`] isn't one:
/// Bevy draws it. The browser's own pop-up does bring the keyboard up.
#[derive(Resource, Clone, Copy)]
pub struct TextPrompt(pub fn(&str, &str) -> Option<String>);

/// The line that says why a name was refused.
#[derive(Component)]
pub struct ProfileError;

const ERROR: Color = Color::srgb(1.0, 0.55, 0.45);

pub(super) fn build(app: &mut App) {
    #[cfg(target_family = "wasm")]
    app.insert_resource(TextPrompt(|question, so_far| {
        // The game stands still until the player answers.
        web_sys::window()?
            .prompt_with_message_and_default(question, so_far)
            .ok()?
    }));
    app.init_resource::<PendingDelete>()
        .init_resource::<FocusAfterRebuild>()
        .add_observer(on_action)
        .add_observer(ask_for_name)
        .add_systems(OnEnter(MenuScreen::Profiles), spawn)
        .add_systems(
            OnExit(MenuScreen::Profiles),
            |mut pending: ResMut<PendingDelete>| {
                pending.0 = None;
            },
        )
        .add_systems(
            Update,
            (
                // Before `keep_focus`, so the focus set here isn't replaced first.
                rebuild_list.before(crate::ui::keep_focus),
                submit_on_enter,
                show_name_box_focus,
            )
                .run_if(in_state(MenuScreen::Profiles)),
        );
}

/// A button that is also tagged with its action.
fn action_button(text: impl Into<String>, action: ProfileAction) -> impl Bundle {
    (button(text, action), action)
}

/// The name box's border, brighter while it has focus.
const BORDER: Color = Color::srgba(1.0, 1.0, 1.0, 0.4);
const BORDER_FOCUSED: Color = Color::srgb(1.0, 0.82, 0.25);

fn show_name_box_focus(
    focus: Res<InputFocus>,
    mut boxes: Query<(Entity, &mut BorderColor), With<NameBox>>,
) {
    for (entity, mut border) in &mut boxes {
        let focused = focus.get() == Some(entity);
        border.set_if_neq(BorderColor::all(if focused {
            BORDER_FOCUSED
        } else {
            BORDER
        }));
    }
}

fn spawn(mut commands: Commands, save: Res<Save>, notice: Option<Res<SaveNotice>>) {
    let notice = notice.map(|notice| notice.0.clone()).unwrap_or_default();
    let frame = spawn_frame(
        &mut commands,
        MenuScreen::Profiles,
        Header {
            title: "Profiles".into(),
            // Without a profile there's nowhere to go back to yet.
            back: save.0.active_profile.is_some(),
            profile: None,
        },
    );
    commands.entity(frame.list).insert(ProfileList);
    commands.entity(frame.footer).with_children(|footer| {
        footer.spawn((
            NameBox,
            Focusable,
            // Lets a click focus it (see `ui::button`).
            TabIndex(0),
            AutoDirectionalNavigation::default(),
            TextInput,
            EditableText {
                max_characters: Some(MAX_NAME_LEN),
                ..default()
            },
            TextFont::from_font_size(26.0),
            Node {
                width: px(270),
                padding: UiRect::axes(px(12), px(10)),
                border: px(2).all(),
                border_radius: BorderRadius::all(px(8)),
                ..default()
            },
            BorderColor::all(BORDER),
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.3)),
        ));
        footer.spawn((
            action_button(with_icon(icons::ADD, "Add"), ProfileAction::Add),
            ButtonRole::Go,
        ));
        footer.spawn((
            action_button("Quick add", ProfileAction::QuickAdd),
            ButtonRole::Go,
        ));
    });
    for text in [
        commands
            .spawn((ProfileError, coloured_label("", 20.0, ERROR)))
            .id(),
        commands.spawn(coloured_label(notice, 18.0, ERROR)).id(),
    ] {
        commands
            .entity(text)
            .insert((TextLayout::justify(Justify::Center), ChildOf(frame.root)));
    }
}

/// Refills the profile list when the profiles or the pending delete change.
#[allow(clippy::too_many_arguments)]
fn rebuild_list(
    save: Res<Save>,
    pending: Res<PendingDelete>,
    mut after: ResMut<FocusAfterRebuild>,
    lists: Query<(Entity, Ref<ProfileList>)>,
    name_boxes: Query<Entity, With<NameBox>>,
    back: Query<Entity, With<BackButton>>,
    mut focus: ResMut<InputFocus>,
    mut commands: Commands,
) {
    let Ok((list, marker)) = lists.single() else {
        return;
    };
    if !(marker.is_added() || save.is_changed() || pending.is_changed()) {
        return;
    }
    if save.0.active_profile.is_none() {
        // The active profile was deleted. There's nowhere to go back to until one is picked,
        // which leaves this screen.
        for back in &back {
            commands.entity(back).despawn();
        }
    }
    let opening = marker.is_added();
    let wanted = save
        .0
        .active_profile
        .as_ref()
        .and_then(|active| save.0.profiles.iter().position(|name| name == active))
        .unwrap_or(0);
    let navigated = bevy::input_focus::FocusCause::Navigated;
    let target = after.0.take().map(|target| match target {
        _ if save.0.profiles.is_empty() => FocusTarget::NameBox,
        FocusTarget::Select(i) => FocusTarget::Select(i.min(save.0.profiles.len() - 1)),
        other => other,
    });
    if target == Some(FocusTarget::NameBox)
        && let Ok(name_box) = name_boxes.single()
    {
        focus.set(name_box, navigated);
    }
    commands.entity(list).despawn_related::<Children>();
    commands.entity(list).with_children(|list| {
        if save.0.profiles.is_empty() {
            list.spawn(label("No profiles yet: add one below.", 24.0));
        }
        for (i, name) in save.0.profiles.iter().enumerate() {
            let mut row = list.spawn(Node {
                width: percent(100),
                max_width: px(560),
                flex_shrink: 0.0,
                // The question and its answers go on two lines if they must.
                flex_wrap: if pending.0 == Some(i) {
                    FlexWrap::Wrap
                } else {
                    FlexWrap::NoWrap
                },
                justify_content: JustifyContent::Center,
                column_gap: px(12),
                row_gap: px(8),
                align_items: AlignItems::Center,
                ..default()
            });
            if pending.0 == Some(i) {
                row.with_children(|row| {
                    row.spawn(label(
                        format!("Delete {name} and all {name}'s stars?"),
                        24.0,
                    ));
                    row.spawn((
                        action_button("Yes", ProfileAction::ConfirmDelete(true)),
                        ButtonRole::Redo,
                    ));
                    // "No" gets focus, so a stray Enter doesn't delete anything.
                    row.spawn((
                        action_button("No", ProfileAction::ConfirmDelete(false)),
                        ButtonRole::Menu,
                        DefaultFocus,
                    ));
                });
                continue;
            }
            let active = save.0.active_profile.as_deref() == Some(name.as_str());
            let stars = star_total(save.0.profile_star_total(name));
            let text = format!("{}{name}", if active { "> " } else { "" });
            row.with_children(|row| {
                let mut select = row.spawn((
                    button_sized(
                        tile_line(label(text, 24.0), label(stars, 22.0)),
                        ProfileAction::Select(i),
                        Node {
                            flex_grow: 1.0,
                            ..tile_node()
                        },
                    ),
                    ProfileAction::Select(i),
                ));
                // When the screen opens, start on the active profile (else the first).
                // `DefaultFocus` also scrolls it into view.
                if (opening && i == wanted) || target == Some(FocusTarget::Select(i)) {
                    select.insert(DefaultFocus);
                    focus.set(select.id(), navigated);
                }
                let delete = row
                    .spawn((
                        icon_button(icons::DELETE, ProfileAction::Delete(i)),
                        ProfileAction::Delete(i),
                        ButtonRole::Redo,
                    ))
                    .id();
                if target == Some(FocusTarget::Delete(i)) {
                    focus.set(delete, navigated);
                }
            });
        }
    });
}

/// A tap on the name box asks for the name in a pop-up, where there is one, and adds it. With a
/// mouse there's a keyboard too, so a click just focuses the box.
fn ask_for_name(
    click: On<PointerClick>,
    prompt: Option<Res<TextPrompt>>,
    mut name_boxes: Query<&mut EditableText, With<NameBox>>,
    mut commands: Commands,
) {
    let (Some(prompt), Ok(mut name_box)) = (prompt, name_boxes.get_mut(click.entity)) else {
        return;
    };
    if !click.pointer.id.is_touch() {
        return;
    }
    let so_far = name_box.value().to_string();
    if let Some(name) = (prompt.0)("Profile name", &so_far) {
        // It goes in the box first, so a name that's refused is there to correct.
        // (Not with a new `EditableText`: that would lose the font, and draw nothing.)
        name_box.editor_mut().set_text(&name);
        // Shows the start of a name too long for the box.
        name_box.queue_edit(TextEdit::TextStart(false));
        commands.trigger(ProfileAction::Add);
    }
}

/// Enter in the name box adds the profile (the box itself ignores Enter).
fn submit_on_enter(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    focus: Res<InputFocus>,
    name_boxes: Query<(), With<NameBox>>,
    mut commands: Commands,
) {
    if keys.is_some_and(|keys| keys.just_pressed(KeyCode::Enter))
        && focus
            .get()
            .is_some_and(|entity| name_boxes.contains(entity))
    {
        commands.trigger(ProfileAction::Add);
    }
}

#[allow(clippy::too_many_arguments)]
fn on_action(
    action: On<ProfileAction>,
    profiles_return: Res<ProfilesReturn>,
    mut save: ResMut<Save>,
    mut pending: ResMut<PendingDelete>,
    mut after: ResMut<FocusAfterRebuild>,
    mut name_boxes: Query<&mut EditableText, With<NameBox>>,
    mut errors: Query<&mut Text, With<ProfileError>>,
    mut commands: Commands,
) {
    let mut show_error = |message: String| {
        for mut text in &mut errors {
            text.0.clone_from(&message);
        }
    };
    match *action.event() {
        ProfileAction::Select(i) => {
            if let Some(name) = save.0.profiles.get(i).cloned() {
                save.0.active_profile = Some(name);
                commands.trigger(ShowScreen(profiles_return.0));
            }
        }
        ProfileAction::Delete(i) => pending.0 = Some(i),
        ProfileAction::ConfirmDelete(yes) => {
            let Some(i) = pending.0.take() else {
                return;
            };
            if let Some(name) = save.0.profiles.get(i).cloned()
                && yes
            {
                save.0.delete_profile(&name);
                // The next profile moves up into its place (clamped, or the name box, when
                // the list is rebuilt).
                after.0 = Some(FocusTarget::Select(i));
            } else {
                after.0 = Some(FocusTarget::Delete(i));
            }
        }
        ProfileAction::Add => {
            let Ok(mut name_box) = name_boxes.single_mut() else {
                return;
            };
            let typed = name_box.value().to_string();
            match save.0.add_profile(&typed) {
                Ok(_) => {
                    name_box.clear();
                    show_error(String::new());
                    commands.trigger(ShowScreen(profiles_return.0));
                }
                Err(error) => show_error(error.to_string()),
            }
        }
        ProfileAction::QuickAdd => {
            save.0.quick_add_profile();
            commands.trigger(ShowScreen(profiles_return.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::{text::EditableText, ui_widgets::Activate};

    use super::*;
    use crate::{progress::NameError, save::Save, state::MenuScreen};

    /// The menu on the profiles screen, with the given profiles (none active).
    fn profiles_app(names: &[&str]) -> App {
        let mut app = super::super::tests::app(None);
        {
            let mut save = app.world_mut().resource_mut::<Save>();
            for name in names {
                save.0.add_profile(name).unwrap();
            }
            save.0.active_profile = None;
        }
        reopen(&mut app);
        app
    }

    /// Leave and re-enter the profiles screen, as if arriving with the current save.
    fn reopen(app: &mut App) {
        for screen in [MenuScreen::Home, MenuScreen::Profiles] {
            app.world_mut()
                .resource_mut::<NextState<MenuScreen>>()
                .set(screen);
            app.update();
        }
        app.update();
    }

    fn press(app: &mut App, action: ProfileAction) {
        let entity = app
            .world_mut()
            .query::<(Entity, &ProfileAction)>()
            .iter(app.world())
            .find(|(_, a)| **a == action)
            .map(|(entity, _)| entity)
            .unwrap_or_else(|| panic!("no {action:?} button"));
        app.world_mut().trigger(Activate { entity });
        app.update();
        app.update();
    }

    fn screen(app: &App) -> MenuScreen {
        *app.world().resource::<State<MenuScreen>>().get()
    }

    fn profiles(app: &App) -> Vec<String> {
        app.world().resource::<Save>().0.profiles.clone()
    }

    #[test]
    fn quick_add_creates_and_selects_a_profile() {
        let mut app = profiles_app(&[]);
        assert_eq!(screen(&app), MenuScreen::Profiles);
        press(&mut app, ProfileAction::QuickAdd);
        let save = &app.world().resource::<Save>().0;
        assert_eq!(save.profiles, vec!["Player 1".to_string()]);
        assert_eq!(save.active_profile.as_deref(), Some("Player 1"));
        assert_eq!(screen(&app), MenuScreen::Home);
    }

    #[test]
    fn selecting_a_profile_makes_it_active() {
        let mut app = profiles_app(&["Ana", "Bo"]);
        press(&mut app, ProfileAction::Select(1));
        let save = &app.world().resource::<Save>().0;
        assert_eq!(save.active_profile.as_deref(), Some("Bo"));
        assert_eq!(screen(&app), MenuScreen::Home);
    }

    fn focused_action(app: &App) -> Option<ProfileAction> {
        let focused = app
            .world()
            .resource::<bevy::input_focus::InputFocus>()
            .get()?;
        app.world().get::<ProfileAction>(focused).copied()
    }

    #[test]
    fn screen_opens_on_the_active_or_first_profile() {
        let app = profiles_app(&["Ana", "Bo"]);
        assert_eq!(focused_action(&app), Some(ProfileAction::Select(0)));

        let mut app = profiles_app(&["Ana", "Bo"]);
        app.world_mut().resource_mut::<Save>().0.active_profile = Some("Bo".into());
        reopen(&mut app);
        assert_eq!(focused_action(&app), Some(ProfileAction::Select(1)));
    }

    #[test]
    fn delete_needs_confirmation() {
        let mut app = profiles_app(&["Ana", "Bo"]);
        press(&mut app, ProfileAction::Delete(0));
        assert_eq!(profiles(&app), ["Ana", "Bo"]);
        press(&mut app, ProfileAction::ConfirmDelete(false));
        assert_eq!(profiles(&app), ["Ana", "Bo"]);

        press(&mut app, ProfileAction::Delete(0));
        press(&mut app, ProfileAction::ConfirmDelete(true));
        assert_eq!(profiles(&app), ["Bo"]);
        assert_eq!(screen(&app), MenuScreen::Profiles);

        // Focus landed on something that still exists.
        let focused = app
            .world()
            .resource::<bevy::input_focus::InputFocus>()
            .get()
            .expect("something is focused");
        assert!(app.world().get_entity(focused).is_ok());
    }

    #[test]
    fn clicking_the_name_box_focuses_it() {
        use bevy::input_focus::{AcquireFocus, InputFocus, pointer_focus::PointerFocusPlugin};
        use bevy::window::PrimaryWindow;

        let mut app = profiles_app(&["Ana"]);
        // What a click does in the real app: ask for focus on the clicked entity.
        app.add_plugins(PointerFocusPlugin);
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        let name_box = app
            .world_mut()
            .query_filtered::<Entity, With<NameBox>>()
            .single(app.world())
            .unwrap();
        app.world_mut().trigger(AcquireFocus {
            focused_entity: name_box,
            window,
        });
        app.update();
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(name_box));
    }

    #[test]
    fn the_name_box_shows_focus() {
        let mut app = profiles_app(&["Ana"]);
        let name_box = app
            .world_mut()
            .query_filtered::<Entity, With<NameBox>>()
            .single(app.world())
            .unwrap();
        let border = |app: &App| *app.world().get::<BorderColor>(name_box).unwrap();
        let before = border(&app);
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(name_box, bevy::input_focus::FocusCause::Navigated);
        app.update();
        assert_ne!(border(&app), before);
    }

    #[test]
    fn invalid_name_shows_reason() {
        let mut app = profiles_app(&[]);
        let name_box = app
            .world_mut()
            .query_filtered::<Entity, With<NameBox>>()
            .single(app.world())
            .unwrap();
        app.world_mut()
            .entity_mut(name_box)
            .insert(EditableText::new("   "));
        press(&mut app, ProfileAction::Add);
        assert!(profiles(&app).is_empty());
        let error = app
            .world_mut()
            .query_filtered::<&Text, With<ProfileError>>()
            .single(app.world())
            .unwrap();
        assert_eq!(error.0, NameError::Empty.to_string());
    }

    #[test]
    fn typed_name_is_added_and_selected() {
        let mut app = profiles_app(&[]);
        let name_box = app
            .world_mut()
            .query_filtered::<Entity, With<NameBox>>()
            .single(app.world())
            .unwrap();
        app.world_mut()
            .entity_mut(name_box)
            .insert(EditableText::new(" Sam "));
        press(&mut app, ProfileAction::Add);
        let save = &app.world().resource::<Save>().0;
        assert_eq!(save.profiles, ["Sam"]);
        assert_eq!(save.active_profile.as_deref(), Some("Sam"));
        assert_eq!(screen(&app), MenuScreen::Home);
    }

    /// Presses Esc for one frame.
    fn press_esc(app: &mut App) {
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::Escape);
        app.insert_resource(keys);
        app.update();
        app.insert_resource(ButtonInput::<KeyCode>::default());
        app.update();
    }

    fn pending_delete(app: &App) -> Option<usize> {
        app.world().resource::<PendingDelete>().0
    }

    #[test]
    fn back_cancels_a_pending_delete() {
        // No active profile: Back has nowhere to go, but still cancels the question.
        let mut app = profiles_app(&["Ana"]);
        press(&mut app, ProfileAction::Delete(0));
        assert_eq!(pending_delete(&app), Some(0));
        press_esc(&mut app);
        assert_eq!(pending_delete(&app), None);
        assert_eq!(screen(&app), MenuScreen::Profiles);
        assert_eq!(profiles(&app), ["Ana"]);

        // With an active profile, the first Back only cancels; the next one leaves.
        let mut app = profiles_app(&["Ana", "Bo"]);
        app.world_mut().resource_mut::<Save>().0.active_profile = Some("Ana".into());
        press(&mut app, ProfileAction::Delete(1));
        press_esc(&mut app);
        assert_eq!(pending_delete(&app), None);
        assert_eq!(screen(&app), MenuScreen::Profiles);
        assert_eq!(profiles(&app), ["Ana", "Bo"]);
        assert_eq!(focused_action(&app), Some(ProfileAction::Delete(1)));
        press_esc(&mut app);
        assert_eq!(screen(&app), MenuScreen::Home);
    }

    #[test]
    fn focus_after_delete_is_sensible() {
        // "No": back on the Delete button that asked.
        let mut app = profiles_app(&["A", "B", "C"]);
        press(&mut app, ProfileAction::Delete(1));
        press(&mut app, ProfileAction::ConfirmDelete(false));
        assert_eq!(focused_action(&app), Some(ProfileAction::Delete(1)));

        // "Yes": on the profile that moved up into its place.
        press(&mut app, ProfileAction::Delete(1));
        press(&mut app, ProfileAction::ConfirmDelete(true));
        assert_eq!(profiles(&app), ["A", "C"]);
        assert_eq!(focused_action(&app), Some(ProfileAction::Select(1)));

        // Deleting the last one: on the new last one.
        press(&mut app, ProfileAction::Delete(1));
        press(&mut app, ProfileAction::ConfirmDelete(true));
        assert_eq!(profiles(&app), ["A"]);
        assert_eq!(focused_action(&app), Some(ProfileAction::Select(0)));

        // Deleting the only one: on the name box, to type a new one.
        press(&mut app, ProfileAction::Delete(0));
        press(&mut app, ProfileAction::ConfirmDelete(true));
        assert!(profiles(&app).is_empty());
        let focused = app
            .world()
            .resource::<bevy::input_focus::InputFocus>()
            .get();
        assert!(focused.is_some_and(|entity| app.world().get::<NameBox>(entity).is_some()));
    }
}
