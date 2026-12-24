//! Putts at the shipped holes with machines, to be sure that changing a model, a hole or the
//! ball can't quietly break one or trap a ball. Everything is the real thing: the map, the
//! models and the putt ball, only without a window.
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
            knocked_away,
            physics::{self, OffCourse, PuttBall, Resting, Sunk, launch, surface},
            shot::{MAX_SPEED, MIN_SPEED, Shot},
        },
    },
    save::Save,
    state::StatePlugin,
};

mod bumping;
mod hops;
mod original;
mod tunnels;
mod watermill;
mod windmill;
mod works;

/// Longer than this from putt to outcome counts as stuck, in seconds.
const TOO_LONG: f32 = 20.0;
/// Updates per second.
const RATE: f32 = 60.0;

/// How balls ended, as reported by the putt physics.
#[derive(Resource, Default)]
struct Reports {
    sunk: bool,
    off: bool,
    /// Whose balls did either.
    done: Vec<usize>,
}

/// How a roll ended.
#[derive(Debug, Clone, Copy, PartialEq)]
enum End {
    Rest,
    /// The game gives this ball back for free.
    Jammed,
    Sunk,
    Off,
    /// Still rolling after [`TOO_LONG`].
    Endless,
}

/// The map's axes and units, which the shots are written in.
fn to_map(at: Vec3) -> Vec3 {
    Vec3::new(-at.z, -at.x, at.y) * MAP_UNITS_PER_METRE
}

fn from_map(at: Vec3) -> Vec3 {
    Vec3::new(-at.y, at.z, -at.x) / MAP_UNITS_PER_METRE
}

/// How fast to putt to roll `units` and `extra` metres.
fn roll(units: f32, extra: f32) -> f32 {
    let metres = units / MAP_UNITS_PER_METRE + extra;
    (2.0 * physics::ROLL_DECELERATION * metres)
        .sqrt()
        .min(MAX_SPEED)
}

/// A hole being played.
struct Course {
    app: App,
    ball: Entity,
}

impl Course {
    /// The hole, its machines turning.
    fn new(file: &str) -> Self {
        let mut course = Self::load(MiniGameKind::Putt, file);
        course.run(4.0);
        course
    }

    /// A level of either mini-game, just loaded.
    fn load(kind: MiniGameKind, file: &str) -> Self {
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
            .add_observer(|sunk: On<Sunk>, mut reports: ResMut<Reports>| {
                reports.sunk = true;
                reports.done.push(sunk.member);
            })
            .add_observer(|off: On<OffCourse>, mut reports: ResMut<Reports>| {
                reports.off = true;
                reports.done.push(off.member);
            });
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
            .load(scene_path(kind, file));
        app.world_mut()
            .spawn((LevelRoot, WorldAssetRoot(hole.clone())));
        update_until(&mut app, |app| {
            let state = app.world().resource::<AssetServer>().load_state(&hole);
            assert!(!state.is_failed(), "{state:?}");
            app.world().contains_resource::<Built>()
        });
        let ball = Entity::PLACEHOLDER;
        Self { app, ball }
    }

    fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds * RATE) as usize {
            self.app.update();
        }
    }

    /// A new ball lying on the ground at `at`, instead of the last one.
    fn place(&mut self, at: Vec3) {
        let world = self.app.world_mut();
        world.try_despawn(self.ball).ok();
        world.insert_resource(Reports::default());
        self.ball = self.spawn_ball(0, from_map(at) + Vec3::Y * BALL_RADIUS);
        self.run(0.2);
    }

    /// Another ball, with its centre at `at` in the game's own coordinates.
    fn spawn_ball(&mut self, member: usize, at: Vec3) -> Entity {
        let world = self.app.world_mut();
        let player = world.spawn_empty().id();
        world
            .spawn((
                Ball { player },
                PuttBall { member },
                ball_bundle(BALL_RADIUS),
                Transform::from_translation(at),
            ))
            .insert(surface())
            .id()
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

    fn resting(&self) -> Resting {
        *self.app.world().get::<Resting>(self.ball).unwrap()
    }

    fn at_rest(&self) -> bool {
        self.resting().at_rest()
    }

    fn reports(&self) -> &Reports {
        self.app.world().resource::<Reports>()
    }

    /// Waits until the roll ends, or `done`.
    fn roll_out(&mut self, mut done: impl FnMut(Vec3) -> bool) -> Option<End> {
        for _ in 0..(TOO_LONG * RATE) as usize {
            self.app.update();
            if done(self.at()) {
                return None;
            }
            if self.reports().sunk {
                return Some(End::Sunk);
            }
            if self.reports().off {
                return Some(End::Off);
            }
            if self.at_rest() {
                return Some(if self.resting().jammed() {
                    End::Jammed
                } else {
                    End::Rest
                });
            }
        }
        Some(End::Endless)
    }

    /// Waits for the ball to stop. Whether it's in the cup.
    fn finish_roll(&mut self) -> bool {
        match self.roll_out(|_| false).unwrap() {
            End::Sunk => true,
            End::Rest => false,
            end => panic!("{end:?} at {}", self.at()),
        }
    }
}

/// Putts from each of `spots` in twelve directions, softly and at full power, as players do after
/// a bad shot. Each must sink, or stop where `playable` says, or be given back. A very few may
/// leave the course: at full power, the cup's far edge can throw a ball over any fair wall.
fn rough_play(file: &str, spots: &[Vec3], playable: impl Fn(Vec3) -> bool + Sync) {
    let mut shots = Vec::new();
    for &spot in spots {
        for i in 0..12 {
            let way = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 12.0 + 0.1);
            shots.extend([3.5, MAX_SPEED].map(|speed| (spot, way, speed)));
        }
    }
    let ends = volley(file, &shots, |course, &(spot, way, speed)| {
        course.place(spot);
        course.putt(spot.xy() + way * 100.0, speed);
        let end = course.roll_out(|_| false).unwrap();
        let at = course.at();
        let bad = match end {
            End::Rest => !playable(at),
            End::Endless => true,
            End::Jammed | End::Sunk | End::Off => false,
        };
        if bad || matches!(end, End::Jammed | End::Off) {
            println!("  {end:?} at {at:.0} (from {spot}, towards {way:.2}, speed {speed})");
        }
        (end, bad)
    });
    let count = |end| ends.iter().filter(|(e, _)| *e == end).count();
    println!(
        "{file} from anywhere: {} shots, {} sunk, {} given back, {} off",
        ends.len(),
        count(End::Sunk),
        count(End::Jammed),
        count(End::Off),
    );
    assert!(!ends.iter().any(|(_, bad)| *bad));
    assert!(count(End::Off) * 100 < ends.len());
}

/// Plays every shot at a hole.
fn volley<S: Sync, R: Send>(
    file: &str,
    shots: &[S],
    play: impl Fn(&mut Course, &S) -> R + Sync,
) -> Vec<R> {
    volley_on(|| Course::new(file), shots, play)
}

/// Plays every shot on half the cores, each thread on its own copy of the course.
fn volley_on<S: Sync, R: Send>(
    load: impl Fn() -> Course + Sync,
    shots: &[S],
    play: impl Fn(&mut Course, &S) -> R + Sync,
) -> Vec<R> {
    let workers = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).max(1));
    let (load, play) = (&load, &play);
    std::thread::scope(|scope| {
        let threads: Vec<_> = (0..workers)
            .map(|worker| {
                let mine = shots.iter().enumerate().skip(worker).step_by(workers);
                scope.spawn(move || {
                    let mut course = load();
                    mine.map(|(i, shot)| (i, play(&mut course, shot)))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        let mut results: Vec<_> = threads
            .into_iter()
            .flat_map(|thread| thread.join().unwrap())
            .collect();
        // In the order of the shots again.
        results.sort_by_key(|(i, _)| *i);
        results.into_iter().map(|(_, result)| result).collect()
    })
}
