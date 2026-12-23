//! The mini-games on offer.
//!
//! Each mini-game is one variant of [`MiniGameKind`] plus a plugin whose systems only run while
//! its [`MiniGame`] state is active. Shared pieces (ball, tilt, camera, levels) live outside
//! this module, so a new mini-game only adds its own rules.
use crate::{icons, state::MiniGame};

pub mod original;
pub mod putt;

/// One of the mini-games.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MiniGameKind {
    /// The classic mode: tilt the level, collect coins, reach the goal in time.
    #[default]
    Original,
    /// Aim and putt a ball into the hole in few strokes, taking turns.
    Putt,
}

impl MiniGameKind {
    /// Every mini-game, in menu order.
    pub const ALL: [MiniGameKind; 2] = [MiniGameKind::Original, MiniGameKind::Putt];

    /// A short, stable name, used in asset paths (`levels/<key>/`) and saved stats.
    pub fn key(self) -> &'static str {
        match self {
            MiniGameKind::Original => "original",
            MiniGameKind::Putt => "putt",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.key() == key)
    }

    /// The name shown to players.
    pub fn name(self) -> &'static str {
        match self {
            MiniGameKind::Original => "Original",
            MiniGameKind::Putt => "Putt",
        }
    }

    /// The icon beside its name.
    pub fn icon(self) -> char {
        match self {
            MiniGameKind::Original => icons::TILT_GAME,
            MiniGameKind::Putt => icons::PUTT_GAME,
        }
    }

    /// What its levels are called, several at a time.
    pub fn level_word(self) -> &'static str {
        match self {
            MiniGameKind::Original => "levels",
            MiniGameKind::Putt => "holes",
        }
    }

    /// How to play, one point per line, the goal first.
    pub fn how_to_play(self) -> &'static [&'static str] {
        match self {
            MiniGameKind::Original => &[
                "Tilt the level to roll your ball to the goal before time runs out.",
                "The goal opens once you've collected enough coins.",
                "Don't fall off! Falling or running out of time means trying again.",
            ],
            MiniGameKind::Putt => &[
                "Putt your ball into the hole in as few strokes as you can.",
                "Par is how many a good player needs.",
                "Off the course? You go back to where you hit from, plus one stroke.",
            ],
        }
    }

    /// The state that runs this mini-game's systems.
    pub fn state(self) -> MiniGame {
        match self {
            MiniGameKind::Original => MiniGame::Original,
            MiniGameKind::Putt => MiniGame::Putt,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_round_trip() {
        for kind in MiniGameKind::ALL {
            assert_eq!(MiniGameKind::from_key(kind.key()), Some(kind));
        }
        assert_eq!(MiniGameKind::from_key("chess"), None);
    }

    #[test]
    fn original_is_called_original() {
        assert_eq!(MiniGameKind::Original.key(), "original");
        assert_eq!(MiniGameKind::Original.name(), "Original");
        assert_eq!(MiniGameKind::Original.state(), MiniGame::Original);
        assert!(!MiniGameKind::Original.how_to_play().is_empty());
    }
}
