//! Hopping putts on every hole. A hop can take a ball over a wall, to places nobody meant it to
//! reach. Wherever it ends up, the player must be able to putt it away again.
use super::{bumping::HOLES, *};
use crate::{abilities::hop::Hopper, level::BallStart};

/// How a ball ended, and whether it could be putted away from there.
struct Landing {
    end: End,
    at: Vec3,
    free: bool,
}

fn hop_putt(hole: &mut Course, way: Vec2, speed: f32) -> Landing {
    let world = hole.app.world_mut();
    let mut starts = world.query_filtered::<&GlobalTransform, With<BallStart>>();
    let tee = to_map(starts.single(world).unwrap().translation());
    hole.place(tee);
    hole.putt(tee.xy() + way * 100.0, speed);
    // It can't have come to rest this early, but it may have left the course.
    for seconds in [0.3, 0.7] {
        hole.run(seconds);
        if hole.reports().sunk || hole.reports().off {
            break;
        }
        let ball = hole.ball;
        let hopper = hole.app.world_mut().get_mut::<Hopper>(ball);
        hopper.unwrap().press();
    }
    let end = hole.roll_out(|_| false).unwrap();
    let at = hole.at();
    let free = end != End::Rest || can_leave(hole, at);
    Landing { end, at, free }
}

/// Whether some full-power putt from `at` (a ball's centre) goes further than a metre.
fn can_leave(hole: &mut Course, at: Vec3) -> bool {
    let ground = at - Vec3::Z * BALL_RADIUS * MAP_UNITS_PER_METRE;
    (0..8).any(|i| {
        hole.place(ground);
        let way = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 8.0);
        hole.putt(at.xy() + way * 100.0, MAX_SPEED);
        let mut farthest: f32 = 0.0;
        hole.roll_out(|now| {
            farthest = farthest.max(now.distance(at));
            farthest > MAP_UNITS_PER_METRE
        });
        farthest > MAP_UNITS_PER_METRE
    })
}

#[test]
#[ignore = "takes a while: run it after changing a hole or the ball"]
fn every_shot_with_hops() {
    let mut shots = Vec::new();
    for i in 0..12 {
        let way = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 12.0 + 0.05);
        shots.extend([3.5, MAX_SPEED].map(|speed| (way, speed)));
    }
    let mut trapped = 0;
    for file in HOLES {
        let landings = volley(file, &shots, |hole, &(way, speed)| {
            let landing = hop_putt(hole, way, speed);
            if !landing.free || landing.end == End::Endless {
                let Landing { end, at, .. } = landing;
                println!("  {end:?}, trapped at {at:.0} (towards {way:.2}, speed {speed})");
            }
            landing
        });
        let count = |end| landings.iter().filter(|l| l.end == end).count();
        println!(
            "{file} with hops: {} shots, {} at rest, {} sunk, {} given back, {} off",
            landings.len(),
            count(End::Rest),
            count(End::Sunk),
            count(End::Jammed),
            count(End::Off),
        );
        trapped += count(End::Endless) + landings.iter().filter(|l| !l.free).count();
    }
    assert_eq!(trapped, 0);
}
