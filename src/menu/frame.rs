//! The frame every menu screen shares: a header that stays put, a list that scrolls when it's
//! too long, and a footer that stays put.
//!
//! There's no separate layout for phones held upright. [`tile_grid`] fits as many columns as
//! there's room for, so the screens re-flow by themselves when the window changes shape.
use bevy::prelude::*;

use super::{Back, ShowScreen};
use crate::{
    icons,
    state::MenuScreen,
    ui::{BUTTON_HEIGHT, ButtonRole, button_sized, icon_button, label, scroll_column, with_icon},
};

/// The narrowest a tile may be before there are fewer columns.
pub const TILE_MIN: f32 = 340.0;
/// Content doesn't get wider than this on a big window.
const MAX_WIDTH: f32 = 1240.0;

/// Marks a frame's header (so tests can check that it's on screen).
#[derive(Component, Debug)]
pub struct FrameHeader;

/// Marks a frame's footer.
#[derive(Component, Debug)]
pub struct FrameFooter;

/// The header's Back button.
#[derive(Component, Debug)]
pub struct BackButton;

/// What a screen's header shows.
#[derive(Debug, Default)]
pub struct Header {
    pub title: String,
    /// A Back button before the title.
    pub back: bool,
    /// The playing profile, on a button that opens the profiles.
    pub profile: Option<String>,
}

/// The parts of a frame that a screen fills in.
#[derive(Debug, Clone, Copy)]
pub struct Frame {
    /// The whole screen, a column of header, list and footer.
    pub root: Entity,
    pub list: Entity,
    pub footer: Entity,
}

/// Spawns a screen's frame, which goes away with the screen.
pub fn spawn_frame(commands: &mut Commands, screen: MenuScreen, header: Header) -> Frame {
    let root = commands
        .spawn((
            Name::new(format!("{screen:?} screen")),
            DespawnOnExit(screen),
            Node {
                width: percent(100),
                height: percent(100),
                // Without these the screen grows past the window to fit its content, instead of
                // letting its list scroll and its footer wrap.
                min_width: px(0),
                min_height: px(0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                padding: UiRect::all(px(16)),
                row_gap: px(16),
                ..default()
            },
            BackgroundColor(Color::srgb(0.08, 0.09, 0.12)),
        ))
        .id();
    let wide = Node {
        width: percent(100),
        max_width: px(MAX_WIDTH),
        flex_shrink: 0.0,
        align_items: AlignItems::Center,
        column_gap: px(12),
        row_gap: px(12),
        ..default()
    };
    commands
        .spawn((FrameHeader, wide.clone(), ChildOf(root)))
        .with_children(|row| {
            if header.back {
                row.spawn((BackButton, icon_button(icons::BACK, Back), ButtonRole::Menu));
            }
            row.spawn((
                label(header.title, 32.0),
                // Takes the space left over, which pushes the profile to the right edge.
                Node {
                    flex_grow: 1.0,
                    ..default()
                },
            ));
            if let Some(name) = header.profile {
                row.spawn((
                    button_sized(
                        label(with_icon(icons::PROFILE, &name), 20.0),
                        ShowScreen(MenuScreen::Profiles),
                        Node {
                            padding: UiRect::axes(px(12), px(12)),
                            min_height: px(BUTTON_HEIGHT),
                            border_radius: BorderRadius::all(px(8)),
                            align_items: AlignItems::Center,
                            ..default()
                        },
                    ),
                    ButtonRole::Menu,
                ));
            }
        });
    // `entry` changes just these fields of the `Node` that `scroll_column` brings.
    let list = commands
        .spawn((scroll_column(px(12)), ChildOf(root)))
        .entry::<Node>()
        .and_modify(|mut node| {
            node.width = percent(100);
            node.max_width = px(MAX_WIDTH);
            // All the height that the header and footer leave.
            node.flex_grow = 1.0;
            node.flex_basis = px(0);
        })
        .entity()
        .id();
    let footer = commands
        .spawn((
            FrameFooter,
            Node {
                justify_content: JustifyContent::Center,
                flex_wrap: FlexWrap::Wrap,
                ..wide
            },
            ChildOf(root),
        ))
        .id();
    Frame { root, list, footer }
}

/// A grid of equally wide tiles: as many columns as fit, each at least [`TILE_MIN`] wide.
pub fn tile_grid() -> impl Bundle {
    Node {
        display: Display::Grid,
        width: percent(100),
        // Its rows keep their height; the list around it scrolls instead.
        flex_shrink: 0.0,
        grid_template_columns: vec![RepeatedGridTrack::minmax(
            GridTrackRepetition::AutoFill,
            MinTrackSizingFunction::Px(TILE_MIN),
            MaxTrackSizingFunction::Fraction(1.0),
        )],
        column_gap: px(12),
        row_gap: px(12),
        ..default()
    }
}

/// The box of a tile: its lines one above the other.
pub fn tile_node() -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        justify_content: JustifyContent::Center,
        row_gap: px(6),
        padding: UiRect::axes(px(16), px(10)),
        min_height: px(BUTTON_HEIGHT),
        border_radius: BorderRadius::all(px(8)),
        ..default()
    }
}

/// A tile's first line: `left`, and `right` at the other end.
pub fn tile_line(left: impl Bundle, right: impl Bundle) -> impl Bundle {
    (
        Node {
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            column_gap: px(12),
            ..default()
        },
        children![left, right],
    )
}
