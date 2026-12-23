//! The rules of a round of putt, as plain data: no ECS, so they're easy to test. The systems in
//! the parent module feed it what happens in the game world.

/// A hole ends, unsunk, once a player has taken this many strokes.
pub const MAX_STROKES: u32 = 10;

/// How a player did on one hole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HoleScore {
    pub strokes: u32,
    /// False if they ran out of strokes first.
    pub sunk: bool,
}

/// What happens after a ball has come to rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    /// The same player putts again.
    SamePlayer,
    /// It's this player's turn.
    Player(usize),
    /// Everyone has finished the hole.
    HoleOver,
}

/// A round: some players (numbered from 0) playing some holes (numbered from 0).
///
/// A player finishes the hole before the next one plays it, and the starting player moves along
/// by one each hole. Anything reported about a player who has finished the hole is ignored, so
/// a ball that sinks and then "falls" in the same moment is simply sunk.
#[derive(Debug, Clone, PartialEq)]
pub struct Round {
    pars: Vec<u32>,
    hole: usize,
    /// Strokes on this hole, per player.
    strokes: Vec<u32>,
    /// `scores[player][hole]`.
    scores: Vec<Vec<Option<HoleScore>>>,
}

impl Round {
    /// Starts a round at its first hole. Needs at least one player and one hole.
    pub fn new(players: usize, pars: Vec<u32>) -> Self {
        assert!(
            players > 0 && !pars.is_empty(),
            "a round needs players and holes"
        );
        Self {
            hole: 0,
            strokes: vec![0; players],
            scores: vec![vec![None; pars.len()]; players],
            pars,
        }
    }

    /// The hole being played.
    pub fn hole(&self) -> usize {
        self.hole
    }

    pub fn holes(&self) -> usize {
        self.pars.len()
    }

    pub fn par(&self, hole: usize) -> u32 {
        self.pars[hole]
    }

    pub fn players(&self) -> usize {
        self.scores.len()
    }

    /// Whose turn it is: the first in this hole's order who hasn't finished it. (Once everyone
    /// has, it stays on the hole's last player.)
    pub fn current(&self) -> usize {
        let nth = |i: usize| (self.hole + i) % self.players();
        (0..self.players())
            .map(nth)
            .find(|&player| !self.finished(player))
            .unwrap_or(nth(self.players() - 1))
    }

    /// Strokes `player` has taken on this hole.
    pub fn strokes(&self, player: usize) -> u32 {
        self.strokes[player]
    }

    /// How `player` did on `hole`, once they've finished it.
    pub fn score(&self, player: usize, hole: usize) -> Option<HoleScore> {
        self.scores[player][hole]
    }

    /// Whether `player` has finished this hole.
    pub fn finished(&self, player: usize) -> bool {
        self.score(player, self.hole).is_some()
    }

    /// `player` hit their ball.
    pub fn shoot(&mut self, player: usize) {
        self.add_stroke(player);
    }

    /// `player`'s ball left the course: one extra stroke.
    pub fn fell(&mut self, player: usize) {
        self.add_stroke(player);
    }

    fn add_stroke(&mut self, player: usize) {
        if !self.finished(player) {
            self.strokes[player] = (self.strokes[player] + 1).min(MAX_STROKES);
        }
    }

    /// `player`'s ball dropped into the cup.
    pub fn sink(&mut self, player: usize) {
        self.finish(player, true);
    }

    fn finish(&mut self, player: usize, sunk: bool) {
        if !self.finished(player) {
            self.scores[player][self.hole] = Some(HoleScore {
                strokes: self.strokes[player],
                sunk,
            });
        }
    }

    /// `player`'s ball is done moving: sunk, at rest, or put back. Says what happens next.
    pub fn settle(&mut self, player: usize) -> Next {
        if self.strokes[player] >= MAX_STROKES {
            self.finish(player, false);
        }
        if !self.finished(player) {
            return Next::SamePlayer;
        }
        let next = self.current();
        if self.finished(next) {
            Next::HoleOver
        } else {
            Next::Player(next)
        }
    }

    /// Moves on to the next hole. Returns false, changing nothing, on the last one.
    pub fn next_hole(&mut self) -> bool {
        if self.hole + 1 >= self.holes() {
            return false;
        }
        self.hole += 1;
        self.strokes.fill(0);
        true
    }

    /// Whether everyone has finished the last hole.
    pub fn over(&self) -> bool {
        self.on_last_hole() && (0..self.players()).all(|player| self.finished(player))
    }

    pub fn on_last_hole(&self) -> bool {
        self.hole + 1 == self.holes()
    }

    /// The same players and holes, from the start.
    pub fn restarted(&self) -> Self {
        Self::new(self.players(), self.pars.clone())
    }

    /// `player`'s strokes over the holes they've finished.
    pub fn total(&self, player: usize) -> u32 {
        self.scores[player]
            .iter()
            .flatten()
            .map(|score| score.strokes)
            .sum()
    }

    /// The players with the lowest total: several of them if it's a tie.
    pub fn winners(&self) -> Vec<usize> {
        let players = 0..self.players();
        let lowest = players.clone().map(|player| self.total(player)).min();
        players
            .filter(|&player| Some(self.total(player)) == lowest)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `player` putts and sinks it.
    fn ace(round: &mut Round, player: usize) -> Next {
        round.shoot(player);
        round.sink(player);
        round.settle(player)
    }

    #[test]
    fn a_player_finishes_the_hole_before_the_next() {
        let mut round = Round::new(2, vec![2]);
        assert_eq!(round.current(), 0);
        round.shoot(0);
        assert_eq!(round.settle(0), Next::SamePlayer);
        assert_eq!(ace(&mut round, 0), Next::Player(1));
        assert_eq!(round.current(), 1);
        assert_eq!(ace(&mut round, 1), Next::HoleOver);
        let score = |strokes| {
            Some(HoleScore {
                strokes,
                sunk: true,
            })
        };
        assert_eq!((round.score(0, 0), round.score(1, 0)), (score(2), score(1)));
    }

    #[test]
    fn the_starting_player_moves_along() {
        let mut round = Round::new(3, vec![2; 4]);
        let mut orders = Vec::new();
        loop {
            let mut order = vec![round.current()];
            while let Next::Player(next) = ace(&mut round, *order.last().unwrap()) {
                order.push(next);
            }
            orders.push(order);
            if !round.next_hole() {
                break;
            }
        }
        assert_eq!(orders, [[0, 1, 2], [1, 2, 0], [2, 0, 1], [0, 1, 2]]);
        assert_eq!(round.hole(), 3, "stays on the last hole");
    }

    #[test]
    fn falling_costs_a_stroke() {
        let mut round = Round::new(1, vec![2]);
        round.shoot(0);
        round.fell(0);
        assert_eq!(round.strokes(0), 2);
        assert_eq!(round.settle(0), Next::SamePlayer);
    }

    /// Nine strokes taken, none sunk.
    fn nine_strokes() -> Round {
        let mut round = Round::new(1, vec![2]);
        for _ in 0..9 {
            round.shoot(0);
            assert_eq!(round.settle(0), Next::SamePlayer);
        }
        round
    }

    #[test]
    fn ten_strokes_end_the_hole() {
        let missed = Some(HoleScore {
            strokes: 10,
            sunk: false,
        });
        let mut round = nine_strokes();
        round.shoot(0);
        assert_eq!(round.settle(0), Next::HoleOver);
        assert_eq!(round.score(0, 0), missed);

        let mut round = nine_strokes();
        round.shoot(0);
        round.fell(0);
        assert_eq!(round.settle(0), Next::HoleOver);
        assert_eq!(round.score(0, 0), missed, "falling can't pass the limit");

        let mut round = nine_strokes();
        assert_eq!(ace(&mut round, 0), Next::HoleOver);
        assert_eq!(
            round.score(0, 0),
            Some(HoleScore {
                strokes: 10,
                sunk: true
            })
        );
    }

    #[test]
    fn sinking_wins_over_falling() {
        let mut round = Round::new(1, vec![2]);
        round.shoot(0);
        round.sink(0);
        round.fell(0);
        round.sink(0);
        assert_eq!(
            round.score(0, 0),
            Some(HoleScore {
                strokes: 1,
                sunk: true
            })
        );
    }

    #[test]
    fn ties_share_the_win() {
        let mut round = Round::new(3, vec![2]);
        ace(&mut round, 0);
        ace(&mut round, 1);
        round.shoot(2);
        ace(&mut round, 2);
        assert_eq!(round.winners(), [0, 1]);
        assert_eq!((round.total(1), round.total(2)), (1, 2));

        let mut round = Round::new(2, vec![2]);
        round.shoot(0);
        ace(&mut round, 0);
        ace(&mut round, 1);
        assert_eq!(round.winners(), [1]);
    }
}
