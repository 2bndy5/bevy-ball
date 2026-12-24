//! The levels of "original" that need hops and pickups: never passable without them, and with them
//! not only for someone with perfect timing.
use super::*;
use crate::{
    abilities::{
        boost::{BOOST_SECS, Boost},
        hop::{DoubleHop, Hopper},
        pickup::DOUBLE_HOP_SECS,
    },
    input::TiltInput,
};

/// Seconds between the moments tried.
const STEP: f32 = 0.05;
/// This many moments in a row have to work: 0.2 s, which anyone can hit.
const FORGIVING: usize = 4;

/// Something to get over, going along +X.
#[derive(Clone, Copy)]
struct Obstacle {
    file: &'static str,
    /// Where the ball starts, from standing still.
    from: f32,
    /// Where the ground goes on, and how high it is there.
    to: Vec2,
}

/// What the player does while tilting fully forward.
#[derive(Debug, Clone, Copy, Default)]
struct Plan {
    /// When to press hop, in seconds, and whether to press it again when the ball is highest.
    hop: Option<f32>,
    again: bool,
    /// Presses hop all the time instead.
    mash: bool,
    double_hop: bool,
    /// Boosts once the ball is this far along.
    boost: Option<f32>,
}

/// Whether the ball gets over.
fn attempt(course: &mut Course, obstacle: Obstacle, plan: Plan) -> bool {
    let Obstacle { from, to, .. } = obstacle;
    course.place(Vec3::new(from, 0.0, 0.0));
    let ball = course.ball;
    let world = course.app.world_mut();
    let player = world.get::<Ball>(ball).unwrap().player;
    let mut boost = plan.boost;
    if plan.double_hop {
        let left = DOUBLE_HOP_SECS;
        world.entity_mut(ball).insert(DoubleHop { left });
    }
    world.entity_mut(player).insert(TiltInput {
        tilt: Vec2::Y,
        ..default()
    });
    let frame = |seconds: f32| (seconds * RATE).round() as usize;
    for now in 0..frame(5.0) {
        let mut press = plan.mash;
        if let Some(hop) = plan.hop {
            press |= now == frame(hop) || (plan.again && now == frame(hop + 0.3));
        }
        let mut ball = course.app.world_mut().entity_mut(ball);
        if press {
            ball.get_mut::<Hopper>().unwrap().press();
        }
        let at = to_map(ball.get::<Transform>().unwrap().translation);
        if boost.is_some_and(|along| at.x >= along) {
            boost = None;
            ball.insert(Boost { left: BOOST_SECS });
        }
        let height = at.z - BALL_RADIUS * MAP_UNITS_PER_METRE - to.y;
        if at.x > to.x + 8.0 && height > -2.0 {
            return true;
        }
        // Balls sink into the ground a little, but not this much.
        if at.z < 0.0 {
            return false;
        }
        course.app.update();
    }
    false
}

/// Tries every plan at the obstacle.
fn attempts(obstacle: Obstacle, plans: &[Plan]) -> Vec<bool> {
    let load = || Course::load(MiniGameKind::Original, obstacle.file);
    volley_on(load, plans, |course, &plan| attempt(course, obstacle, plan))
}

/// `plan`, hopping at every moment of the approach.
fn whenever(plan: Plan) -> Vec<Plan> {
    (0..60)
        .map(|i| Plan {
            hop: Some(i as f32 * STEP),
            ..plan
        })
        .collect()
}

/// Checks that some hop gets over with `with`, for long enough to hit, and nothing does with any of
/// `without`.
fn check(obstacle: Obstacle, with: Plan, without: &[Plan]) {
    let from = obstacle.from;
    let results = attempts(obstacle, &whenever(with));
    let mut longest = 0;
    let mut row = 0;
    for &over in &results {
        row = if over { row + 1 } else { 0 };
        longest = longest.max(row);
    }
    let picture: String = results.iter().map(|&o| if o { '#' } else { '.' }).collect();
    println!("{} from {from}: {picture}", obstacle.file);
    assert!(longest >= FORGIVING, "{longest} moments in a row");

    let plans: Vec<Plan> = without
        .iter()
        .flat_map(|&plan| {
            let mash = Plan { mash: true, ..plan };
            [vec![plan, mash], whenever(plan)].concat()
        })
        .collect();
    let results = attempts(obstacle, &plans);
    let cheats: Vec<_> = plans
        .iter()
        .zip(results)
        .filter(|(_, over)| *over)
        .collect();
    assert!(cheats.is_empty(), "from {from}: {cheats:?}");
}

#[test]
#[ignore = "takes a while: run it after changing the level, hops or the ball"]
fn every_shot_at_the_gaps() {
    for (starts, to) in [([24.0, 64.0, 160.0], 416.0), ([440.0, 480.0, 576.0], 864.0)] {
        for from in starts {
            let gap = Obstacle {
                file: "05_hop_to_it.map",
                from,
                to: Vec2::new(to, 0.0),
            };
            let results = attempts(gap, &[Plan::default()]);
            assert_eq!(results, [false], "without a hop, from {from}");
            check(gap, Plan::default(), &[]);
        }
    }
}

#[test]
#[ignore = "takes a while: run it after changing the level, hops or the ball"]
fn every_shot_at_the_ledge() {
    for from in [24.0, 64.0, 224.0] {
        let ledge = Obstacle {
            file: "06_double_up.map",
            from,
            to: Vec2::new(448.0, 51.0),
        };
        let double = Plan {
            double_hop: true,
            again: true,
            ..default()
        };
        // Even with a boost, though the level has none.
        let boost = Some(from + 16.0);
        check(
            ledge,
            double,
            &[Plan::default(), Plan { boost, ..default() }],
        );
    }
}

#[test]
#[ignore = "takes a while: run it after changing the level, hops or the ball"]
fn every_shot_at_the_long_jump() {
    for from in [24.0, 64.0, 112.0] {
        let gap = Obstacle {
            file: "07_long_jump.map",
            from,
            to: Vec2::new(544.0, 0.0),
        };
        let boosted = Plan {
            boost: Some(128.0),
            ..default()
        };
        check(gap, boosted, &[Plan::default()]);
        assert_eq!(
            attempts(gap, &[boosted]),
            [false],
            "a boost alone, from {from}"
        );
    }
}
