//! Home: a card per mini-game. Each opens that mini-game's own page.
use bevy::prelude::*;

use super::{
    OpenGame, ReturnFocus,
    frame::{Header, spawn_frame, tile_grid, tile_line, tile_node},
};
use crate::{
    level::{LevelSet, LevelSets},
    minigames::MiniGameKind,
    save::Save,
    state::MenuScreen,
    ui::{DefaultFocus, button_sized, label, star_total, with_icon},
};

/// A mini-game's card.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameCard(pub MiniGameKind);

pub(super) fn build(app: &mut App) {
    app.add_systems(OnEnter(MenuScreen::Home), spawn);
}

fn spawn(
    mut commands: Commands,
    save: Res<Save>,
    sets: Option<Res<LevelSets>>,
    set_assets: Option<Res<Assets<LevelSet>>>,
    mut focus: ResMut<ReturnFocus>,
) {
    // Focus the card of the page we came back from, else the first.
    let focused = match std::mem::take(&mut *focus) {
        ReturnFocus::Card(kind) => kind,
        _ => MiniGameKind::ALL[0],
    };
    let profile = save.0.active_profile.clone();
    let frame = spawn_frame(
        &mut commands,
        MenuScreen::Home,
        Header {
            title: "bevy-ball".into(),
            back: false,
            profile: profile.clone(),
        },
    );
    let grid = commands.spawn((tile_grid(), ChildOf(frame.list))).id();
    for kind in MiniGameKind::ALL {
        let levels = super::levels_of(kind, sets.as_deref(), set_assets.as_deref());
        let files: Vec<&str> = levels.iter().map(|level| level.file.as_str()).collect();
        let earned = profile
            .as_ref()
            .map_or(0, |name| save.0.star_total_in(name, kind, &files));
        let mut card = commands.spawn((
            GameCard(kind),
            button_sized(
                (
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: px(10),
                        ..default()
                    },
                    children![
                        label(with_icon(kind.icon(), kind.name()), 36.0),
                        tile_line(
                            label(format!("{} {}", files.len(), kind.level_word()), 22.0),
                            label(
                                format!("{earned} / {}", star_total(files.len() as u32 * 3)),
                                22.0
                            ),
                        ),
                    ],
                ),
                OpenGame(kind),
                Node {
                    padding: UiRect::all(px(20)),
                    ..tile_node()
                },
            ),
            ChildOf(grid),
        ));
        if kind == focused {
            card.insert(DefaultFocus);
        }
    }
}
