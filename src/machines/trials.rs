//! Putts at the shipped water wheel hole, to be sure that changing its look, its shape or the
//! ball can't quietly break the lift or trap a ball. Everything is the real thing: the map, the
//! model and the putt ball, only without a window.
use bevy::{
    image::{CompressedImageFormats, ImageLoader},
    prelude::*,
    state::app::StatesPlugin,
};
use bevy_trenchbroom::physics::SceneCollidersReady;

use super::{MachinePlugin, tests::update_until};
use crate::{
    ball::{BALL_RADIUS, Ball, ball_bundle, tests::physics_app_with},
    level::{LevelPlugin, LevelRoot, MAP_UNITS_PER_METRE, scene_path},
    minigames::{
        MiniGameKind,
        putt::{
            physics::{self, OffCourse, PuttBall, Resting, Sunk, launch, surface},
            shot::{MAX_SPEED, MIN_SPEED, Shot},
        },
    },
    save::Save,
    state::StatePlugin,
};

/// Longer than this from putt to outcome counts as stuck, in seconds.
const TOO_LONG: f32 = 20.0;
/// Updates per second.
const RATE: f32 = 60.0;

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

/// How balls ended, as reported by the putt physics.
#[derive(Resource, Default)]
struct Reports {
    sunk: bool,
    off: bool,
}

/// The map's axes and units, which the shots below are written in.
fn to_map(at: Vec3) -> Vec3 {
    Vec3::new(-at.z, -at.x, at.y) * MAP_UNITS_PER_METRE
}

fn from_map(at: Vec3) -> Vec3 {
    Vec3::new(-at.y, at.z, -at.x) / MAP_UNITS_PER_METRE
}

const TEE: Vec3 = Vec3::new(64.0, -32.0, 0.0);
const CUP: Vec2 = Vec2::new(752.0, 232.0);

struct Mill {
    app: App,
    ball: Entity,
}

impl Mill {
    /// The hole, its wheel turning, with a ball on the tee.
    fn new() -> Self {
        let mut app = physics_app_with(|app| {
            app.add_plugins((
                StatesPlugin,
                bevy::image::ImagePlugin::default(),
                bevy::gltf::GltfPlugin::default(),
            ))
            // The renderer usually does this. Without it images never load, and nor do maps,
            // which wait for their textures.
            .register_asset_loader(ImageLoader::new(CompressedImageFormats::NONE))
            .init_asset::<StandardMaterial>()
            .add_plugins((StatePlugin, LevelPlugin, MachinePlugin))
            .init_resource::<Save>()
            .init_resource::<Reports>()
            .add_observer(|_: On<Sunk>, mut reports: ResMut<Reports>| reports.sunk = true)
            .add_observer(|_: On<OffCourse>, mut reports: ResMut<Reports>| reports.off = true);
            physics::build(app);
        });
        #[derive(Resource)]
        struct Built;
        app.add_observer(|_: On<SceneCollidersReady>, mut commands: Commands| {
            commands.insert_resource(Built);
        });
        let hole: Handle<WorldAsset> = app
            .world()
            .resource::<AssetServer>()
            .load(scene_path(MiniGameKind::Putt, "04_watermill.map"));
        app.world_mut()
            .spawn((LevelRoot, WorldAssetRoot(hole.clone())));
        update_until(&mut app, |app| {
            let state = app.world().resource::<AssetServer>().load_state(&hole);
            assert!(!state.is_failed(), "{state:?}");
            app.world().contains_resource::<Built>()
        });
        let ball = Entity::PLACEHOLDER;
        let mut mill = Self { app, ball };
        mill.run(4.0);
        mill
    }

    fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds * RATE) as usize {
            self.app.update();
        }
    }

    /// A new ball on the tee, instead of the last one.
    fn tee_off(&mut self) {
        let world = self.app.world_mut();
        world.try_despawn(self.ball).ok();
        world.insert_resource(Reports::default());
        let player = world.spawn_empty().id();
        self.ball = world
            .spawn((
                Ball { player },
                PuttBall { member: 0 },
                ball_bundle(BALL_RADIUS),
                Transform::from_translation(from_map(TEE) + Vec3::Y * BALL_RADIUS),
            ))
            .insert(surface())
            .id();
        self.run(0.2);
    }

    /// Where the ball is, on the map.
    fn at(&self) -> Vec3 {
        let ball = self.app.world().get::<Transform>(self.ball);
        to_map(ball.unwrap().translation)
    }

    /// Putts at `speed` (m/s) towards a point on the map.
    fn putt(&mut self, target: Vec2, speed: f32) {
        let way = from_map((target - self.at().xy()).extend(0.0));
        let shot = Shot {
            yaw: (-way.x).atan2(-way.z),
            power: (speed - MIN_SPEED) / (MAX_SPEED - MIN_SPEED),
        };
        let mut ball = self.app.world_mut().entity_mut(self.ball);
        ball.insert((launch(shot), Resting::default()));
    }

    fn at_rest(&self) -> bool {
        let ball = self.app.world().get::<Resting>(self.ball);
        ball.unwrap().at_rest()
    }

    /// Waits for a ball putted into the river to come out, and says how long it took.
    fn outcome(&mut self) -> (Outcome, f32) {
        for frame in 0..(TOO_LONG * RATE) as usize {
            self.app.update();
            let seconds = frame as f32 / RATE;
            let at = self.at();
            if self.app.world().resource::<Reports>().off {
                return (Outcome::Stuck, seconds);
            }
            if self.at_rest() {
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
    fn trial(&mut self, y: f32, speed: f32, wait: f32) -> (Outcome, f32) {
        self.tee_off();
        self.run(wait);
        self.putt(Vec2::new(384.0, y), speed);
        let (outcome, seconds) = self.outcome();
        if outcome == Outcome::Stuck {
            let at = self.at();
            println!("  stuck at {at:.0} after {seconds:.1} s (y {y}, speed {speed}, wait {wait})");
        }
        (outcome, seconds)
    }

    /// Waits for the ball to stop. Whether it's in the cup.
    fn finish_roll(&mut self) -> bool {
        for _ in 0..(TOO_LONG * RATE) as usize {
            self.app.update();
            let reports = self.app.world().resource::<Reports>();
            assert!(!reports.off, "off the course at {}", self.at());
            if reports.sunk {
                return true;
            }
            if self.at_rest() {
                return false;
            }
        }
        panic!("still rolling at {}", self.at());
    }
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
    let mut mill = Mill::new();
    (0..12)
        .map(|i| mill.trial(lane[i % 5], SPEEDS[i % 6], WAITS[(i * 5 + i / 6) % 6]))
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
fn play_on(mill: &mut Mill) -> usize {
    for stroke in 2..=10 {
        let at = mill.at();
        // Just fast enough to roll `metres` and a bit.
        let roll = |target: Vec2, extra: f32| {
            let metres = target.distance(at.xy()) / MAP_UNITS_PER_METRE + extra;
            (2.0 * physics::ROLL_DECELERATION * metres)
                .sqrt()
                .min(MAX_SPEED)
        };
        let foot = Vec2::new(1244.0, 236.0);
        if at.z > 50.0 {
            mill.putt(CUP, roll(CUP, 0.6));
        } else if at.x > 1150.0 && (190.0..282.0).contains(&at.y) {
            mill.putt(Vec2::new(832.0, 236.0), 6.7);
        } else {
            mill.putt(foot, roll(foot, 0.0));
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
    let mut mill = Mill::new();
    let mut strokes = Vec::new();
    for y in [0.0, -69.0] {
        mill.trial(y, 4.0, 0.0);
        mill.finish_roll();
        strokes.push(play_on(&mut mill));
    }
    println!("by the wheel {}, the long way {}", strokes[0], strokes[1]);
    assert!(strokes[0] < strokes[1], "the wheel is a shortcut");
}

/// Every aim at every speed and moment, on half the cores: 180 shots a lane.
fn every_shot(name: &str, lane: [f32; 5]) -> Vec<Outcome> {
    let workers = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).max(1));
    let mut shots = Vec::new();
    for y in lane {
        for speed in SPEEDS {
            shots.extend(WAITS.map(|wait| (y, speed, wait)));
        }
    }
    let results: Vec<(Outcome, f32)> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..workers)
            .map(|worker| {
                let mine = shots.iter().skip(worker).step_by(workers);
                scope.spawn(move || {
                    let mut mill = Mill::new();
                    mine.map(|&(y, speed, wait)| mill.trial(y, speed, wait))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        threads
            .into_iter()
            .flat_map(|thread| thread.join().unwrap())
            .collect()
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
