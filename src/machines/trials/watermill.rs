//! The water wheel hole.
use super::*;

const HOLE: &str = "04_watermill.map";
const TEE: Vec3 = Vec3::new(64.0, -32.0, 0.0);
const CUP: Vec2 = Vec2::new(752.0, 232.0);

#[derive(Debug, Clone, Copy, PartialEq)]
enum Outcome {
    /// The wheel put it on the upper green.
    Lifted,
    /// It went over the weir to the lower green.
    Downstream,
    /// It bounced back and stopped on the first green: a wasted stroke, but no more.
    Back,
    Stuck,
}

/// Waits for a ball putted into the river to come out, and says how long it took.
fn outcome(mill: &mut Course) -> (Outcome, f32) {
    for frame in 0..(TOO_LONG * RATE) as usize {
        mill.app.update();
        let seconds = frame as f32 / RATE;
        let at = mill.at();
        if mill.reports().off {
            return (Outcome::Stuck, seconds);
        }
        if mill.at_rest() {
            // Resting in the river, or anywhere on the wheel, is being stuck.
            let back = at.x < 384.0 && at.z > 0.0;
            let outcome = if back { Outcome::Back } else { Outcome::Stuck };
            return (outcome, seconds);
        }
        if at.y > 50.0 && at.z > 60.0 {
            return (Outcome::Lifted, seconds);
        }
        if at.x > 910.0 {
            return (Outcome::Downstream, seconds);
        }
    }
    (Outcome::Stuck, TOO_LONG)
}

/// One shot from the tee, aimed at `y` where the river starts, `wait` seconds from now.
/// (Waiting changes where the wheel's buckets are when the ball arrives.)
fn trial(mill: &mut Course, y: f32, speed: f32, wait: f32) -> (Outcome, f32) {
    mill.place(TEE);
    mill.run(wait);
    mill.putt(Vec2::new(384.0, y), speed);
    let (outcome, seconds) = outcome(mill);
    if outcome == Outcome::Stuck {
        let at = mill.at();
        println!("  stuck at {at:.0} after {seconds:.1} s (y {y}, speed {speed}, wait {wait})");
    }
    (outcome, seconds)
}

/// Where shots are aimed: at the wheel's lane, at the open one, and at the divider's nose.
const WHEEL_LANE: [f32; 5] = [-14.0, -7.0, 0.0, 7.0, 14.0];
const OPEN_LANE: [f32; 5] = [-79.0, -74.0, -69.0, -64.0, -60.0];
const DIVIDER: [f32; 5] = [-50.0, -44.0, -38.0, -32.0, -24.0];
/// From barely reaching the river to full power.
const SPEEDS: [f32; 6] = [3.0, 3.5, 4.0, 5.0, 6.0, MAX_SPEED];
/// The wheel has six buckets, and turns past one in about a second and a half.
const WAITS: [f32; 6] = [0.0, 0.25, 0.5, 0.75, 1.0, 1.25];

/// Twelve of the shots at a lane: each aim and speed at least twice, at different moments.
fn some_shots(lane: [f32; 5]) -> Vec<(Outcome, f32)> {
    let mut mill = Course::new(HOLE);
    (0..12)
        .map(|i| {
            trial(
                &mut mill,
                lane[i % 5],
                SPEEDS[i % 6],
                WAITS[(i * 5 + i / 6) % 6],
            )
        })
        .collect()
}

#[test]
fn the_wheel_lifts_balls_in_its_lane() {
    let shots = some_shots(WHEEL_LANE);
    assert!(shots.iter().all(|s| s.0 == Outcome::Lifted), "{shots:?}");
}

#[test]
fn the_open_lane_goes_past_the_wheel() {
    let shots = some_shots(OPEN_LANE);
    assert!(
        shots.iter().all(|s| s.0 == Outcome::Downstream),
        "{shots:?}"
    );
}

#[test]
fn nothing_gets_stuck_on_the_divider() {
    let shots = some_shots(DIVIDER);
    assert!(shots.iter().all(|s| s.0 != Outcome::Stuck), "{shots:?}");
}

/// Plays on from wherever the ball is. A plain player: along the lower green to the foot of the
/// ramp, up it, and at the cup.
pub(super) fn play_on(mill: &mut Course) -> usize {
    for stroke in 2..=10 {
        let at = mill.at();
        let to = |target: Vec2, extra: f32| roll(target.distance(at.xy()), extra);
        let foot = Vec2::new(1244.0, 236.0);
        if at.z > 50.0 {
            mill.putt(CUP, to(CUP, 0.6));
        } else if at.x > 1150.0 && (190.0..282.0).contains(&at.y) {
            mill.putt(Vec2::new(832.0, 236.0), 6.7);
        } else {
            mill.putt(foot, to(foot, 0.0));
        }
        let sunk = mill.finish_roll();
        println!("  stroke {stroke}: {at:.0} to {:.0}", mill.at());
        if sunk {
            return stroke;
        }
    }
    panic!("didn't sink it: at {}", mill.at());
}

#[test]
fn both_routes_reach_the_cup() {
    let mut mill = Course::new(HOLE);
    let mut strokes = Vec::new();
    for y in [0.0, -69.0] {
        trial(&mut mill, y, 4.0, 0.0);
        mill.finish_roll();
        strokes.push(play_on(&mut mill));
    }
    println!("by the wheel {}, the long way {}", strokes[0], strokes[1]);
    assert!(strokes[0] < strokes[1], "the wheel is a shortcut");
}

/// Every aim at every speed and moment, on half the cores: 180 shots a lane.
fn every_shot(name: &str, lane: [f32; 5]) -> Vec<Outcome> {
    let mut shots = Vec::new();
    for y in lane {
        for speed in SPEEDS {
            shots.extend(WAITS.map(|wait| (y, speed, wait)));
        }
    }
    let results = volley(HOLE, &shots, |mill, &(y, speed, wait)| {
        trial(mill, y, speed, wait)
    });
    let count = |outcome| results.iter().filter(|shot| shot.0 == outcome).count();
    let longest = results.iter().map(|shot| shot.1).fold(0.0, f32::max);
    let mean = results.iter().map(|shot| shot.1).sum::<f32>() / results.len() as f32;
    println!(
        "{name}: {} shots, {} lifted, {} downstream, {} back, {} stuck; {mean:.1} s, longest {longest:.1} s",
        results.len(),
        count(Outcome::Lifted),
        count(Outcome::Downstream),
        count(Outcome::Back),
        count(Outcome::Stuck),
    );
    results.into_iter().map(|shot| shot.0).collect()
}

// The full trials. Run them with `nur trials`, one lane at a time: each uses half the cores.

#[test]
#[ignore = "takes a while: run it after changing the wheel, the river, the hole or the ball"]
fn every_shot_at_the_wheel() {
    let results = every_shot("wheel lane", WHEEL_LANE);
    assert!(results.iter().all(|shot| *shot == Outcome::Lifted));
}

#[test]
#[ignore = "takes a while: run it after changing the wheel, the river, the hole or the ball"]
fn every_shot_past_the_wheel() {
    let results = every_shot("open lane", OPEN_LANE);
    assert!(results.iter().all(|shot| *shot == Outcome::Downstream));
}

#[test]
#[ignore = "takes a while: run it after changing the wheel, the river, the hole or the ball"]
fn every_shot_at_the_divider() {
    let results = every_shot("divider", DIVIDER);
    assert!(results.iter().all(|shot| *shot != Outcome::Stuck));
}
