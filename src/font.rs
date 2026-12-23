//! The game's font: Meslo LG, with the icons in [`crate::icons`].
//!
//! It's built into the program (`include_bytes!`) rather than loaded as an asset, so the very
//! first screen, which waits for the assets, can already show text.
use bevy::prelude::*;

/// The font file. `nur font` makes it; see `assets/fonts/README.md`.
pub const FONT: &[u8] = include_bytes!("../assets/fonts/MesloLGS-bevy-ball.ttf");

/// Makes [`FONT`] the font of all text that doesn't ask for another.
///
/// Text uses the font stored under the *default* asset id unless told otherwise, and Bevy puts
/// a small built-in font there. This replaces that, so add it after `DefaultPlugins`.
pub struct FontPlugin;

impl Plugin for FontPlugin {
    fn build(&self, app: &mut App) {
        // Headless tests have no fonts at all.
        if let Some(mut fonts) = app.world_mut().get_resource_mut::<Assets<Font>>() {
            fonts
                .insert(AssetId::default(), Font::from_bytes(FONT.to_vec()))
                .expect("the default asset id can always be replaced");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use skrifa::{
        FontRef, MetadataProvider,
        instance::{LocationRef, Size},
    };

    use super::*;
    use crate::icons;

    fn font() -> FontRef<'static> {
        FontRef::new(FONT).expect("a readable font")
    }

    #[test]
    fn the_font_has_every_icon() {
        for icon in icons::ALL {
            assert!(font().charmap().map(*icon).is_some(), "{icon:?} is missing");
        }
    }

    #[test]
    fn the_font_has_no_other_icons() {
        let private_use = |code: &u32| (0xE000..=0xF8FF).contains(code) || *code >= 0xF0000;
        let has: BTreeSet<u32> = font()
            .charmap()
            .mappings()
            .map(|(code, _)| code)
            .filter(private_use)
            .collect();
        let wanted: BTreeSet<u32> = icons::ALL.iter().map(|&icon| icon as u32).collect();
        assert_eq!(has, wanted);
    }

    #[test]
    fn the_font_has_letters_for_names() {
        for letter in "AZaz09 éÅñßŁőΩλЖя×–…".chars() {
            assert!(font().charmap().map(letter).is_some(), "no {letter:?}");
        }
    }

    #[test]
    fn letters_are_all_as_wide() {
        // The scorecard and the top tens line their columns up with spaces.
        let font = font();
        let widths = font.glyph_metrics(Size::new(100.0), LocationRef::default());
        let width = |letter| widths.advance_width(font.charmap().map(letter).unwrap());
        for letter in ['W', '0', '×', ' '] {
            assert_eq!(width(letter), width('i'), "{letter:?}");
        }
    }
}
