//! The rules of one attempt at an "original" level, as plain data: no ECS, so they're easy to
//! test. The systems in `mod.rs` feed it what happens in the game world.
use crate::level::LevelBounds;

/// Why an attempt failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailReason {
    TimeUp,
    Fell,
}

/// How an attempt ended.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Outcome {
    Won { time_left: f32, coins: u32 },
    Failed(FailReason),
}

/// One attempt at a level.
///
/// Within a frame, apply what happened (coins, goal, falling) *before* [`RunState::tick`], so a
/// goal reached on the frame the clock runs out still counts.
#[derive(Debug, Clone, PartialEq)]
pub struct RunState {
    /// The level's time limit, in seconds.
    pub time_limit: f32,
    /// Seconds left on the clock.
    pub time_left: f32,
    /// Coins collected so far.
    pub coins: u32,
    /// Coins needed to open the goal.
    pub coins_required: u32,
    outcome: Option<Outcome>,
}

impl RunState {
    pub fn new(time_limit: f32, coins_required: u32) -> Self {
        Self {
            time_limit,
            time_left: time_limit,
            coins: 0,
            coins_required,
            outcome: None,
        }
    }

    /// Whether the attempt has ended (after which nothing changes it).
    fn over(&self) -> bool {
        self.outcome.is_some()
    }

    pub fn collect(&mut self, value: u32) {
        if !self.over() {
            self.coins += value;
        }
    }

    pub fn goal_unlocked(&self) -> bool {
        self.coins >= self.coins_required
    }

    /// The ball touched the goal. Ignored while it's locked.
    pub fn reach_goal(&mut self) {
        if !self.over() && self.goal_unlocked() {
            self.outcome = Some(Outcome::Won {
                time_left: self.time_left,
                coins: self.coins,
            });
        }
    }

    pub fn fall(&mut self) {
        if !self.over() {
            self.outcome = Some(Outcome::Failed(FailReason::Fell));
        }
    }

    /// Runs the clock down by `dt` seconds.
    pub fn tick(&mut self, dt: f32) {
        if self.over() {
            return;
        }
        self.time_left = (self.time_left - dt).max(0.0);
        if self.time_left == 0.0 {
            self.outcome = Some(Outcome::Failed(FailReason::TimeUp));
        }
    }

    pub fn outcome(&self) -> Option<&Outcome> {
        self.outcome.as_ref()
    }
}

/// Whether a ball at height `ball_y` is far enough below the level to have fallen off, even if
/// the level has no `fall_zone` to catch it.
pub fn fell_below(ball_y: f32, bounds: &LevelBounds, margin: f32) -> bool {
    ball_y < bounds.min_y - margin
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collect_unlocks_goal_at_required() {
        let mut run = RunState::new(60.0, 2);
        assert!(!run.goal_unlocked());
        run.collect(1);
        assert!(!run.goal_unlocked());
        run.collect(1);
        assert!(run.goal_unlocked());
        assert_eq!(run.coins, 2);
    }

    #[test]
    fn no_coins_required_means_open_goal() {
        assert!(RunState::new(60.0, 0).goal_unlocked());
    }

    #[test]
    fn locked_goal_is_ignored() {
        let mut run = RunState::new(60.0, 1);
        run.reach_goal();
        assert_eq!(run.outcome(), None);
    }

    #[test]
    fn reaching_open_goal_wins() {
        let mut run = RunState::new(60.0, 1);
        run.collect(1);
        run.tick(10.0);
        run.reach_goal();
        assert_eq!(
            run.outcome(),
            Some(&Outcome::Won {
                time_left: 50.0,
                coins: 1
            })
        );
    }

    #[test]
    fn goal_on_last_frame_wins() {
        let mut run = RunState::new(0.01, 0);
        run.reach_goal();
        run.tick(0.02);
        assert!(matches!(run.outcome(), Some(Outcome::Won { .. })));
    }

    #[test]
    fn time_up_fails() {
        let mut run = RunState::new(1.0, 0);
        run.tick(0.6);
        assert_eq!(run.outcome(), None);
        run.tick(0.6);
        assert_eq!(run.outcome(), Some(&Outcome::Failed(FailReason::TimeUp)));
        assert_eq!(run.time_left, 0.0);
    }

    #[test]
    fn falling_fails() {
        let mut run = RunState::new(60.0, 0);
        run.fall();
        assert_eq!(run.outcome(), Some(&Outcome::Failed(FailReason::Fell)));
    }

    #[test]
    fn outcome_is_final() {
        let mut run = RunState::new(60.0, 0);
        run.reach_goal();
        run.fall();
        run.collect(5);
        run.tick(100.0);
        assert!(matches!(run.outcome(), Some(Outcome::Won { coins: 0, .. })));
    }

    #[test]
    fn falling_below_level_fails() {
        let bounds = LevelBounds { min_y: -5.0 };
        assert!(fell_below(-10.0, &bounds, 3.0));
        assert!(!fell_below(-7.9, &bounds, 3.0));
    }
}
