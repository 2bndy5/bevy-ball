//! The rules of progress: what a win earns, how the top ten is ranked, and how profiles behave.
//!
//! Everything here is plain Rust data and functions, with no Bevy systems. Keeping the rules
//! apart from the ECS means they can be tested directly (see the tests at the bottom), and the
//! game code only has to call them: the results screen calls [`SaveData::record_win`], the
//! profiles screen calls [`SaveData::add_profile`], and so on. [`crate::save`] turns
//! [`SaveData`] into a file.
use std::{cmp::Ordering, collections::BTreeMap, fmt};

use serde::{Deserialize, Serialize};

use crate::minigames::MiniGameKind;

/// The save format's version. Bump it (and add a migration) when [`SaveData`] changes shape.
pub const SAVE_VERSION: u32 = 1;
/// How many runs each level's leaderboard keeps.
pub const TOP_TEN: usize = 10;
/// The longest profile name, in characters.
pub const MAX_NAME_LEN: usize = 12;

/// A level's three star goals, from its `worldspawn` (`star_coins`, `star_time`,
/// `star_time_hard`).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct StarGoals {
    /// Collect at least this many coins.
    pub coins: u32,
    /// Finish with at least this many seconds left.
    pub time: f32,
    /// Finish with at least this many seconds left (the harder time star).
    pub time_hard: f32,
}

/// Which of a level's stars are earned, in the order coins, time, hard time.
pub type Stars = [bool; 3];

/// How many stars are earned.
pub fn star_count(stars: Stars) -> u32 {
    stars.iter().filter(|&&earned| earned).count() as u32
}

/// The stars a winning run earns. Meeting a goal exactly counts.
pub fn stars_for_win(goals: StarGoals, time_left: f32, coins: u32) -> Stars {
    [
        coins >= goals.coins,
        time_left >= goals.time,
        time_left >= goals.time_hard,
    ]
}

/// The stars a putt hole earns: sinking it, making par, beating par.
pub fn stars_for_hole(par: u32, strokes: u32, sunk: bool) -> Stars {
    [sunk, sunk && strokes <= par, sunk && strokes < par]
}

/// The key a putt course's records are saved under: its hole files, in order, joined by `+`. A
/// course that gains or loses holes gets a new key, because totals over different holes can't be
/// compared.
pub fn course_key(files: &[&str]) -> String {
    files.join("+")
}

/// The key a level's records are saved under: the mini-game and the level's file, e.g.
/// `"original/03_ramp_up.map"`. File names (not positions in `set.ron`) keep saves stable when
/// levels are reordered or added.
pub fn level_key(kind: MiniGameKind, file: &str) -> String {
    format!("{}/{file}", kind.key())
}

/// Everything that's saved between launches.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveData {
    /// [`SAVE_VERSION`] when written.
    pub version: u32,
    /// The profile playing now, if any.
    pub active_profile: Option<String>,
    /// Every profile, in the order they were made.
    pub profiles: Vec<String>,
    /// Per level (see [`level_key`]): each profile's record and the top ten.
    pub levels: BTreeMap<String, LevelRecord>,
    /// Putt's records. Saves from before putt don't have this; `default` fills in an empty one,
    /// which is why adding it needs no new [`SAVE_VERSION`].
    #[serde(default)]
    pub putt: PuttRecords,
}

impl Default for SaveData {
    fn default() -> Self {
        Self {
            version: SAVE_VERSION,
            active_profile: None,
            profiles: Vec::new(),
            levels: BTreeMap::new(),
            putt: PuttRecords::default(),
        }
    }
}

/// Every putt record.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct PuttRecords {
    /// Per hole (see [`level_key`]), each profile's record.
    pub holes: BTreeMap<String, BTreeMap<String, PuttHole>>,
    /// Per course (see [`course_key`]), bests and the top ten.
    pub courses: BTreeMap<String, CourseRecord>,
}

/// A profile's record on one putt hole.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct PuttHole {
    /// Stars earned so far, over all tries.
    pub stars: Stars,
    /// The fewest strokes it took to sink, if they ever have.
    pub fewest_strokes: Option<u32>,
}

/// One course's records.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct CourseRecord {
    /// Each profile's lowest total.
    pub best: BTreeMap<String, u32>,
    /// The lowest totals by anyone, best first; at most [`TOP_TEN`].
    pub top_ten: Vec<CourseEntry>,
}

/// One finished course on the leaderboard.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CourseEntry {
    pub profile: String,
    pub total: u32,
}

/// One level's records.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct LevelRecord {
    /// Each profile's stars and bests on this level.
    pub per_profile: BTreeMap<String, ProfileLevel>,
    /// The best runs by anyone, best first; at most [`TOP_TEN`].
    pub top_ten: Vec<TopTenEntry>,
}

/// A profile's record on one level. Only wins update it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ProfileLevel {
    /// Stars earned so far, over all runs.
    pub stars: Stars,
    /// The most seconds left at the goal, in any win.
    pub best_time_left: f32,
    /// The most coins collected, in any win.
    pub most_coins: u32,
}

/// One winning run on a level's leaderboard.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TopTenEntry {
    pub profile: String,
    /// Stars earned *in this run* (0–3).
    pub stars: u32,
    pub time_left: f32,
    pub coins: u32,
}

impl TopTenEntry {
    /// Leaderboard order: more stars, then more time left, then more coins.
    fn rank_cmp(&self, other: &Self) -> Ordering {
        self.stars
            .cmp(&other.stars)
            .then(self.time_left.total_cmp(&other.time_left))
            .then(self.coins.cmp(&other.coins))
    }
}

/// What a win earned, for the results screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WinReport {
    /// Stars this run met.
    pub run_stars: Stars,
    /// Stars this run met that the profile didn't have before.
    pub new_stars: Stars,
    /// The profile's stars on this level now, over all runs.
    pub level_stars: Stars,
    /// Where the run landed on the top ten (0 = first), or `None` if it didn't make it.
    pub rank: Option<usize>,
}

/// Why a profile name was refused. `Display` gives the message shown under the name box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameError {
    Empty,
    TooLong,
    Taken,
}

impl fmt::Display for NameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NameError::Empty => write!(f, "Type a name first."),
            NameError::TooLong => write!(f, "Names can be at most {MAX_NAME_LEN} characters."),
            NameError::Taken => write!(f, "Someone already has that name."),
        }
    }
}

impl SaveData {
    /// Records a win by `profile` on the level saved under `key`: stars (kept from earlier
    /// runs too), bests, and the top ten.
    pub fn record_win(
        &mut self,
        key: &str,
        profile: &str,
        goals: StarGoals,
        time_left: f32,
        coins: u32,
    ) -> WinReport {
        let run_stars = stars_for_win(goals, time_left, coins);
        let level = self.levels.entry(key.to_string()).or_default();

        let mine = level.per_profile.entry(profile.to_string()).or_default();
        let new_stars = std::array::from_fn(|i| run_stars[i] && !mine.stars[i]);
        for (held, earned) in mine.stars.iter_mut().zip(run_stars) {
            *held |= earned;
        }
        mine.best_time_left = mine.best_time_left.max(time_left);
        mine.most_coins = mine.most_coins.max(coins);
        let level_stars = mine.stars;

        let entry = TopTenEntry {
            profile: profile.to_string(),
            stars: star_count(run_stars),
            time_left,
            coins,
        };
        // Go in front of the first entry this run beats; ties stay behind earlier runs.
        let position = level
            .top_ten
            .iter()
            .position(|other| entry.rank_cmp(other) == Ordering::Greater)
            .unwrap_or(level.top_ten.len());
        let rank = (position < TOP_TEN).then_some(position);
        if rank.is_some() {
            level.top_ten.insert(position, entry);
            level.top_ten.truncate(TOP_TEN);
        }

        WinReport {
            run_stars,
            new_stars,
            level_stars,
            rank,
        }
    }

    /// Records `profile` finishing a putt hole: stars add up over tries, and the fewest strokes
    /// are kept if they sank it.
    pub fn record_hole(&mut self, key: &str, profile: &str, par: u32, strokes: u32, sunk: bool) {
        let hole = self.putt.holes.entry(key.to_string()).or_default();
        let mine = hole.entry(profile.to_string()).or_default();
        for (held, earned) in mine
            .stars
            .iter_mut()
            .zip(stars_for_hole(par, strokes, sunk))
        {
            *held |= earned;
        }
        if sunk {
            mine.fewest_strokes = Some(mine.fewest_strokes.map_or(strokes, |n| n.min(strokes)));
        }
    }

    /// Records `profile` finishing a whole putt course. Returns their place on its top ten
    /// (0 = first), if they made it.
    pub fn record_course(&mut self, key: &str, profile: &str, total: u32) -> Option<usize> {
        let course = self.putt.courses.entry(key.to_string()).or_default();
        course
            .best
            .entry(profile.to_string())
            .and_modify(|best| *best = total.min(*best))
            .or_insert(total);
        // Behind everyone at least as good: ties stay behind earlier rounds.
        let position = course.top_ten.partition_point(|entry| entry.total <= total);
        if position >= TOP_TEN {
            return None;
        }
        let profile = profile.to_string();
        course
            .top_ten
            .insert(position, CourseEntry { profile, total });
        course.top_ten.truncate(TOP_TEN);
        Some(position)
    }

    /// Makes a profile called `name` (trimmed) and makes it the active one.
    pub fn add_profile(&mut self, name: &str) -> Result<String, NameError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(NameError::Empty);
        }
        if name.chars().count() > MAX_NAME_LEN {
            return Err(NameError::TooLong);
        }
        if self.has_profile(name) {
            return Err(NameError::Taken);
        }
        self.profiles.push(name.to_string());
        self.active_profile = Some(name.to_string());
        Ok(name.to_string())
    }

    /// Makes a profile with the next free default name ("Player 1", "Player 2", ...) and makes
    /// it the active one. For phones, where there's no keyboard to type a name.
    pub fn quick_add_profile(&mut self) -> String {
        let name = (1..)
            .map(|n| format!("Player {n}"))
            .find(|name| !self.has_profile(name))
            .expect("some player number is free");
        self.profiles.push(name.clone());
        self.active_profile = Some(name.clone());
        name
    }

    /// Deletes a profile, with its stars, bests and top-ten entries.
    pub fn delete_profile(&mut self, name: &str) {
        self.profiles.retain(|profile| profile != name);
        if self.active_profile.as_deref() == Some(name) {
            self.active_profile = None;
        }
        for level in self.levels.values_mut() {
            level.per_profile.remove(name);
            level.top_ten.retain(|entry| entry.profile != name);
        }
        for hole in self.putt.holes.values_mut() {
            hole.remove(name);
        }
        for course in self.putt.courses.values_mut() {
            course.best.remove(name);
            course.top_ten.retain(|entry| entry.profile != name);
        }
    }

    /// All the stars a profile holds, over every level and putt hole.
    pub fn profile_star_total(&self, profile: &str) -> u32 {
        let levels = self
            .levels
            .values()
            .filter_map(|level| level.per_profile.get(profile))
            .map(|mine| mine.stars);
        let holes = self
            .putt
            .holes
            .values()
            .filter_map(|hole| hole.get(profile))
            .map(|mine| mine.stars);
        levels.chain(holes).map(star_count).sum()
    }

    /// The stars a profile holds on these levels of one mini-game.
    pub fn star_total_in(&self, profile: &str, kind: MiniGameKind, files: &[&str]) -> u32 {
        let stars = |file: &&str| {
            let key = level_key(kind, file);
            let level = self
                .levels
                .get(&key)
                .and_then(|l| l.per_profile.get(profile));
            let hole = self.putt.holes.get(&key).and_then(|hole| hole.get(profile));
            level
                .map(|mine| mine.stars)
                .or(hole.map(|mine| mine.stars))
                .map_or(0, star_count)
        };
        files.iter().map(stars).sum()
    }

    /// Whether a profile has this name, ignoring upper/lower case.
    fn has_profile(&self, name: &str) -> bool {
        self.profiles
            .iter()
            .any(|profile| profile.to_lowercase() == name.to_lowercase())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOALS: StarGoals = StarGoals {
        coins: 3,
        time: 20.0,
        time_hard: 35.0,
    };
    const KEY: &str = "original/01_first_roll.map";

    #[test]
    fn stars_need_each_threshold_exactly() {
        assert_eq!(stars_for_win(GOALS, 20.0, 3), [true, true, false]);
        assert_eq!(stars_for_win(GOALS, 34.9, 2), [false, true, false]);
        assert_eq!(stars_for_win(GOALS, 35.0, 3), [true; 3]);
        assert_eq!(star_count([true, false, true]), 2);
    }

    #[test]
    fn hole_stars() {
        assert_eq!(stars_for_hole(3, 4, true), [true, false, false]);
        assert_eq!(stars_for_hole(3, 3, true), [true, true, false]);
        assert_eq!(stars_for_hole(3, 2, true), [true; 3]);
        assert_eq!(stars_for_hole(3, 10, false), [false; 3]);
    }

    #[test]
    fn hole_records_keep_the_best() {
        let mut save = SaveData::default();
        save.record_hole("putt/a.map", "Sam", 3, 10, false);
        assert_eq!(save.putt.holes["putt/a.map"]["Sam"], PuttHole::default());
        for strokes in [4, 2, 5] {
            save.record_hole("putt/a.map", "Sam", 3, strokes, true);
        }
        let mine = &save.putt.holes["putt/a.map"]["Sam"];
        assert_eq!((mine.fewest_strokes, mine.stars), (Some(2), [true; 3]));
    }

    #[test]
    fn course_top_ten_is_lowest_first() {
        let mut save = SaveData::default();
        let key = course_key(&["a.map", "b.map"]);
        let ranks: Vec<_> = [("A", 9), ("B", 7), ("C", 7), ("A", 12)]
            .into_iter()
            .map(|(name, total)| save.record_course(&key, name, total))
            .collect();
        assert_eq!(ranks, [Some(0), Some(0), Some(1), Some(3)]);
        let course = &save.putt.courses[&key];
        let table: Vec<_> = course
            .top_ten
            .iter()
            .map(|entry| (entry.profile.as_str(), entry.total))
            .collect();
        assert_eq!(table, [("B", 7), ("C", 7), ("A", 9), ("A", 12)]);
        assert_eq!(course.best["A"], 9);
        for _ in 0..6 {
            save.record_course(&key, "D", 12);
        }
        assert_eq!(save.record_course(&key, "E", 13), None);
        assert_eq!(save.putt.courses[&key].top_ten.len(), TOP_TEN);
        assert_ne!(key, course_key(&["a.map", "b.map", "c.map"]));
    }

    #[test]
    fn putt_counts_in_star_totals_and_deletes() {
        let mut save = SaveData::default();
        save.add_profile("Sam").unwrap();
        save.record_win(KEY, "Sam", GOALS, 0.0, 3);
        save.record_hole("putt/a.map", "Sam", 3, 3, true);
        save.record_course("a.map", "Sam", 3);
        save.record_course("a.map", "Bo", 4);
        assert_eq!(save.profile_star_total("Sam"), 3);
        save.delete_profile("Sam");
        assert_eq!(save.profile_star_total("Sam"), 0);
        let course = &save.putt.courses["a.map"];
        assert_eq!((course.top_ten.len(), course.best.len()), (1, 1));
        assert!(!save.putt.holes["putt/a.map"].contains_key("Sam"));
    }

    #[test]
    fn stars_stack_across_runs() {
        let mut save = SaveData::default();
        let first = save.record_win(KEY, "Sam", GOALS, 5.0, 3);
        assert_eq!(first.new_stars, [true, false, false]);
        let second = save.record_win(KEY, "Sam", GOALS, 40.0, 2);
        assert_eq!(second.run_stars, [false, true, true]);
        assert_eq!(second.new_stars, [false, true, true]);
        assert_eq!(second.level_stars, [true; 3]);
        let third = save.record_win(KEY, "Sam", GOALS, 40.0, 3);
        assert_eq!(third.new_stars, [false; 3], "stars are only new once");
    }

    #[test]
    fn top_ten_ranks_by_stars_then_time_then_coins() {
        let mut save = SaveData::default();
        save.record_win(KEY, "A", GOALS, 50.0, 0); // 2 stars, fast
        save.record_win(KEY, "B", GOALS, 36.0, 3); // 3 stars, slower
        save.record_win(KEY, "C", GOALS, 50.0, 1); // 2 stars, as fast as A, more coins
        save.record_win(KEY, "D", GOALS, 60.0, 0); // 2 stars, fastest of the 2-star runs
        let order: Vec<&str> = save.levels[KEY]
            .top_ten
            .iter()
            .map(|e| e.profile.as_str())
            .collect();
        assert_eq!(order, ["B", "D", "C", "A"]);
    }

    #[test]
    fn exact_tie_keeps_the_earlier_run_ahead() {
        let mut save = SaveData::default();
        assert_eq!(save.record_win(KEY, "A", GOALS, 30.0, 2).rank, Some(0));
        assert_eq!(save.record_win(KEY, "B", GOALS, 30.0, 2).rank, Some(1));
    }

    #[test]
    fn top_ten_keeps_ten_and_reports_misses() {
        let mut save = SaveData::default();
        for i in 0..10 {
            save.record_win(KEY, "Sam", GOALS, 40.0 + i as f32, 3);
        }
        let miss = save.record_win(KEY, "Kim", GOALS, 1.0, 0);
        assert_eq!(miss.rank, None);
        assert_eq!(save.levels[KEY].top_ten.len(), TOP_TEN);
        assert!(save.levels[KEY].top_ten.iter().all(|e| e.profile == "Sam"));
        let best = save.record_win(KEY, "Kim", GOALS, 59.0, 3);
        assert_eq!(best.rank, Some(0));
        assert_eq!(save.levels[KEY].top_ten.len(), TOP_TEN);
    }

    #[test]
    fn best_time_and_most_coins_are_independent() {
        let mut save = SaveData::default();
        save.record_win(KEY, "Sam", GOALS, 30.0, 2);
        save.record_win(KEY, "Sam", GOALS, 10.0, 5);
        let mine = &save.levels[KEY].per_profile["Sam"];
        assert_eq!(mine.best_time_left, 30.0);
        assert_eq!(mine.most_coins, 5);
    }

    #[test]
    fn profile_names_are_trimmed_bounded_and_unique() {
        let mut save = SaveData::default();
        assert_eq!(save.add_profile("  Sam "), Ok("Sam".to_string()));
        assert_eq!(save.active_profile.as_deref(), Some("Sam"));
        assert_eq!(save.add_profile(""), Err(NameError::Empty));
        assert_eq!(save.add_profile("   "), Err(NameError::Empty));
        assert_eq!(save.add_profile("Thirteen_char"), Err(NameError::TooLong));
        assert_eq!(
            save.add_profile("Twelve_chars"),
            Ok("Twelve_chars".to_string())
        );
        assert_eq!(save.add_profile("sam"), Err(NameError::Taken));
        assert_eq!(save.profiles, ["Sam", "Twelve_chars"]);
    }

    #[test]
    fn quick_add_picks_the_next_free_player_number() {
        let mut save = SaveData::default();
        save.add_profile("Player 1").unwrap();
        save.add_profile("player 3").unwrap();
        assert_eq!(save.quick_add_profile(), "Player 2");
        assert_eq!(save.active_profile.as_deref(), Some("Player 2"));
        assert_eq!(save.quick_add_profile(), "Player 4");
    }

    #[test]
    fn deleting_a_profile_removes_its_stats_and_entries() {
        let mut save = SaveData::default();
        save.add_profile("A").unwrap();
        save.add_profile("B").unwrap();
        save.record_win(KEY, "A", GOALS, 30.0, 3);
        save.record_win(KEY, "B", GOALS, 20.0, 3);
        save.record_win(KEY, "A", GOALS, 10.0, 3);
        save.delete_profile("A");
        assert_eq!(save.profiles, ["B"]);
        let level = &save.levels[KEY];
        assert!(level.top_ten.iter().all(|e| e.profile == "B"));
        assert_eq!(level.top_ten.len(), 1);
        assert!(!level.per_profile.contains_key("A"));
        assert_eq!(save.profile_star_total("B"), 2, "coins + easy time star");
        assert_eq!(save.profile_star_total("A"), 0);
    }

    #[test]
    fn deleting_active_profile_clears_it() {
        let mut save = SaveData::default();
        save.add_profile("A").unwrap();
        save.delete_profile("A");
        assert_eq!(save.active_profile, None);
    }

    #[test]
    fn level_keys_name_the_mini_game_and_file() {
        assert_eq!(
            level_key(MiniGameKind::Original, "03_ramp_up.map"),
            "original/03_ramp_up.map"
        );
    }
}
