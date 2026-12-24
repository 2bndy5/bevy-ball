//! Whole turns, headless: there's no physics, so tests send what physics would.
use avian3d::prelude::LinearVelocity;
use bevy::{state::app::StatesPlugin, time::TimeUpdateStrategy};

use super::{shot::Shot, *};
use crate::{
    GamePlugin,
    level::LevelRules,
    party::{Device, Member},
    state::AppState,
    ui::{ButtonRole, DefaultFocus},
};

mod bumps;
mod hops;

const TEE: Vec3 = Vec3::new(1.0, 0.0, 2.0);
const CUP: Vec3 = Vec3::new(1.0, -0.5, -20.0);

/// The menu, with a two-hole course (pars 2 and 3) and profiles Ana (active) and Bo.
fn app() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        StatesPlugin,
        AssetPlugin::default(),
        bevy::world_serialization::WorldSerializationPlugin,
        GamePlugin,
    ))
    .init_asset::<LevelSet>()
    .init_resource::<ButtonInput<KeyCode>>()
    .add_message::<avian3d::prelude::CollisionStart>()
    .insert_resource(TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_millis(100),
    ));
    // `LevelPlugin` does this in the game; it needs a renderer.
    app.add_systems(
        OnEnter(AppState::Playing),
        |mut commands: Commands,
         assets: Res<AssetServer>,
         sets: Res<LevelSets>,
         set_assets: Res<Assets<LevelSet>>,
         current: Res<CurrentLevel>| {
            spawn_level(&mut commands, &assets, &sets, &set_assets, *current);
        },
    );
    let hole = |file: &str, par| LevelEntry {
        rules: LevelRules::Putt { par },
        ..LevelEntry::test(file)
    };
    let set = app
        .world_mut()
        .resource_mut::<Assets<LevelSet>>()
        .add(LevelSet {
            levels: vec![hole("a.map", 2), hole("b.map", 3)],
        });
    let mut sets = LevelSets::default();
    sets.0.insert(MiniGameKind::Putt, set);
    app.insert_resource(sets);
    let mut save = app.world_mut().resource_mut::<Save>();
    for name in ["Ana", "Bo"] {
        save.0.add_profile(name).unwrap();
    }
    save.0.active_profile = Some("Ana".into());
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::Menu);
    app.update();
    app
}

/// The hole has loaded.
fn ready(app: &mut App) {
    let mut roots = app.world_mut().query_filtered::<Entity, With<LevelRoot>>();
    let root = roots.single(app.world()).expect("one level");
    app.world_mut().spawn((
        BallStart,
        GlobalTransform::from_translation(TEE),
        ChildOf(root),
    ));
    app.world_mut().spawn((
        Hole,
        Collider::cuboid(0.75, 0.375, 0.75),
        GlobalTransform::from_translation(CUP),
        ChildOf(root),
    ));
    app.world_mut().trigger(SceneCollidersReady {
        scene_root_entity: root,
        collider_entities: vec![],
    });
    app.update();
}

/// Ana and Bo playing the course on these devices, with the first hole ready.
fn course(devices: [Device; 2]) -> App {
    let mut app = app();
    start_with(&mut app, devices);
    app
}

fn start_with(app: &mut App, devices: [Device; 2]) {
    start_in_order(app, devices, TurnOrder::OneAtATime);
}

fn start_in_order(app: &mut App, devices: [Device; 2], order: TurnOrder) {
    let member = |profile: &str, device| Member {
        profile: profile.into(),
        device,
    };
    app.insert_resource(Party {
        members: vec![member("Ana", devices[0]), member("Bo", devices[1])],
        current: 0,
        order,
    });
    app.world_mut().trigger(StartCourse);
    app.update();
    ready(app);
}

/// Practising the last hole.
fn practice() -> App {
    practise(1)
}

fn practise(index: usize) -> App {
    let mut app = app();
    app.world_mut().trigger(PlayLevel(CurrentLevel {
        mini_game: MiniGameKind::Putt,
        index,
    }));
    app.update();
    ready(&mut app);
    app
}

fn phase(app: &App) -> PuttPhase {
    *app.world().resource::<State<PuttPhase>>().get()
}

fn round(app: &App) -> &Round {
    &app.world().resource::<PuttRound>().0
}

fn current(app: &App) -> usize {
    app.world().resource::<Party>().current
}

/// Every ball: whose, where, and how fast.
fn balls(app: &mut App) -> Vec<(usize, Vec3, f32)> {
    let mut query = app
        .world_mut()
        .query::<(&PuttBall, &Transform, &LinearVelocity)>();
    query
        .iter(app.world())
        .map(|(ball, at, speed)| (ball.member, at.translation, speed.length()))
        .collect()
}

fn count<C: Component>(app: &mut App) -> usize {
    app.world_mut().query::<&C>().iter(app.world()).count()
}

fn shoot(app: &mut App) {
    assert_eq!(phase(app), PuttPhase::Aiming);
    app.world_mut().trigger(Shoot(Shot {
        yaw: 0.0,
        power: 1.0,
    }));
    app.update();
    assert_eq!(phase(app), PuttPhase::Rolling);
}

/// Ends the current player's roll by moving the ball and changing how long it's been still.
fn stop_at(app: &mut App, at: Vec3, resting: Resting) {
    let member = current(app);
    let mut query = app
        .world_mut()
        .query::<(&PuttBall, &mut Transform, &mut Resting, &mut LinearVelocity)>();
    for (ball, mut transform, mut rest, mut velocity) in query.iter_mut(app.world_mut()) {
        if ball.member == member {
            if resting.still_for > 0.0 {
                velocity.0 = Vec3::ZERO;
            }
            transform.translation = at;
            *rest = Resting {
                height: at.y,
                ..resting
            };
        }
    }
    app.update();
    app.update();
}

const STILL: Resting = Resting {
    still_for: 1.0,
    height: 0.0,
    rolling_for: 3.0,
    held: false,
};

/// The current player sinks their ball in one stroke, and everyone admires it.
fn ace(app: &mut App) {
    if phase(app) == PuttPhase::Handover {
        app.world_mut().trigger(TakeTurn);
        app.update();
    }
    shoot(app);
    let member = current(app);
    app.world_mut().trigger(Sunk { member });
    for _ in 0..15 {
        app.update();
    }
}

const SHARED: [Device; 2] = [Device::KeyboardPointer; 2];

#[test]
fn practice_is_solo() {
    let mut app = practice();
    assert_eq!(phase(&app), PuttPhase::Aiming);
    let party = app.world().resource::<Party>();
    assert_eq!(party.members.len(), 1);
    assert_eq!(party.members[0].profile, "Ana");
    assert_eq!((round(&app).holes(), round(&app).par(0)), (1, 3));
    let tee = TEE + Vec3::Y * BALL_RADIUS;
    assert_eq!(balls(&mut app), [(0, tee, 0.0)]);
    ace(&mut app);
    assert_eq!(phase(&app), PuttPhase::Scorecard);
    let putt = &app.world().resource::<Save>().0.putt;
    assert_eq!(putt.holes["putt/b.map"]["Ana"].fewest_strokes, Some(1));
    assert!(putt.courses.is_empty(), "practice isn't a course");

    app.world_mut().trigger(PlayAgain);
    app.update();
    ready(&mut app);
    assert_eq!(
        (phase(&app), round(&app).strokes(0)),
        (PuttPhase::Aiming, 0)
    );
    assert_eq!(app.world().resource::<CurrentLevel>().index, 1);
}

#[test]
fn a_shared_device_is_handed_over() {
    let mut app = course(SHARED);
    assert_eq!((phase(&app), current(&app)), (PuttPhase::Handover, 0));
    ace(&mut app);
    assert_eq!((phase(&app), current(&app)), (PuttPhase::Handover, 1));
    app.world_mut().trigger(TakeTurn);
    app.update();
    assert_eq!(phase(&app), PuttPhase::Aiming);
    let tee = TEE + Vec3::Y * BALL_RADIUS;
    assert_eq!(balls(&mut app), [(1, tee, 0.0)], "only Bo's ball");
    assert_eq!(count::<PlayerCamera>(&mut app), 1);
}

#[test]
fn own_devices_skip_the_handover() {
    let mut app = app();
    let pads = [(); 2].map(|_| app.world_mut().spawn(Gamepad::default()).id());
    start_with(&mut app, pads.map(Device::Gamepad));
    assert_eq!((phase(&app), current(&app)), (PuttPhase::Aiming, 0));
    ace(&mut app);
    assert_eq!((phase(&app), current(&app)), (PuttPhase::Aiming, 1));
}

#[test]
fn ready_does_not_shoot() {
    // A gamepad with the stick already pulled back, pressing South on "Ready"...
    let mut app = course([Device::Any; 2]);
    assert_eq!(phase(&app), PuttPhase::Handover);
    let mut pad = Gamepad::default();
    pad.analog_mut().set(GamepadAxis::LeftStickY, -1.0);
    pad.digital_mut().press(GamepadButton::South);
    let pad = app.world_mut().spawn(pad).id();
    app.update();
    app.world_mut()
        .get_mut::<Gamepad>(pad)
        .unwrap()
        .digital_mut()
        .clear();
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(
        (phase(&app), round(&app).strokes(0)),
        (PuttPhase::Aiming, 0)
    );

    // ...and a key press that arrives in the same frame as the phase change.
    let mut app = course(SHARED);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Space);
    app.world_mut().trigger(TakeTurn);
    app.update();
    assert_eq!(phase(&app), PuttPhase::Aiming);
    assert_eq!(app.world().resource::<aim::Aim>().0, None);
}

#[test]
fn falling_returns_the_ball() {
    let mut app = practice();
    shoot(&mut app);
    let first = Vec3::new(3.0, 0.25, -4.0);
    stop_at(&mut app, first, STILL);
    assert_eq!(
        (phase(&app), round(&app).strokes(0)),
        (PuttPhase::Aiming, 1)
    );
    shoot(&mut app);
    app.world_mut().trigger(OffCourse { member: 0 });
    app.update();
    assert_eq!(
        (phase(&app), round(&app).strokes(0)),
        (PuttPhase::Aiming, 3)
    );
    assert_eq!(balls(&mut app), [(0, first, 0.0)]);

    // A jammed ball goes back too, for free: still rolling, or stopped under a wheel.
    let rolling = Resting {
        rolling_for: 31.0,
        ..default()
    };
    let held = Resting {
        held: true,
        ..STILL
    };
    for (jammed, strokes) in [(rolling, 4), (held, 5)] {
        shoot(&mut app);
        stop_at(&mut app, Vec3::ZERO, jammed);
        assert_eq!(
            (phase(&app), round(&app).strokes(0)),
            (PuttPhase::Aiming, strokes)
        );
        assert_eq!(balls(&mut app), [(0, first, 0.0)]);
    }
}

/// The current player's ball touches a sensor with this marker, as physics would report it.
fn touch_sensor(app: &mut App, marker: impl Bundle) {
    let member = current(app);
    let mut query = app.world_mut().query::<(Entity, &PuttBall)>();
    let ball = query
        .iter(app.world())
        .find(|(_, ball)| ball.member == member)
        .unwrap()
        .0;
    let sensor = app.world_mut().spawn(marker).id();
    app.world_mut()
        .write_message(avian3d::prelude::CollisionStart {
            collider1: ball,
            collider2: sensor,
            body1: None,
            body2: None,
        });
    // Physics reports run on the fixed timestep, which 100 ms always covers.
    app.update();
    app.update();
}

#[test]
fn touching_a_fall_zone_returns_the_ball() {
    let mut app = practice();
    shoot(&mut app);
    touch_sensor(&mut app, crate::level::FallZone);
    assert_eq!(
        (phase(&app), round(&app).strokes(0)),
        (PuttPhase::Aiming, 2)
    );
    assert_eq!(balls(&mut app), [(0, TEE + Vec3::Y * BALL_RADIUS, 0.0)]);
}

/// The scorecard's buttons, and whether each is where the focus starts.
fn buttons(app: &mut App) -> Vec<(String, bool)> {
    let mut query = app
        .world_mut()
        .query_filtered::<(&Children, Has<DefaultFocus>), With<ButtonRole>>();
    let world = app.world();
    query
        .iter(world)
        .filter_map(|(children, focus)| {
            let text = children.iter().find_map(|child| world.get::<Text>(child))?;
            // Without the icon in front.
            let text = text
                .0
                .trim_start_matches(|c: char| !c.is_ascii() || c == ' ');
            Some((text.to_string(), focus))
        })
        .collect()
}

#[test]
fn practising_goes_on_to_the_next_hole() {
    let mut app = practise(0);
    ace(&mut app);
    assert!(buttons(&mut app).contains(&("Next hole".into(), true)));
    app.world_mut().trigger(NextHole);
    app.update();
    ready(&mut app);
    assert_eq!(app.world().resource::<CurrentLevel>().index, 1);
    assert_eq!(phase(&app), PuttPhase::Aiming);
    assert_eq!((round(&app).holes(), round(&app).par(0)), (1, 3));
    assert_eq!(round(&app).total(0), 0);
    assert!(!app.world().contains_resource::<PuttCourse>());
}

#[test]
fn the_last_practice_hole_has_no_next() {
    let mut app = practice();
    ace(&mut app);
    let shown = buttons(&mut app);
    assert!(shown.contains(&("Retry".into(), true)), "{shown:?}");
    assert!(!shown.iter().any(|(text, _)| text == "Next hole"));
    app.world_mut().trigger(NextHole);
    app.update();
    assert_eq!(phase(&app), PuttPhase::Scorecard);
    assert_eq!(app.world().resource::<CurrentLevel>().index, 1);
}

#[test]
fn next_is_focused_only_after_sinking() {
    let mut app = practise(0);
    for _ in 0..MAX_STROKES {
        shoot(&mut app);
        stop_at(&mut app, TEE, STILL);
    }
    assert_eq!(phase(&app), PuttPhase::Scorecard);
    let shown = buttons(&mut app);
    assert!(shown.contains(&("Next hole".into(), false)), "{shown:?}");
    assert!(shown.contains(&("Retry".into(), true)), "{shown:?}");
}

#[test]
fn falling_on_the_last_stroke_leaves_no_ball_behind() {
    let mut app = course(SHARED);
    app.world_mut().trigger(TakeTurn);
    app.update();
    for _ in 0..MAX_STROKES - 1 {
        shoot(&mut app);
        stop_at(&mut app, TEE, STILL);
    }
    shoot(&mut app);
    touch_sensor(&mut app, crate::level::FallZone);
    assert_eq!((phase(&app), current(&app)), (PuttPhase::Handover, 1));
    let whose: Vec<usize> = balls(&mut app).iter().map(|ball| ball.0).collect();
    assert_eq!(whose, [1], "only Bo's ball");
}

#[test]
fn a_ball_that_drops_in_late_still_ends_the_hole() {
    let mut app = practice();
    shoot(&mut app);
    stop_at(&mut app, TEE, STILL);
    assert_eq!(phase(&app), PuttPhase::Aiming);
    touch_sensor(&mut app, Hole);
    for _ in 0..15 {
        app.update();
    }
    assert_eq!(phase(&app), PuttPhase::Scorecard);
    assert_eq!(round(&app).total(0), 1);
}

#[test]
fn quitting_right_after_the_last_putt_keeps_the_result() {
    let mut app = course(SHARED);
    ace(&mut app);
    ace(&mut app);
    app.world_mut().trigger(NextHole);
    app.update();
    ready(&mut app);
    ace(&mut app);
    app.world_mut().trigger(TakeTurn);
    app.update();
    shoot(&mut app);
    let member = current(&app);
    app.world_mut().trigger(Sunk { member });
    app.world_mut().trigger(BackToMenu);
    app.update();
    app.update();
    let putt = &app.world().resource::<Save>().0.putt;
    assert_eq!(putt.holes["putt/b.map"].len(), 2);
    assert_eq!(putt.courses["a.map+b.map"].top_ten.len(), 2);
}

#[test]
fn sinking_ends_the_hole_once() {
    let mut app = practice();
    shoot(&mut app);
    app.world_mut().trigger(Sunk { member: 0 });
    app.world_mut().trigger(OffCourse { member: 0 });
    app.world_mut().trigger(Sunk { member: 0 });
    stop_at(&mut app, TEE, STILL);
    assert_eq!(phase(&app), PuttPhase::Rolling, "time to enjoy it");
    for _ in 0..15 {
        app.update();
    }
    assert_eq!(phase(&app), PuttPhase::Scorecard);
    assert_eq!(round(&app).total(0), 1);
}

#[test]
fn a_course_records_every_player() {
    let mut app = course(SHARED);
    ace(&mut app);
    ace(&mut app);
    assert_eq!(phase(&app), PuttPhase::Scorecard);
    app.world_mut().trigger(NextHole);
    app.update();
    ready(&mut app);
    assert_eq!(app.world().resource::<CurrentLevel>().index, 1);
    assert_eq!(current(&app), 1, "Bo starts the second hole");
    // Bo's profile vanishes before the end: skipped, without a fuss.
    let mut save = app.world_mut().resource_mut::<Save>();
    assert!(save.0.putt.holes["putt/a.map"].contains_key("Bo"));
    assert!(save.0.putt.courses.is_empty(), "the course isn't over yet");
    save.0.delete_profile("Bo");
    ace(&mut app);
    ace(&mut app);
    assert_eq!(phase(&app), PuttPhase::Scorecard);
    let save = &app.world().resource::<Save>().0;
    let record = &save.putt.courses["a.map+b.map"];
    assert_eq!((record.best["Ana"], record.top_ten.len()), (2, 1));
    assert!(!save.putt.holes["putt/b.map"].contains_key("Bo"));

    // No hole after the last; playing again starts over.
    app.world_mut().trigger(NextHole);
    app.update();
    assert_eq!(phase(&app), PuttPhase::Scorecard);
    app.world_mut().trigger(PlayAgain);
    app.update();
    ready(&mut app);
    assert_eq!(app.world().resource::<CurrentLevel>().index, 0);
    assert_eq!((round(&app).hole(), round(&app).total(0)), (0, 0));
}

#[test]
fn leaving_clears_the_round() {
    let mut app = course(SHARED);
    ace(&mut app);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Escape);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
    app.update();
    assert_eq!(
        *app.world().resource::<State<AppState>>().get(),
        AppState::Menu
    );
    assert!(!app.world().contains_resource::<PuttRound>());
    assert!(!app.world().contains_resource::<Party>());
    assert!(!app.world().contains_resource::<PuttCourse>());
    assert_eq!(count::<Ball>(&mut app), 0);
    assert_eq!(count::<PlayerCamera>(&mut app), 0);
    assert_eq!(count::<LevelRoot>(&mut app), 0);
    let holes = &app.world().resource::<Save>().0.putt.holes;
    assert!(holes["putt/a.map"].contains_key("Ana"), "Ana had finished");
}

/// Something pushes the current player's ball this far.
fn push(app: &mut App, metres: f32) {
    let member = current(app);
    let mut query = app
        .world_mut()
        .query::<(&PuttBall, &mut Transform, &mut LinearVelocity)>();
    for (ball, mut at, mut velocity) in query.iter_mut(app.world_mut()) {
        if ball.member == member {
            at.translation.x += metres;
            velocity.0 = Vec3::X;
        }
    }
    app.update();
    app.update();
}

/// One putt played, and the next one being aimed from `LIE`.
fn aiming_from_a_lie() -> App {
    let mut app = practice();
    shoot(&mut app);
    stop_at(&mut app, LIE, STILL);
    // Aimed with the keys, which stays put.
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::ArrowUp);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
    app.update();
    assert!(app.world().resource::<aim::Aim>().0.is_some());
    app
}

const LIE: Vec3 = Vec3::new(3.0, 0.25, -4.0);

#[test]
fn a_pushed_ball_rolls_again() {
    let mut app = aiming_from_a_lie();
    push(&mut app, 1.0);
    assert_eq!(phase(&app), PuttPhase::Rolling);
    assert_eq!(app.world().resource::<aim::Aim>().0, None);
    let there = Vec3::new(5.0, 0.25, -4.0);
    stop_at(&mut app, there, STILL);
    assert_eq!(
        (phase(&app), round(&app).strokes(0)),
        (PuttPhase::Aiming, 1)
    );
    assert_eq!(balls(&mut app), [(0, there, 0.0)]);
}

#[test]
fn a_pushed_ball_can_still_sink() {
    let mut app = aiming_from_a_lie();
    push(&mut app, 1.0);
    touch_sensor(&mut app, Hole);
    for _ in 0..15 {
        app.update();
    }
    assert_eq!(phase(&app), PuttPhase::Scorecard);
    assert_eq!(round(&app).total(0), 1);
}

#[test]
fn a_pushed_ball_off_the_course_is_free() {
    let mut app = aiming_from_a_lie();
    push(&mut app, 1.0);
    app.world_mut().trigger(OffCourse { member: 0 });
    app.update();
    assert_eq!(
        (phase(&app), round(&app).strokes(0)),
        (PuttPhase::Aiming, 1)
    );
    assert_eq!(balls(&mut app), [(0, LIE, 0.0)]);
    // The next putt counts as usual again.
    shoot(&mut app);
    app.world_mut().trigger(OffCourse { member: 0 });
    app.update();
    assert_eq!(round(&app).strokes(0), 3);
}

#[test]
fn a_ball_pushed_into_a_jam_goes_back_to_the_last_putt() {
    // Not to where it lay: whatever pushed it into the jam would do so again.
    let mut app = aiming_from_a_lie();
    push(&mut app, 1.0);
    let held = Resting {
        held: true,
        ..STILL
    };
    stop_at(&mut app, Vec3::ZERO, held);
    assert_eq!(
        (phase(&app), round(&app).strokes(0)),
        (PuttPhase::Aiming, 1)
    );
    assert_eq!(balls(&mut app), [(0, TEE + Vec3::Y * BALL_RADIUS, 0.0)]);
}

#[test]
fn a_small_nudge_does_not_drop_the_aim() {
    // In front of the windmill every passing sail may brush the ball. Losing the aim each time
    // would leave no time to putt.
    let mut app = aiming_from_a_lie();
    let aim = app.world().resource::<aim::Aim>().0;
    for _ in 0..4 {
        push(&mut app, 0.1);
        assert_eq!(phase(&app), PuttPhase::Aiming);
        assert_eq!(app.world().resource::<aim::Aim>().0, aim);
    }
    // But many nudges can add up. If it falls then, it goes back to where it lay.
    push(&mut app, 0.2);
    assert_eq!(phase(&app), PuttPhase::Rolling);
    app.world_mut().trigger(OffCourse { member: 0 });
    app.update();
    assert_eq!(balls(&mut app), [(0, LIE, 0.0)]);
}

#[test]
fn a_push_drops_the_aim_even_with_a_key_held() {
    let mut app = aiming_from_a_lie();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::ArrowUp);
    push(&mut app, 1.0);
    assert_eq!(phase(&app), PuttPhase::Rolling);
    assert!(!app.world().resource::<aim::Aiming>().can_cancel());
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
    stop_at(&mut app, LIE, STILL);
    app.update();
    assert_eq!(phase(&app), PuttPhase::Aiming);
    assert_eq!(app.world().resource::<aim::Aim>().0, None);
}

#[test]
fn a_putt_is_not_taken_for_a_push() {
    // With the keys, the putt and the check for pushes happen in the same frame.
    let mut app = aiming_from_a_lie();
    // Just after a ball stops, Space doesn't count yet.
    for _ in 0..5 {
        app.update();
    }
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Space);
    app.update();
    app.update();
    assert_eq!(
        (phase(&app), round(&app).strokes(0)),
        (PuttPhase::Rolling, 2)
    );
    assert_eq!(count::<Pushed>(&mut app), 0);
}

#[test]
fn a_ball_pushed_off_remembers_the_last_putt() {
    let mut app = aiming_from_a_lie();
    push(&mut app, 1.0);
    app.world_mut().trigger(OffCourse { member: 0 });
    app.update();
    push(&mut app, 1.0);
    let held = Resting {
        held: true,
        ..STILL
    };
    stop_at(&mut app, Vec3::ZERO, held);
    assert_eq!(balls(&mut app), [(0, TEE + Vec3::Y * BALL_RADIUS, 0.0)]);
}

/// Whose colour the turn line shows, if any.
fn turn_swatch(app: &mut App) -> Option<usize> {
    app.update();
    let mut query = app
        .world_mut()
        .query_filtered::<(&hud::Swatch, &Node), With<hud::TurnSwatch>>();
    let shown = |(_, node): &(&hud::Swatch, &Node)| node.display != Display::None;
    query.iter(app.world()).find(shown).map(|(dot, _)| dot.0)
}

#[test]
fn the_turn_line_shows_the_players_colour() {
    let mut app = course(SHARED);
    app.world_mut().trigger(TakeTurn);
    app.update();
    assert_eq!(turn_swatch(&mut app), Some(0));
    ace(&mut app);
    app.world_mut().trigger(TakeTurn);
    app.update();
    assert_eq!(turn_swatch(&mut app), Some(1));
    assert_eq!(turn_swatch(&mut practice()), None, "alone there's no need");
}

#[test]
fn balls_and_the_scorecard_have_everyones_colour() {
    let mut app = course(SHARED);
    let mut colours = Vec::new();
    for _ in 0..2 {
        let mut balls = app
            .world_mut()
            .query::<(&PuttBall, &crate::ball::BallColour)>();
        colours.extend(
            balls
                .iter(app.world())
                .map(|(ball, dot)| (ball.member, dot.0)),
        );
        ace(&mut app);
    }
    assert_eq!(colours, [(0, 0), (1, 1)]);
    assert_eq!(phase(&app), PuttPhase::Scorecard);
    let mut dots = app
        .world_mut()
        .query_filtered::<&hud::Swatch, Without<hud::TurnSwatch>>();
    let mut dots: Vec<usize> = dots.iter(app.world()).map(|dot| dot.0).collect();
    dots.sort();
    assert_eq!(dots, [0, 1]);
}
