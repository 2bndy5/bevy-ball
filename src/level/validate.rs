//! Checks every shipped level without running the game: parse the `.map` text and check that the
//! level can be played (one start, a goal, enough coins) and that its brushes are well formed.
//!
//! Run with `cargo test`; a broken level fails CI instead of failing at runtime.
use std::{fs, path::Path};

use quake_map::{Brush, Entity, QuakeMap};

use bevy_trenchbroom::fgd::FgdType;

use super::{LevelEntry, LevelRules, LevelSet, PickupKind, TiltRules};
use crate::minigames::MiniGameKind;

fn property<'a>(entity: &'a Entity, key: &str) -> Option<&'a str> {
    entity
        .edict
        .iter()
        .find(|(k, _)| k.to_str() == Ok(key))
        .and_then(|(_, v)| v.to_str().ok())
}

fn classname(entity: &Entity) -> &str {
    property(entity, "classname").unwrap_or("")
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// A brush is a convex shape bounded by its faces' planes. Each face's three points, in
/// TrenchBroom's winding, give an outward normal `(p3 - p1) × (p2 - p1)`. If any face points
/// inwards, the brush is inside out and loads as garbage, so check every face points away from
/// the middle of the brush.
fn check_brush(brush: &Brush, context: &str) {
    assert!(
        brush.len() >= 4,
        "{context}: a brush needs at least 4 faces"
    );
    let points: Vec<[f64; 3]> = brush.iter().flat_map(|s| s.half_space).collect();
    let n = points.len() as f64;
    let centre = points.iter().fold([0.0; 3], |acc, p| {
        [acc[0] + p[0] / n, acc[1] + p[1] / n, acc[2] + p[2] / n]
    });
    for (i, surface) in brush.iter().enumerate() {
        let [p1, p2, p3] = surface.half_space;
        let normal = cross(sub(p3, p1), sub(p2, p1));
        assert!(
            dot(normal, sub(centre, p1)) < 0.0,
            "{context}: face {i} points into the brush"
        );
    }
}

/// Checks a level's three star goals can be earned, and that they're in a sensible order.
///
/// The coin star must ask for more than `coins_required` (that's just the minimum to open the
/// goal), and the hard time star must ask for more time left than the easy one.
fn check_star_goals(
    coins_required: u32,
    coins_available: u32,
    time_limit: f32,
    star_coins: u32,
    star_time: f32,
    star_time_hard: f32,
) -> Result<(), String> {
    if star_coins <= coins_required {
        return Err(format!(
            "star_coins ({star_coins}) must be more than coins_required ({coins_required})"
        ));
    }
    if star_coins > coins_available {
        return Err(format!(
            "star_coins ({star_coins}) is more than the {coins_available} coins in the level"
        ));
    }
    if star_time <= 0.0 {
        return Err(format!("star_time ({star_time}) must be positive"));
    }
    if star_time_hard <= star_time {
        return Err(format!(
            "star_time_hard ({star_time_hard}) must be more than star_time ({star_time})"
        ));
    }
    if star_time_hard >= time_limit {
        return Err(format!(
            "star_time_hard ({star_time_hard}) must be less than time_limit ({time_limit})"
        ));
    }
    Ok(())
}

fn count(map: &QuakeMap, name: &str) -> usize {
    map.entities.iter().filter(|e| classname(e) == name).count()
}

/// What an "original" level needs: a goal, and coins and star goals that can be reached.
fn check_tilt_level(map: &QuakeMap, rules: &TiltRules, context: &str) {
    assert!(
        map.entities
            .iter()
            .any(|e| classname(e) == "goal" && !e.brushes.is_empty()),
        "{context}: needs a goal with at least one brush"
    );

    // The level's rules come from its set entry; check them against what the map holds.
    let coins_required = rules.coins_required;
    let coins_available: u32 = map
        .entities
        .iter()
        .filter(|e| classname(e) == "coin")
        .map(|e| {
            property(e, "value")
                .map(|v| v.parse().expect("coin value is a number"))
                .unwrap_or(1)
        })
        .sum();
    assert!(
        coins_required <= coins_available,
        "{context}: needs {coins_required} coins but only {coins_available} exist"
    );
    let time_limit = rules.time_limit;
    assert!(time_limit > 0.0, "{context}: time_limit must be positive");
    if let Err(problem) = check_star_goals(
        coins_required,
        coins_available,
        time_limit,
        rules.stars.coins,
        rules.stars.time,
        rules.stars.time_hard,
    ) {
        panic!("{context}: {problem}");
    }
}

/// What a putt hole needs: one cup, something to catch balls that leave, and a sensible par.
fn check_putt_hole(map: &QuakeMap, par: u32, context: &str) {
    let cups: Vec<usize> = map
        .entities
        .iter()
        .filter(|e| classname(e) == "hole")
        .map(|e| e.brushes.len())
        .collect();
    assert_eq!(cups, [1], "{context}: needs one hole, with one brush");
    assert!(count(map, "fall_zone") > 0, "{context}: needs a fall_zone");
    assert!((2..=6).contains(&par), "{context}: par {par}");
}

fn check_level(map: &QuakeMap, entry: &LevelEntry, context: &str) {
    assert_eq!(count(map, "worldspawn"), 1, "{context}: worldspawn");
    assert_eq!(count(map, "ball_start"), 1, "{context}: ball_start");
    assert!(
        count(map, "water_wheel") == 0 || count(map, "river") > 0,
        "{context}: a water_wheel needs a river to turn it"
    );
    for mill in map.entities.iter().filter(|e| classname(e) == "windmill") {
        // `hold_balls` takes much slower sails for stopped ones.
        let speed = property(mill, "speed").map_or(1.0, |v| v.parse().expect("a number"));
        assert!(
            speed > 0.3,
            "{context}: a windmill's speed ({speed}) is too low"
        );
    }
    for pickup in map.entities.iter().filter(|e| classname(e) == "pickup") {
        if let Some(Err(problem)) = property(pickup, "kind").map(PickupKind::fgd_parse) {
            panic!("{context}: {problem}");
        }
    }
    match &entry.rules {
        LevelRules::Tilt(rules) => check_tilt_level(map, rules, context),
        LevelRules::Putt { par } => check_putt_hole(map, *par, context),
    }

    for (e, entity) in map.entities.iter().enumerate() {
        for (b, brush) in entity.brushes.iter().enumerate() {
            check_brush(brush, &format!("{context}: entity {e} brush {b}"));
        }
    }
}

#[test]
fn every_shipped_level_is_valid() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/levels");
    for kind in MiniGameKind::ALL {
        let dir = assets.join(kind.key());
        let set_path = dir.join("set.ron");
        let set: LevelSet = ron::from_str(
            &fs::read_to_string(&set_path).unwrap_or_else(|e| panic!("{set_path:?}: {e}")),
        )
        .unwrap_or_else(|e| panic!("{set_path:?}: {e}"));
        assert!(!set.levels.is_empty(), "{set_path:?} lists no levels");
        for entry in &set.levels {
            let path = dir.join(&entry.file);
            let mut reader = fs::File::open(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
            let map = quake_map::parse(&mut reader).unwrap_or_else(|e| panic!("{path:?}: {e}"));
            check_level(&map, entry, &path.display().to_string());
        }
    }
}

#[test]
fn pickup_kinds_read_from_maps() {
    for (name, kind) in [
        ("double_hop", PickupKind::DoubleHop),
        ("boost", PickupKind::Boost),
    ] {
        assert_eq!(PickupKind::fgd_parse(name).unwrap(), kind);
        assert_eq!(kind.fgd_to_string_unquoted(), name);
    }
    assert!(PickupKind::fgd_parse("jetpack").is_err());
}

#[test]
fn star_goals_must_be_achievable_and_ordered() {
    assert!(check_star_goals(2, 3, 60.0, 3, 20.0, 35.0).is_ok());
    assert!(
        check_star_goals(2, 3, 60.0, 2, 20.0, 35.0).is_err(),
        "coin star must exceed coins_required"
    );
    assert!(
        check_star_goals(2, 3, 60.0, 4, 20.0, 35.0).is_err(),
        "coin star above available coins"
    );
    assert!(
        check_star_goals(2, 3, 60.0, 3, 0.0, 35.0).is_err(),
        "time star must be positive"
    );
    assert!(
        check_star_goals(2, 3, 60.0, 3, 35.0, 20.0).is_err(),
        "hard time star must be harder"
    );
    assert!(
        check_star_goals(2, 3, 60.0, 3, 20.0, 60.0).is_err(),
        "hard star must be below time_limit"
    );
}
