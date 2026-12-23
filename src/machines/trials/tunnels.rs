//! The tunnels hole: each mouth has its own way out, and nothing stops inside.
use super::*;

const HOLE: &str = "06_tunnels.map";
const CUP: Vec2 = Vec2::new(1180.0, -92.0);
/// The upper green's height, and where its far edge and the lower green start.
const UPPER: f32 = 120.0;
const EDGE: f32 = 384.0;
const LOWER: f32 = 816.0;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Mouth {
    Left,
    Middle,
    Right,
}
use Mouth::*;

/// Which mouth's way out the ball has just left, if any.
fn exit(at: Vec3) -> Option<Mouth> {
    if at.z > 40.0 {
        return None;
    }
    if at.x > 940.0 && at.x < 1030.0 && at.y < 68.0 && at.y > 20.0 {
        return Some(Left);
    }
    if at.x < LOWER || at.x > 900.0 {
        return None;
    }
    if at.y.abs() < 36.0 {
        Some(Middle)
    } else if (-120.0..-64.0).contains(&at.y) {
        Some(Right)
    } else {
        None
    }
}

/// One ball into a mouth: from the upper green just before it, off-centre by `aside` and
/// heading `turn` units sideways over the 48 to the edge.
fn enter(hole: &mut Course, mouth: Mouth, aside: f32, turn: f32, speed: f32) -> Option<Mouth> {
    let y = match mouth {
        Left => 140.0,
        Middle => 0.0,
        Right => -92.0,
    };
    hole.place(Vec3::new(EDGE - 48.0, y + aside - turn, UPPER));
    hole.putt(Vec2::new(EDGE, y + aside), speed);
    let mut out = None;
    let end = hole.roll_out(|at| {
        out = exit(at);
        out.is_some()
    });
    let at = hole.at();
    // Balanced on the mouth's lip is fine: it can be putted from there.
    if end.is_some() && !(at.x < EDGE + 8.0 && at.z > UPPER) {
        println!("  {mouth:?} {end:?} at {at:.0} (aside {aside}, turn {turn}, speed {speed})");
        // Nowhere it should be: report the wrong way out.
        return Some(if mouth == Left { Right } else { Left });
    }
    out
}

/// Aims, slants and speeds, from barely getting in to full power.
fn shots(speeds: &[f32]) -> Vec<(Mouth, f32, f32, f32)> {
    let mut shots = Vec::new();
    for mouth in [Left, Middle, Right] {
        for &speed in speeds {
            shots.extend(
                [
                    (-6.0, 0.0),
                    (0.0, 0.0),
                    (6.0, 0.0),
                    (0.0, -20.0),
                    (0.0, 20.0),
                ]
                .map(|(aside, turn)| (mouth, aside, turn, speed)),
            );
        }
    }
    shots
}

#[test]
fn each_mouth_has_its_own_exit() {
    let mut hole = Course::new(HOLE);
    for (i, (mouth, aside, turn, speed)) in
        shots(&[1.5, 3.0, 5.0, MAX_SPEED]).into_iter().enumerate()
    {
        // Every other one: 10 a mouth.
        if i % 2 == 0 {
            let out = enter(&mut hole, mouth, aside, turn, speed);
            assert_eq!(
                out,
                Some(mouth),
                "aside {aside}, turn {turn}, speed {speed}"
            );
        }
    }
}

#[test]
fn nothing_stops_in_a_tunnel() {
    // It's 0.75 m to the edge: these stop from just short of it to just past it.
    let mut hole = Course::new(HOLE);
    let mut entered = 0;
    for mouth in [Left, Middle, Right] {
        for i in 0..12 {
            let speed = 1.05 + i as f32 * 0.02;
            let out = enter(&mut hole, mouth, (i % 3 * 6 - 6) as f32, 0.0, speed);
            assert!(out.is_none() || out == Some(mouth), "{mouth:?} {out:?}");
            entered += usize::from(out.is_some());
        }
    }
    assert!(entered >= 12, "only {entered} got in");
}

/// Plays on from wherever the ball stopped on the lower green, and says how many strokes.
fn play_on(hole: &mut Course) -> usize {
    for stroke in 1..=10 {
        let at = hole.at();
        // Out of the pocket sideways, then past its outside.
        let target = if at.x < 900.0 && at.y.abs() < 48.0 {
            if at.x > 848.0 {
                Vec2::new(838.0, at.y)
            } else {
                Vec2::new(838.0, -92.0)
            }
        } else {
            CUP
        };
        let extra = if target == CUP { 0.6 } else { 0.0 };
        hole.putt(target, roll(target.distance(at.xy()), extra));
        let sunk = hole.finish_roll();
        println!("  stroke {stroke}: {at:.0} to {:.0}", hole.at());
        if sunk {
            return stroke;
        }
    }
    panic!("didn't sink it: at {}", hole.at());
}

#[test]
fn the_easy_mouth_has_the_worst_exit() {
    let mut hole = Course::new(HOLE);
    let mut strokes = |mouth| {
        println!("{mouth:?}");
        assert_eq!(enter(&mut hole, mouth, 0.0, 0.0, 2.0), Some(mouth));
        if hole.finish_roll() {
            0
        } else {
            play_on(&mut hole)
        }
    };
    let (left, middle, right) = (strokes(Left), strokes(Middle), strokes(Right));
    println!("left {left}, middle {middle}, right {right}");
    assert!(right <= left && left < middle);
}

/// From the tee: straight ahead goes in the middle, an angle in the left one, and only a bank
/// off the wall in the right one.
#[test]
fn every_mouth_can_be_reached_from_the_tee() {
    let mut hole = Course::new(HOLE);
    let mut shot = |y: f32| {
        hole.place(Vec3::new(64.0, 0.0, UPPER));
        hole.putt(Vec2::new(EDGE, y), 5.0);
        let mut out = None;
        hole.roll_out(|at| {
            out = exit(at);
            out.is_some()
        });
        out
    };
    assert_eq!(shot(0.0), Some(Middle));
    assert_eq!(shot(140.0), Some(Left));
    let banked: Vec<f32> = (-150..-100)
        .step_by(4)
        .map(|y| y as f32)
        .filter(|y| shot(*y) == Some(Right))
        .collect();
    println!("banked in at {banked:?}");
    assert!(banked.len() >= 2, "{banked:?}");
}

// The full trials: run them with `nur trials`.

#[test]
#[ignore = "takes a while: run it after changing the tunnels, the hole or the ball"]
fn every_shot_into_the_tunnels() {
    let speeds = [
        1.2, 1.3, 1.5, 1.8, 2.2, 2.7, 3.3, 4.0, 4.7, 5.5, 6.2, MAX_SPEED,
    ];
    let shots = shots(&speeds);
    let results = volley(HOLE, &shots, |hole, &(mouth, aside, turn, speed)| {
        enter(hole, mouth, aside, turn, speed) == Some(mouth)
    });
    let right = results.iter().filter(|right| **right).count();
    println!(
        "tunnels: {right} of {} out of the right exit",
        results.len()
    );
    assert_eq!(right, results.len());
}

#[test]
#[ignore = "takes a while: run it after changing the tunnels, the hole or the ball"]
fn every_shot_from_anywhere_in_the_tunnels() {
    let mut spots = Vec::new();
    for y in [-100.0, -30.0, 60.0, 150.0] {
        spots.extend([40.0, 200.0, 350.0].map(|x| Vec3::new(x, y, UPPER)));
    }
    for y in [-100.0, 0.0, 45.0] {
        spots.extend([838.0, 950.0, 1060.0, 1240.0].map(|x| Vec3::new(x, y, 0.0)));
    }
    rough_play(HOLE, &spots, |at| {
        (at.x < EDGE + 8.0 && at.z > UPPER) || (at.x > LOWER - 8.0 && at.z < 20.0)
    });
}
