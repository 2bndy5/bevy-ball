//! Turns with everyone's ball on the course at once.
use super::*;

const NEAR: Vec3 = Vec3::new(1.0, 0.25, -10.0);
const FAR: Vec3 = Vec3::new(3.0, 0.25, -4.0);
const NEARER: Vec3 = Vec3::new(1.0, 0.25, -15.0);

/// Ana and Bo on these devices, bumping.
fn on_devices(devices: [Device; 2]) -> App {
    let mut app = app();
    start_in_order(&mut app, devices, TurnOrder::Bumping);
    app
}

/// Ana and Bo bumping, each with a gamepad.
fn bumping_course() -> App {
    let mut app = app();
    let pads = [(); 2].map(|_| app.world_mut().spawn(Gamepad::default()).id());
    start_in_order(&mut app, pads.map(Device::Gamepad), TurnOrder::Bumping);
    app
}

/// Moves `member`'s ball to `at` and says how long it's been still.
fn stop_with(app: &mut App, member: usize, at: Vec3, resting: Resting) {
    let mut query = app
        .world_mut()
        .query::<(&PuttBall, &mut Transform, &mut Resting, &mut LinearVelocity)>();
    for (ball, mut transform, mut rest, mut velocity) in query.iter_mut(app.world_mut()) {
        if ball.member == member {
            velocity.0 = Vec3::ZERO;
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

/// Longer than any pause.
fn wait(app: &mut App) {
    for _ in 0..16 {
        app.update();
    }
}

/// These balls come to rest here, and the turn moves on.
fn stop_all(app: &mut App, balls: &[(usize, Vec3)]) {
    // Any pause first, so that what stopped is what's looked at.
    wait(app);
    for &(member, at) in balls {
        stop_with(app, member, at, STILL);
    }
    wait(app);
}

/// Both have teed off. Ana lies at `NEAR` and Bo, whose turn it is, at `FAR`.
fn both_teed_off() -> App {
    let mut app = bumping_course();
    tee_off(&mut app);
    app
}

fn tee_off(app: &mut App) {
    for (member, at) in [(0, NEAR), (1, FAR)] {
        assert_eq!(current(app), member);
        shoot(app);
        stop_all(app, &[(member, at)]);
    }
    assert_eq!((phase(app), current(app)), (PuttPhase::Aiming, 1));
}

fn place_of(app: &mut App, member: usize) -> Vec3 {
    let balls = balls(app);
    balls.iter().find(|ball| ball.0 == member).unwrap().1
}

fn members(app: &mut App) -> Vec<usize> {
    let mut members: Vec<usize> = balls(app).iter().map(|ball| ball.0).collect();
    members.sort();
    members
}

fn strokes(app: &App) -> [u32; 2] {
    [round(app).strokes(0), round(app).strokes(1)]
}

/// Whose balls the camera may follow.
fn followed(app: &mut App) -> Vec<usize> {
    let mut query = app
        .world_mut()
        .query_filtered::<&PuttBall, Without<OffCamera>>();
    query.iter(app.world()).map(|ball| ball.member).collect()
}

fn sink(app: &mut App, member: usize) {
    app.world_mut().trigger(Sunk { member });
    app.update();
}

fn go_off(app: &mut App, member: usize) {
    app.world_mut().trigger(OffCourse { member });
    app.update();
}

#[test]
fn turns_alternate_with_every_ball_on_the_course() {
    let mut app = bumping_course();
    assert_eq!((phase(&app), current(&app)), (PuttPhase::Aiming, 0));
    assert_eq!(members(&mut app), [0], "Bo hasn't teed off");
    shoot(&mut app);
    stop_all(&mut app, &[(0, NEAR)]);
    assert_eq!((phase(&app), current(&app)), (PuttPhase::Aiming, 1));
    assert_eq!(members(&mut app), [0, 1]);
    assert_eq!(followed(&mut app), [1]);
    shoot(&mut app);
    stop_all(&mut app, &[(1, FAR)]);
    assert_eq!(current(&app), 1, "Bo is farther away");
    shoot(&mut app);
    stop_all(&mut app, &[(1, NEARER)]);
    assert_eq!(current(&app), 0, "now Ana is");
    assert_eq!(strokes(&app), [1, 2]);
    // One camera, on Ana's ball, looking at the cup.
    assert_eq!(followed(&mut app), [0]);
    let mut cameras = app.world_mut().query::<&PlayerCamera>();
    let camera = cameras.single(app.world()).unwrap();
    assert!((camera.yaw - facing(NEAR, CUP)).abs() < 1e-4);
    assert!(camera.focus.distance(NEAR) < 0.01, "{}", camera.focus);
}

#[test]
fn facing_looks_that_way() {
    for to in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
        let way = Quat::from_rotation_y(facing(Vec3::ZERO, to)) * Vec3::NEG_Z;
        assert!(way.distance(to) < 1e-5, "{way} for {to}");
    }
}

#[test]
fn the_turn_waits_for_every_ball() {
    let mut app = both_teed_off();
    shoot(&mut app);
    stop_with(&mut app, 1, NEARER, STILL);
    assert_eq!(phase(&app), PuttPhase::Rolling, "Ana's hasn't stopped");
    stop_with(&mut app, 0, NEAR, STILL);
    assert_eq!(phase(&app), PuttPhase::Aiming);
}

#[test]
fn a_ball_knocked_in_is_sunk_with_its_own_strokes() {
    let mut app = both_teed_off();
    shoot(&mut app);
    sink(&mut app, 0);
    stop_all(&mut app, &[(1, NEAR)]);
    let score = round(&app).score(0, 0).unwrap();
    assert_eq!((score.strokes, score.sunk), (1, true));
    assert_eq!((current(&app), strokes(&app)), (1, [1, 2]));
    assert_eq!(members(&mut app), [1], "Ana's ball is out of the way");
    let holes = &app.world().resource::<Save>().0.putt.holes;
    assert_eq!(holes["putt/a.map"]["Ana"].fewest_strokes, Some(1));
}

#[test]
fn a_ball_knocked_off_goes_back_for_free() {
    let mut app = both_teed_off();
    shoot(&mut app);
    stop_with(&mut app, 0, Vec3::ZERO, Resting::default());
    go_off(&mut app, 0);
    assert_eq!(strokes(&app), [1, 2]);
    assert_eq!(place_of(&mut app, 0), NEAR);
    assert_eq!(phase(&app), PuttPhase::Rolling, "Bo's ball is still going");
    assert_eq!(followed(&mut app), [1]);
    // Off again in the same stroke: the same.
    go_off(&mut app, 0);
    assert_eq!(strokes(&app), [1, 2]);
    assert_eq!(place_of(&mut app, 0), NEAR);
    // It clearly can't stay there: back to the last putt, still for free.
    go_off(&mut app, 0);
    assert_eq!(strokes(&app), [1, 2]);
    assert_eq!(place_of(&mut app, 0), TEE + Vec3::Y * BALL_RADIUS);
}

#[test]
fn being_knocked_off_after_your_putt_has_stopped_is_free() {
    let mut app = both_teed_off();
    shoot(&mut app);
    stop_with(&mut app, 1, NEARER, STILL);
    assert_eq!(phase(&app), PuttPhase::Rolling, "Ana's is still going");
    go_off(&mut app, 1);
    assert_eq!(strokes(&app), [1, 2], "Bo's putt was over");
    assert_eq!(place_of(&mut app, 1), NEARER);
}

/// Bo has putted past Ana on a shared device, so she's being handed it.
fn handing_over_to_ana() -> App {
    let mut app = on_devices(SHARED);
    for (member, at) in [(0, NEAR), (1, FAR)] {
        app.world_mut().trigger(TakeTurn);
        app.update();
        shoot(&mut app);
        stop_all(&mut app, &[(member, at)]);
    }
    shoot(&mut app);
    stop_all(&mut app, &[(1, NEARER)]);
    assert_eq!((phase(&app), current(&app)), (PuttPhase::Handover, 0));
    app
}

#[test]
fn a_ball_dropping_in_during_the_handover_passes_the_turn_on() {
    let mut app = handing_over_to_ana();
    sink(&mut app, 0);
    stop_all(&mut app, &[(1, NEARER)]);
    assert_eq!((phase(&app), current(&app)), (PuttPhase::Handover, 1));
    assert_eq!(members(&mut app), [1]);
}

#[test]
fn the_last_ball_dropping_in_during_the_handover_ends_the_hole() {
    let mut app = handing_over_to_ana();
    sink(&mut app, 1);
    wait(&mut app);
    assert_eq!(phase(&app), PuttPhase::Handover, "still Ana's turn");
    sink(&mut app, 0);
    wait(&mut app);
    assert_eq!(phase(&app), PuttPhase::Scorecard);
}

#[test]
fn a_ball_dropping_in_just_as_its_turn_starts_passes_the_turn_on() {
    let mut app = both_teed_off();
    shoot(&mut app);
    stop_with(&mut app, 1, NEARER, STILL);
    let mut query = app.world_mut().query::<(&mut Resting, &Transform)>();
    for (mut resting, at) in query.iter_mut(app.world_mut()) {
        *resting = Resting {
            height: at.translation.y,
            ..STILL
        };
    }
    app.update();
    // The turn has passed to Ana, but the new phase only starts next frame.
    assert_eq!((phase(&app), current(&app)), (PuttPhase::Rolling, 0));
    sink(&mut app, 0);
    stop_all(&mut app, &[(1, NEARER)]);
    assert_eq!((phase(&app), current(&app)), (PuttPhase::Aiming, 1));
    assert_eq!(members(&mut app), [1]);
}

#[test]
fn putting_yourself_off_costs_one_stroke_only_once() {
    let mut app = both_teed_off();
    shoot(&mut app);
    for _ in 0..2 {
        go_off(&mut app, 1);
        assert_eq!(place_of(&mut app, 1), FAR);
        assert_eq!(strokes(&app), [1, 3], "tee shot, putt, penalty");
        assert_eq!(phase(&app), PuttPhase::Rolling);
    }
}

#[test]
fn putting_yourself_off_on_the_last_stroke_ends_your_hole() {
    let mut app = both_teed_off();
    for _ in 1..MAX_STROKES - 1 {
        shoot(&mut app);
        stop_all(&mut app, &[(0, NEAR), (1, FAR)]);
    }
    shoot(&mut app);
    go_off(&mut app, 1);
    stop_all(&mut app, &[(0, NEAR)]);
    assert_eq!((phase(&app), current(&app)), (PuttPhase::Aiming, 0));
    assert_eq!(members(&mut app), [0]);
    let score = round(&app).score(1, 0).unwrap();
    assert_eq!((score.strokes, score.sunk), (MAX_STROKES, false));
}

#[test]
fn a_ball_a_machine_wont_leave_alone_doesnt_hold_up_the_turn() {
    let mut app = both_teed_off();
    shoot(&mut app);
    // Ana's ball never rests. An update is 100 ms, and this is a bit over 90 s.
    for _ in 0..950 {
        let mut query = app
            .world_mut()
            .query::<(&PuttBall, &mut Resting, &mut LinearVelocity)>();
        for (ball, mut resting, mut velocity) in query.iter_mut(app.world_mut()) {
            if ball.member == 0 {
                velocity.0 = Vec3::X;
                resting.still_for = 0.0;
            }
        }
        app.update();
    }
    assert_eq!(phase(&app), PuttPhase::Aiming);
    assert_eq!(strokes(&app), [1, 2]);
}

#[test]
fn a_ball_held_by_a_machine_is_given_back() {
    let mut app = both_teed_off();
    let held = Resting {
        held: true,
        ..STILL
    };
    shoot(&mut app);
    stop_with(&mut app, 0, Vec3::ZERO, held);
    assert_eq!(place_of(&mut app, 0), NEAR);
    wait(&mut app);
    // Bo's own goes back to where it was putted from.
    stop_with(&mut app, 1, Vec3::ZERO, held);
    assert_eq!(place_of(&mut app, 1), FAR);
    assert_eq!(strokes(&app), [1, 2]);
}

#[test]
fn two_balls_sinking_at_once_end_the_course_once() {
    let mut app = both_teed_off();
    shoot(&mut app);
    sink(&mut app, 0);
    sink(&mut app, 1);
    wait(&mut app);
    assert_eq!(phase(&app), PuttPhase::Scorecard);
    app.world_mut().trigger(NextHole);
    app.update();
    ready(&mut app);
    assert_eq!((phase(&app), current(&app)), (PuttPhase::Aiming, 1));
    for member in [1, 0] {
        shoot(&mut app);
        stop_all(&mut app, &[(member, NEAR)]);
    }
    shoot(&mut app);
    app.world_mut().trigger(Sunk { member: 0 });
    app.world_mut().trigger(Sunk { member: 1 });
    wait(&mut app);
    assert_eq!(phase(&app), PuttPhase::Scorecard);
    assert_eq!(members(&mut app), [] as [usize; 0]);
    let putt = &app.world().resource::<Save>().0.putt;
    assert_eq!(putt.courses["a.map+b.map"].top_ten.len(), 2);
}

#[test]
fn a_push_while_aiming_doesnt_lose_the_turn() {
    let mut app = both_teed_off();
    push(&mut app, 1.0);
    assert_eq!(phase(&app), PuttPhase::Rolling);
    stop_all(&mut app, &[(0, NEAR), (1, NEARER)]);
    assert_eq!((phase(&app), current(&app)), (PuttPhase::Aiming, 1));
    assert_eq!(strokes(&app), [1, 1]);
    // Pushed off the course instead: back where it lay, and still Bo's turn.
    push(&mut app, 1.0);
    go_off(&mut app, 1);
    assert_eq!(place_of(&mut app, 1), NEARER);
    stop_all(&mut app, &[(0, NEAR), (1, NEARER)]);
    assert_eq!((current(&app), strokes(&app)), (1, [1, 1]));
}

#[test]
fn another_ball_moving_doesnt_spoil_the_aim() {
    let mut app = both_teed_off();
    let shot = Shot {
        yaw: 1.0,
        power: 0.5,
    };
    app.world_mut().resource_mut::<aim::Aim>().0 = Some(shot);
    go_off(&mut app, 0);
    assert_eq!(phase(&app), PuttPhase::Aiming);
    assert_eq!(strokes(&app), [1, 1]);
    assert_eq!(place_of(&mut app, 0), NEAR);
    assert_eq!(followed(&mut app), [1]);
    // Even one that drops in. Its ball goes, and Bo plays on.
    sink(&mut app, 0);
    wait(&mut app);
    assert_eq!((phase(&app), current(&app)), (PuttPhase::Aiming, 1));
    assert_eq!(members(&mut app), [1]);
}

#[test]
fn a_shared_device_is_passed_only_when_the_player_changes() {
    let mut app = on_devices(SHARED);
    for (member, at) in [(0, NEAR), (1, FAR)] {
        assert_eq!((phase(&app), current(&app)), (PuttPhase::Handover, member));
        app.world_mut().trigger(TakeTurn);
        app.update();
        shoot(&mut app);
        stop_all(&mut app, &[(member, at)]);
    }
    assert_eq!((phase(&app), current(&app)), (PuttPhase::Aiming, 1));
}

#[test]
fn leaving_clears_every_ball() {
    let mut app = both_teed_off();
    shoot(&mut app);
    sink(&mut app, 0);
    app.world_mut().trigger(BackToMenu);
    app.update();
    app.update();
    assert_eq!(count::<Ball>(&mut app), 0);
    assert!(!app.world().contains_resource::<Cup>());
    assert_eq!(app.world().resource::<Pause>().0, 0.0);
}
