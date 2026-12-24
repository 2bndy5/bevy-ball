//! Several balls on every shipped hole: balls knocked by others mustn't fly off, and a whole game
//! of bumping must always move on.
use std::time::Duration;

use avian3d::prelude::PhysicsPlugins;
use bevy::time::TimeUpdateStrategy;

use super::*;
use crate::{
    GamePlugin,
    ball::BallContactHooks,
    level::{BallStart, CurrentLevel},
    menu::PlayLevel,
    minigames::putt::{Cup, PuttCourse, PuttPhase, PuttRound, aim::Shoot, facing},
    party::{Device, Member, Party, TurnOrder},
    state::AppState,
};

pub(super) const HOLES: [&str; 7] = [
    "01_straight.map",
    "02_dogleg.map",
    "03_hill.map",
    "04_watermill.map",
    "05_windmill.map",
    "06_tunnels.map",
    "07_works.map",
];

/// A putt from the tee at a ball lying ahead of it.
#[derive(Debug, Clone, Copy)]
struct Hit {
    /// How far ahead the other ball lies, in metres.
    ahead: f32,
    speed: f32,
    /// How far off centre it's hit, in ball radii.
    aside: f32,
}

/// Plays `hit`, with the other ball there or without. `None` if there's no flat ground for it;
/// otherwise whether a ball left the course.
fn play(hole: &mut Course, hit: Hit, with_other: bool) -> Option<bool> {
    let world = hole.app.world_mut();
    let mut starts = world.query_filtered::<&GlobalTransform, With<BallStart>>();
    let (_, facing, tee) = starts
        .single(world)
        .unwrap()
        .to_scale_rotation_translation();
    let (forward, right) = (facing * Vec3::NEG_Z, facing * Vec3::X);
    hole.place(to_map(tee));
    let there = tee + forward * hit.ahead + Vec3::Y * BALL_RADIUS;
    let other = hole.spawn_ball(1, there);
    hole.run(1.0);
    let place = |hole: &Course, ball| hole.app.world().get::<Transform>(ball).unwrap().translation;
    let lies = place(hole, other);
    if lies.distance(there) > 0.1 {
        hole.app.world_mut().despawn(other);
        return None;
    }
    if !with_other {
        hole.app.world_mut().despawn(other);
    }
    let target = to_map(lies + right * hit.aside * BALL_RADIUS);
    hole.app.world_mut().insert_resource(Reports::default());
    hole.putt(target.xy(), hit.speed);
    let balls: &[Entity] = if with_other {
        &[hole.ball, other]
    } else {
        &[hole.ball]
    };
    let mut stopped = false;
    for _ in 0..(TOO_LONG * RATE) as usize {
        hole.app.update();
        let world = hole.app.world();
        // One that's in the cup may rock there for a while.
        let still = |(member, ball): (usize, &Entity)| {
            let done = hole.reports().done.contains(&member);
            done || world.get::<Resting>(*ball).unwrap().at_rest()
        };
        if balls.iter().enumerate().all(still) {
            stopped = true;
            break;
        }
    }
    assert!(stopped, "still rolling: {hit:?}");
    let off = hole.reports().off;
    if with_other {
        hole.app.world_mut().despawn(other);
    }
    Some(off)
}

#[test]
#[ignore = "takes a while: run it after changing a hole or the ball"]
fn every_shot_at_another_ball() {
    let mut hits = Vec::new();
    for ahead in [1.0, 3.0, 6.0] {
        for speed in [3.5, 5.0, MAX_SPEED] {
            for aside in [-0.9, -0.5, 0.0, 0.5, 0.9] {
                hits.push(Hit {
                    ahead,
                    speed,
                    aside,
                });
            }
        }
    }
    let (mut count, mut off) = (0, 0);
    for file in HOLES {
        let results = volley(file, &hits, |hole, &hit| {
            let bumped = play(hole, hit, true)?;
            // Not the bump's fault if the putt alone goes off as well.
            let fault = bumped && !play(hole, hit, false)?;
            if fault {
                println!("  off after {hit:?}");
            }
            Some(fault)
        });
        let results: Vec<bool> = results.into_iter().flatten().collect();
        let faults = results.iter().filter(|fault| **fault).count();
        println!("{file}: {} hits, {faults} off", results.len());
        count += results.len();
        off += faults;
    }
    println!("all holes: {count} hits, {off} off");
    assert!(count > 150, "{count}");
    assert!(off * 100 <= count, "{off} of {count}");
}

/// The whole game with real physics and four players bumping on hole `index`.
fn game(index: usize) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        AssetPlugin::default(),
        bevy::mesh::MeshPlugin,
        bevy::world_serialization::WorldSerializationPlugin,
        PhysicsPlugins::default().with_collision_hooks::<BallContactHooks>(),
        StatesPlugin,
        bevy::image::ImagePlugin::default(),
        bevy::gltf::GltfPlugin::default(),
    ))
    .register_asset_loader(ImageLoader::new(CompressedImageFormats::NONE))
    .init_asset::<StandardMaterial>()
    .init_resource::<ButtonInput<KeyCode>>()
    .add_plugins((GamePlugin, LevelPlugin, MachinePlugin))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
        1.0 / RATE,
    )));
    app.finish();
    update_until(&mut app, |app| {
        *app.world().resource::<State<AppState>>().get() == AppState::Menu
    });
    let member = |name: &str| Member {
        profile: name.into(),
        device: Device::Any,
    };
    app.insert_resource(Party {
        members: ["Ana", "Bo", "Cy", "Di"].map(member).into(),
        current: 0,
        order: TurnOrder::Bumping,
    })
    .insert_resource(PuttCourse);
    app.world_mut().trigger(PlayLevel(CurrentLevel {
        mini_game: MiniGameKind::Putt,
        index,
    }));
    app
}

fn phase(app: &App) -> Option<PuttPhase> {
    let phase = app.world().get_resource::<State<PuttPhase>>();
    phase.map(|phase| *phase.get())
}

/// Everyone putts roughly towards the cup until the hole is over. Returns the number of strokes.
fn play_through(index: usize) -> usize {
    let mut app = game(index);
    update_until(&mut app, |app| {
        !matches!(phase(app), None | Some(PuttPhase::Loading))
    });
    // A simple random number generator (an "LCG") with a fixed seed: the same game every time.
    let mut seed = 7 + index as u32;
    let mut random = move || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1 << 24) as f32
    };
    let strokes = |app: &App| {
        let round = &app.world().resource::<PuttRound>().0;
        [0, 1, 2, 3].map(|player| round.strokes(player))
    };
    let mut turns = 0;
    loop {
        // Everyone shares: "Ready".
        app.world_mut().trigger(crate::minigames::putt::TakeTurn);
        app.update();
        app.update();
        if phase(&app) == Some(PuttPhase::Scorecard) {
            return turns;
        }
        assert_eq!(phase(&app), Some(PuttPhase::Aiming), "hole {}", index + 1);
        let current = app.world().resource::<Party>().current;
        let mut query = app.world_mut().query::<(&PuttBall, &Transform)>();
        let balls: Vec<(usize, Vec3)> = query
            .iter(app.world())
            .map(|(ball, at)| (ball.member, at.translation))
            .collect();
        for (i, a) in balls.iter().enumerate() {
            for b in &balls[i + 1..] {
                let apart = a.1.distance(b.1);
                assert!(apart > 2.0 * BALL_RADIUS - 0.03, "{a:?} {b:?}");
            }
        }
        let (_, from) = *balls.iter().find(|ball| ball.0 == current).unwrap();
        let cup = app.world().resource::<Cup>().0;
        let before = strokes(&app);
        app.world_mut().trigger(Shoot(Shot {
            yaw: facing(from, cup) + (random() - 0.5) * 0.6,
            power: random(),
        }));
        turns += 1;
        app.update();
        app.update();
        let mut waited = 0.0;
        while phase(&app) == Some(PuttPhase::Rolling) {
            app.update();
            waited += 1.0 / RATE;
            assert!(waited < 100.0, "hole {}, turn {turns}", index + 1);
        }
        let after = strokes(&app);
        for player in 0..4 {
            let more = after[player] - before[player];
            if player == current {
                assert!((1..=2).contains(&more), "{before:?} {after:?}");
            } else {
                assert_eq!(more, 0, "{before:?} {after:?}, {current} putted");
            }
        }
        assert!(turns <= 40);
    }
}

#[test]
fn a_game_of_bumping_plays_through() {
    assert!(play_through(0) >= 4);
}

#[test]
#[ignore = "takes a while: run it after changing a hole, a machine, the ball or the rules"]
fn every_shot_in_a_bumping_game() {
    std::thread::scope(|scope| {
        for worker in 0..4 {
            scope.spawn(move || {
                for index in (worker..HOLES.len()).step_by(4) {
                    println!("{}: {} strokes", HOLES[index], play_through(index));
                }
            });
        }
    });
}
