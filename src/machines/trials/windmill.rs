//! The windmill hole: the gateway needs timing, and the side lane is always open.
use super::*;

const HOLE: &str = "05_windmill.map";
const TEE: Vec3 = Vec3::new(64.0, 0.0, 0.0);
const CUP: Vec2 = Vec2::new(960.0, 0.0);
/// The gateway's front and back.
const GATEWAY: std::ops::Range<f32> = 448.0..576.0;
/// Where the side lane starts beside the first green.
const LANE: Vec2 = Vec2::new(420.0, -132.0);

const AIMS: [f32; 5] = [-12.0, -6.0, 0.0, 6.0, 12.0];
/// From barely reaching the gateway to full power.
const SPEEDS: [f32; 6] = [3.2, 3.5, 4.0, 5.0, 6.0, MAX_SPEED];
/// How long the sails take for a quarter turn, when the next one is where the last one was, in
/// seconds.
const QUARTER: f32 = std::f32::consts::FRAC_PI_2 / 1.2;

/// Where a shot ended up.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Outcome {
    Through,
    /// It's still on the first green, or by the lane.
    Short,
    /// In the machine's grip: the player gets it back.
    Jammed,
    /// Anything that shouldn't happen.
    Bad(End),
}

fn outcome(mill: &mut Course) -> Outcome {
    let end = mill.roll_out(|at| at.x > GATEWAY.end + 16.0);
    let at = mill.at();
    let outcome = match end {
        None => Outcome::Through,
        Some(End::Jammed) => Outcome::Jammed,
        Some(End::Rest) if at.x < GATEWAY.start => Outcome::Short,
        Some(end) => Outcome::Bad(end),
    };
    if matches!(outcome, Outcome::Bad(_) | Outcome::Jammed) {
        println!("  {outcome:?} at {at:.0}");
    }
    outcome
}

/// One shot from the tee at `y` in the gateway, `wait` seconds from now.
fn trial(mill: &mut Course, y: f32, speed: f32, wait: f32) -> Outcome {
    mill.place(TEE);
    mill.run(wait);
    mill.putt(Vec2::new(GATEWAY.start, y), speed);
    outcome(mill)
}

fn count(results: &[Outcome], outcome: Outcome) -> usize {
    results.iter().filter(|result| **result == outcome).count()
}

fn no_bad(results: &[Outcome]) {
    let bad = |result: &Outcome| matches!(result, Outcome::Bad(_));
    assert!(!results.iter().any(bad), "{results:?}");
}

#[test]
fn the_gateway_needs_timing() {
    let mut mill = Course::new(HOLE);
    let shots: Vec<_> = (0..12)
        .map(|i| trial(&mut mill, 0.0, 5.0, QUARTER * i as f32 / 12.0))
        .collect();
    no_bad(&shots);
    let through = count(&shots, Outcome::Through);
    assert!((4..=10).contains(&through), "{shots:?}");
}

#[test]
fn the_side_lane_is_always_open() {
    let mut mill = Course::new(HOLE);
    for i in 0..12 {
        mill.place(TEE);
        mill.run(QUARTER * i as f32 / 12.0);
        mill.putt(LANE + Vec2::Y * (i % 5 * 8 - 16) as f32, 3.6);
        mill.finish_roll();
        if mill.at().x < GATEWAY.end {
            mill.putt(Vec2::new(700.0, -132.0), 4.0);
            mill.finish_roll();
        }
        assert!(mill.at().x > GATEWAY.end, "{i}: {}", mill.at());
    }
}

#[test]
fn nothing_stays_in_the_gateway() {
    let mut mill = Course::new(HOLE);
    let mut entered = 0;
    for i in 0..12 {
        mill.place(TEE);
        mill.run(QUARTER * (i * 5 % 12) as f32 / 12.0);
        // The front is 6 m away: these stop from just short of it to just past it.
        mill.putt(
            Vec2::new(GATEWAY.start, (i % 3 * 8 - 8) as f32),
            3.08 + i as f32 * 0.03,
        );
        let mut deepest = 0f32;
        let end = mill.roll_out(|at| {
            deepest = deepest.max(at.x);
            at.x > GATEWAY.end + 16.0
        });
        let at = mill.at();
        entered += usize::from(deepest > GATEWAY.start + 4.0);
        let clear = !(GATEWAY.start + 4.0..GATEWAY.end).contains(&at.x);
        assert!(clear || end == Some(End::Jammed), "{end:?} at {at}");
    }
    assert!(entered >= 3, "only {entered} got in");
}

/// Plays on from wherever the ball is: through the lane, past the wall, and at the cup.
fn play_on(mill: &mut Course) -> usize {
    for stroke in 2..=10 {
        let at = mill.at();
        let target = if at.y < -88.0 && at.x < 820.0 {
            Vec2::new(850.0, -132.0)
        } else if at.x < GATEWAY.start {
            LANE
        } else {
            CUP
        };
        let extra = if target == CUP { 0.6 } else { 0.0 };
        mill.putt(target, roll(target.distance(at.xy()), extra));
        let sunk = mill.finish_roll();
        println!("  stroke {stroke}: {at:.0} to {:.0}", mill.at());
        if sunk {
            return stroke;
        }
    }
    panic!("didn't sink it: at {}", mill.at());
}

#[test]
fn both_windmill_routes_reach_the_cup() {
    let mut mill = Course::new(HOLE);
    let mut wait = 0.0;
    while trial(&mut mill, 0.0, 4.0, wait) != Outcome::Through {
        wait += 0.2;
        assert!(wait < 2.0, "never got through");
    }
    let gateway = if mill.finish_roll() {
        1
    } else {
        play_on(&mut mill)
    };
    mill.place(TEE);
    mill.putt(LANE, 3.6);
    mill.finish_roll();
    let lane = play_on(&mut mill);
    println!("through the gateway {gateway}, round the side {lane}");
    assert!(gateway < lane, "the gateway is a shortcut");
}

/// A ball that stops before the gateway is brushed by every sail that passes. There must still be
/// time to aim.
#[test]
fn passing_sails_leave_time_to_aim() {
    let mut mill = Course::new(HOLE);
    for x in [424.0, 428.0, 432.0] {
        for y in [-20.0, 0.0, 20.0] {
            mill.place(Vec3::new(x, y, 0.0));
            let (mut from, mut calm, mut longest) = (mill.at(), 0.0f32, 0.0f32);
            for _ in 0..(12.0 * RATE) as usize {
                mill.run(1.5 / RATE);
                if knocked_away(from_map(from), from_map(mill.at())) {
                    // As in the game: wait for it to stop, then aim afresh.
                    mill.roll_out(|_| false);
                    (from, calm) = (mill.at(), 0.0);
                }
                calm += 1.0 / RATE;
                longest = longest.max(calm);
            }
            println!(
                "  from {x}, {y}: {longest:.1} s to aim, at {:.0}",
                mill.at()
            );
            assert!(longest > 5.0, "only {longest:.1} s from {x}, {y}");
        }
    }
}

// The full trials: run them with `nur trials`.

#[test]
#[ignore = "takes a while: run it after changing the windmill, the hole or the ball"]
fn every_shot_at_the_windmill() {
    let mut shots = Vec::new();
    for y in AIMS {
        for speed in SPEEDS {
            shots.extend((0..6).map(|i| (y, speed, QUARTER * i as f32 / 6.0)));
        }
    }
    let results = volley(HOLE, &shots, |mill, &(y, speed, wait)| {
        trial(mill, y, speed, wait)
    });
    let through = count(&results, Outcome::Through);
    println!(
        "windmill: {} shots, {through} through, {} short, {} jammed",
        results.len(),
        count(&results, Outcome::Short),
        count(&results, Outcome::Jammed),
    );
    no_bad(&results);
    assert!((72..=135).contains(&through), "{through} of 180 through");
}

/// Balls lying all over the ground the sails sweep, and shots from there: a pushed ball must
/// stop somewhere it can be played, too.
#[test]
#[ignore = "takes a while: run it after changing the windmill, the hole or the ball"]
fn every_shot_from_under_the_sails() {
    let mut lies = Vec::new();
    for x in [400.0, 420.0, 428.0, 432.0] {
        for y in [-72.0, -48.0, -24.0, -8.0, 8.0, 24.0, 48.0, 72.0] {
            // Left alone, softly at the gateway, and hard at the tower.
            lies.extend([0.0, 1.5, 6.0].map(|speed| (x, y, speed)));
        }
    }
    let results = volley(HOLE, &lies, |mill, &(x, y, speed)| {
        mill.place(Vec3::new(x, y, 0.0));
        if speed > 0.0 {
            mill.putt(Vec2::new(GATEWAY.start + 40.0, 0.0), speed);
        } else {
            mill.run(2.0 * QUARTER);
        }
        outcome(mill)
    });
    println!(
        "under the sails: {} balls, {} through, {} short, {} jammed",
        results.len(),
        count(&results, Outcome::Through),
        count(&results, Outcome::Short),
        count(&results, Outcome::Jammed),
    );
    no_bad(&results);
}

#[test]
#[ignore = "takes a while: run it after changing the windmill, the hole or the ball"]
fn every_shot_from_anywhere_at_the_windmill() {
    let mut spots = Vec::new();
    for x in [60.0, 240.0, 400.0] {
        spots.extend([-70.0, 0.0, 70.0].map(|y| Vec3::new(x, y, 0.0)));
    }
    spots.extend([250.0, 420.0].map(|x| Vec3::new(x, -140.0, 0.0)));
    for x in [620.0, 780.0, 1060.0] {
        spots.extend([-140.0, -60.0, 0.0, 70.0].map(|y| Vec3::new(x, y, -24.0)));
    }
    rough_play(HOLE, &spots, |at| {
        !(GATEWAY.start + 4.0..GATEWAY.end - 8.0).contains(&at.x) || at.y.abs() > 96.0
    });
}
