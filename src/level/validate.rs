//! Checks every shipped level without running the game: parse the `.map` text and check that the
//! level can be played (one start, a goal, enough coins) and that its brushes are well formed.
//!
//! Run with `cargo test`; a broken level fails CI instead of failing at runtime.
use std::{fs, path::Path};

use quake_map::{Brush, Entity, QuakeMap};

use super::LevelSet;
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

fn check_level(map: &QuakeMap, context: &str) {
    let count = |name: &str| map.entities.iter().filter(|e| classname(e) == name).count();
    assert_eq!(count("worldspawn"), 1, "{context}: worldspawn");
    assert_eq!(count("ball_start"), 1, "{context}: ball_start");
    assert!(
        map.entities
            .iter()
            .any(|e| classname(e) == "goal" && !e.brushes.is_empty()),
        "{context}: needs a goal with at least one brush"
    );

    let worldspawn = map
        .entities
        .iter()
        .find(|e| classname(e) == "worldspawn")
        .unwrap();
    let coins_required: u32 = property(worldspawn, "coins_required")
        .map(|v| v.parse().expect("coins_required is a number"))
        .unwrap_or(0);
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
    assert!(
        property(worldspawn, "time_limit")
            .map(|v| v.parse::<f32>().expect("time_limit is a number") > 0.0)
            .unwrap_or(true),
        "{context}: time_limit must be positive"
    );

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
        for file in &set.levels {
            let path = dir.join(file);
            let mut reader = fs::File::open(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
            let map = quake_map::parse(&mut reader).unwrap_or_else(|e| panic!("{path:?}: {e}"));
            check_level(&map, &path.display().to_string());
        }
    }
}
