//! The Works: the windmill's gateway leads to the water wheel, and the side tunnel past it.
use super::*;

const HOLE: &str = "07_works.map";
const TEE: Vec3 = Vec3::new(-448.0, -1.0, 112.0);
/// The gateway's front, and the end of the first green.
const EDGE: f32 = -64.0;
/// The middle of the side tunnel's mouth.
const SIDE: f32 = -165.0;
/// How long the sails take for a quarter turn, in seconds.
const QUARTER: f32 = std::f32::consts::FRAC_PI_2 / 1.2;
const SPEEDS: [f32; 6] = [3.2, 3.5, 4.0, 5.0, 6.0, MAX_SPEED];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Outcome {
    /// The wheel put it on the upper green.
    Lifted,
    /// It went over the weir to the lower green.
    Downstream,
    /// It's still on the first green.
    Short,
    /// The player gets it back.
    Jammed,
    Bad(End),
}

/// One shot from the tee at `y` on the first green's edge, `wait` seconds from now.
fn trial(hole: &mut Course, y: f32, speed: f32, wait: f32) -> Outcome {
    hole.place(TEE);
    hole.run(wait);
    hole.putt(Vec2::new(EDGE, y), speed);
    let lifted = |at: Vec3| at.x > 400.0 && at.y > 50.0 && at.z > 60.0;
    let end = hole.roll_out(|at| lifted(at) || at.x > 910.0);
    let at = hole.at();
    let outcome = match end {
        None if lifted(at) => Outcome::Lifted,
        None => Outcome::Downstream,
        Some(End::Jammed) => Outcome::Jammed,
        Some(End::Rest) if at.x < EDGE + 8.0 => Outcome::Short,
        Some(end) => Outcome::Bad(end),
    };
    if matches!(outcome, Outcome::Bad(_) | Outcome::Jammed) {
        println!("  {outcome:?} at {at:.0} (y {y}, speed {speed}, wait {wait:.2})");
    }
    outcome
}

fn count(results: &[Outcome], outcome: Outcome) -> usize {
    results.iter().filter(|result| **result == outcome).count()
}

fn no_bad(results: &[Outcome]) {
    let bad = |result: &Outcome| matches!(result, Outcome::Bad(_));
    assert!(!results.iter().any(bad), "{results:?}");
}

#[test]
fn past_the_sails_leads_to_the_wheel() {
    let mut hole = Course::new(HOLE);
    let shots: Vec<_> = (0..12)
        .map(|i| trial(&mut hole, -1.0, SPEEDS[i % 6], QUARTER * i as f32 / 12.0))
        .collect();
    no_bad(&shots);
    assert_eq!(count(&shots, Outcome::Downstream), 0, "{shots:?}");
    assert!(count(&shots, Outcome::Lifted) >= 4, "{shots:?}");
}

#[test]
fn round_the_side_leads_past_the_wheel() {
    let mut hole = Course::new(HOLE);
    for i in 0..12 {
        let y = SIDE + (i % 3) as f32 * 8.0 - 8.0;
        let outcome = trial(&mut hole, y, SPEEDS[1 + i % 5], 0.2 * i as f32);
        assert_eq!(outcome, Outcome::Downstream);
    }
}

#[test]
fn both_works_routes_reach_the_cup() {
    let mut hole = Course::new(HOLE);
    let mut wait = 0.0;
    while trial(&mut hole, -1.0, 4.0, wait) != Outcome::Lifted {
        wait += 0.2;
        assert!(wait < 2.0, "never got through");
    }
    hole.finish_roll();
    let gateway = watermill::play_on(&mut hole);
    assert_eq!(trial(&mut hole, SIDE, 4.0, 0.0), Outcome::Downstream);
    hole.finish_roll();
    let side = watermill::play_on(&mut hole);
    println!("through the gateway {gateway}, round the side {side}");
    assert!(gateway < side, "the gateway is a shortcut");
}

// The full trials: run them with `nur trials`.

#[test]
#[ignore = "takes a while: run it after changing a machine, the hole or the ball"]
fn every_shot_at_the_works() {
    let mut shots = Vec::new();
    for y in [-9.0, -1.0, 7.0, SIDE - 8.0, SIDE + 8.0] {
        for speed in SPEEDS {
            shots.extend((0..6).map(|i| (y, speed, QUARTER * i as f32 / 6.0)));
        }
    }
    let results = volley(HOLE, &shots, |hole, &(y, speed, wait)| {
        // The side tunnel's mouth is farther away.
        let speed = if y < -100.0 { speed.max(3.4) } else { speed };
        (y, trial(hole, y, speed, wait))
    });
    let (side, gateway): (Vec<_>, Vec<_>) = results.into_iter().partition(|(y, _)| *y < -100.0);
    for (name, shots) in [("gateway", gateway), ("side", side)] {
        let shots: Vec<Outcome> = shots.into_iter().map(|(_, outcome)| outcome).collect();
        println!(
            "works, {name}: {} shots, {} lifted, {} downstream, {} short, {} jammed",
            shots.len(),
            count(&shots, Outcome::Lifted),
            count(&shots, Outcome::Downstream),
            count(&shots, Outcome::Short),
            count(&shots, Outcome::Jammed),
        );
        no_bad(&shots);
        if name == "gateway" {
            assert_eq!(count(&shots, Outcome::Downstream), 0);
        } else {
            assert_eq!(count(&shots, Outcome::Downstream), shots.len());
        }
    }
}

#[test]
#[ignore = "takes a while: run it after changing a machine, the hole or the ball"]
fn every_shot_from_anywhere_at_the_works() {
    let mut spots = Vec::new();
    for x in [-480.0, -300.0, -100.0] {
        spots.extend([-170.0, -60.0, 60.0].map(|y| Vec3::new(x, y, 112.0)));
    }
    spots.extend(
        [(540.0, 100.0), (640.0, 250.0), (800.0, 120.0)].map(|(x, y)| Vec3::new(x, y, 60.0)),
    );
    spots.extend(
        [(920.0, -60.0), (1100.0, 60.0), (1244.0, 236.0)].map(|(x, y)| Vec3::new(x, y, -56.0)),
    );
    rough_play(HOLE, &spots, |at| {
        at.x < EDGE + 8.0 || (at.x > 500.0 && at.y > 45.0) || at.x > 890.0
    });
}
