//! The game's icons: characters of the UI font, so they go in any text and take its colour.
//!
//! Fonts can hold pictures at "private use" code points, which no language uses. These come
//! from the [Material Design Icons] in Nerd Fonts; look for more at
//! <https://www.nerdfonts.com/cheat-sheet> (only names starting with `md-`). The game's font has
//! just the ones below, so after adding one here (and to [`ALL`]), run `nur font`.
//!
//! [Material Design Icons]: https://github.com/Templarian/MaterialDesign

/// Up a screen.
pub const BACK: char = '\u{f004d}';
/// The previous one, e.g. of the profiles in stats.
pub const PREV: char = '\u{f0141}';
/// The next one.
pub const NEXT: char = '\u{f0142}';
/// An earned star.
pub const STAR: char = '\u{f04ce}';
/// A star not earned yet.
pub const STAR_OUTLINE: char = '\u{f04d2}';
pub const COIN: char = '\u{f0b38}';
/// The goal is open.
pub const OPEN: char = '\u{f0fc6}';
pub const PROFILE: char = '\u{f0004}';
pub const ADD: char = '\u{f0014}';
pub const DELETE: char = '\u{f0a79}';
pub const PLAY: char = '\u{f040a}';
pub const RETRY: char = '\u{f0709}';
/// On to the next level or hole.
pub const SKIP: char = '\u{f04ad}';
pub const MENU: char = '\u{f035c}';
/// Cancel, or close.
pub const CLOSE: char = '\u{f0156}';
pub const CALIBRATE: char = '\u{f14f1}';
pub const MOTION: char = '\u{f0475}';
pub const STATS: char = '\u{f0d25}';
pub const HOP: char = '\u{f0737}';
pub const DOUBLE_HOP: char = '\u{f013f}';
pub const BOOST: char = '\u{f0238}';
/// The "original" mini-game: tilting.
pub const TILT_GAME: char = '\u{f0464}';
pub const PUTT_GAME: char = '\u{f0823}';

/// Every icon above. A test checks that the font has exactly these.
pub const ALL: &[char] = &[
    BACK,
    PREV,
    NEXT,
    STAR,
    STAR_OUTLINE,
    COIN,
    OPEN,
    PROFILE,
    ADD,
    DELETE,
    PLAY,
    RETRY,
    SKIP,
    MENU,
    CLOSE,
    CALIBRATE,
    MOTION,
    STATS,
    HOP,
    DOUBLE_HOP,
    BOOST,
    TILT_GAME,
    PUTT_GAME,
];
