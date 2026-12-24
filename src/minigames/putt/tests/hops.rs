//! Hopping during a putt. There's no physics here: tests look at whether the ball was told to hop,
//! and say themselves when it did.
use super::*;
use crate::{
    abilities::hop::{Hopped, Hopper},
    action_hud::{ActionStatus, HopStatus},
};

const ORDERS: [TurnOrder; 2] = [TurnOrder::OneAtATime, TurnOrder::Bumping];

/// Ana and Bo, each with a gamepad.
fn with_pads(order: TurnOrder) -> (App, [Entity; 2]) {
    let mut app = app();
    // No fixed steps, so a press stays where a test can see it.
    app.insert_resource(Time::<Fixed>::from_seconds(1e6));
    let pads = [(); 2].map(|_| app.world_mut().spawn(Gamepad::default()).id());
    start_in_order(&mut app, pads.map(Device::Gamepad), order);
    (app, pads)
}

/// Whether pressing hop on `pad` reaches `member`'s ball.
fn press(app: &mut App, pad: Entity, member: usize) -> bool {
    // Past the frame in which the phase changed.
    app.update();
    let button = |app: &mut App, down| {
        let mut pad = app.world_mut().get_mut::<Gamepad>(pad).unwrap();
        pad.digital_mut().reset_all();
        if down {
            pad.digital_mut().press(GamepadButton::South);
        }
    };
    button(app, true);
    app.update();
    button(app, false);
    let mut balls = app.world_mut().query::<(&PuttBall, &mut Hopper)>();
    let mut pressed = false;
    for (ball, mut hopper) in balls.iter_mut(app.world_mut()) {
        pressed |= ball.member == member && hopper.pressed();
        *hopper = Hopper::default();
    }
    pressed
}

fn hopped(app: &mut App, member: usize) {
    let mut balls = app.world_mut().query::<(Entity, &PuttBall)>();
    let ball = balls
        .iter(app.world())
        .find(|(_, ball)| ball.member == member)
        .expect("a ball")
        .0;
    app.world_mut().trigger(Hopped { ball });
    app.update();
}

/// What the HUD says about hopping.
fn shown(app: &mut App) -> Option<HopStatus> {
    app.update();
    app.world().resource::<ActionStatus>().hop
}

fn left(left: u32) -> Option<HopStatus> {
    Some(HopStatus { left: Some(left) })
}

#[test]
fn hops_only_while_your_putt_rolls() {
    for order in ORDERS {
        let (mut app, pads) = with_pads(order);
        assert!(!press(&mut app, pads[0], 0), "aiming");
        assert_eq!(shown(&mut app), None);
        shoot(&mut app);
        assert!(press(&mut app, pads[0], 0), "{order:?}");
        assert_eq!(shown(&mut app), left(2));
        app.world_mut().trigger(Sunk { member: 0 });
        assert!(!press(&mut app, pads[0], 0), "in the cup");
        assert_eq!(shown(&mut app), None);
    }
}

#[test]
fn the_putting_press_doesnt_hop() {
    let mut app = practice();
    app.insert_resource(Time::<Fixed>::from_seconds(1e6));
    app.update();
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.press(KeyCode::Space);
    // The first press shows the arrow, the second putts. Nothing clears them in between here.
    for _ in 0..10 {
        app.update();
        if phase(&app) == PuttPhase::Rolling {
            break;
        }
    }
    assert_eq!(phase(&app), PuttPhase::Rolling);
    app.update();
    let mut hoppers = app.world_mut().query::<&Hopper>();
    assert!(!hoppers.single(app.world()).unwrap().pressed());
    assert_eq!(round(&app).hops_left(0), 2);
}

#[test]
fn two_hops_then_none() {
    for order in ORDERS {
        let (mut app, pads) = with_pads(order);
        shoot(&mut app);
        for used in 0..2 {
            assert_eq!(shown(&mut app), left(2 - used));
            assert!(press(&mut app, pads[0], 0));
            assert_eq!(round(&app).hops_left(0), 2 - used, "a press is free");
            hopped(&mut app, 0);
        }
        assert!(!press(&mut app, pads[0], 0), "{order:?}");
        assert_eq!(shown(&mut app), left(0));
        assert_eq!(round(&app).hops_left(1), 2, "Bo's are his own");
        assert_eq!(round(&app).strokes(0), 1, "hops cost no strokes");
    }
}

#[test]
fn hops_are_not_given_back() {
    let (mut app, pads) = with_pads(TurnOrder::OneAtATime);
    shoot(&mut app);
    hopped(&mut app, 0);
    app.world_mut().trigger(OffCourse { member: 0 });
    app.update();
    app.update();
    shoot(&mut app);
    assert_eq!(round(&app).hops_left(0), 1);
    assert!(press(&mut app, pads[0], 0));
}

#[test]
fn only_the_current_players_device_hops() {
    for order in ORDERS {
        let (mut app, pads) = with_pads(order);
        shoot(&mut app);
        assert!(!press(&mut app, pads[1], 0), "{order:?}");
    }
}

#[test]
fn balls_moved_by_something_else_cant_hop() {
    // Pushed while aiming, and so rolling, but not from a putt.
    let (mut app, pads) = with_pads(TurnOrder::OneAtATime);
    shoot(&mut app);
    let ball = |app: &mut App| {
        let mut balls = app.world_mut().query_filtered::<Entity, With<PuttBall>>();
        balls.single(app.world()).unwrap()
    };
    let entity = ball(&mut app);
    app.world_mut()
        .entity_mut(entity)
        .insert(Pushed { from: TEE });
    assert!(!press(&mut app, pads[0], 0), "pushed");

    let (mut app, pads) = with_pads(TurnOrder::OneAtATime);
    shoot(&mut app);
    let entity = ball(&mut app);
    app.world_mut().get_mut::<Resting>(entity).unwrap().held = true;
    assert!(!press(&mut app, pads[0], 0), "in a machine");

    for (putt_over, put_back) in [(true, 0), (false, 1)] {
        let (mut app, pads) = with_pads(TurnOrder::Bumping);
        shoot(&mut app);
        let entity = ball(&mut app);
        let mut lie = app.world_mut().get_mut::<Lie>(entity).unwrap();
        (lie.putt_over, lie.put_back) = (putt_over, put_back);
        assert!(!press(&mut app, pads[0], 0), "{putt_over} {put_back}");
    }
}

/// Taps Space `times` times.
fn tap_space(app: &mut App, times: usize) {
    for _ in 0..times {
        for down in [true, false] {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            if down {
                keys.press(KeyCode::Space);
            }
            app.update();
        }
    }
}

/// Space also putts. Someone still pressing it as their ball goes off mustn't lose a stroke.
#[test]
fn mashing_hop_doesnt_take_the_next_putt() {
    let mut app = practice();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_millis(20),
    ));
    shoot(&mut app);
    app.world_mut().trigger(OffCourse { member: 0 });
    app.update();
    tap_space(&mut app, 4);
    assert_eq!(
        (phase(&app), round(&app).strokes(0)),
        (PuttPhase::Aiming, 2)
    );
    assert_eq!(app.world().resource::<aim::Aim>().0, None, "no arrow");
    for _ in 0..30 {
        app.update();
    }
    tap_space(&mut app, 2);
    assert_eq!(round(&app).strokes(0), 3, "a moment later it putts again");
}

#[test]
fn mashing_hop_doesnt_press_what_comes_next() {
    use crate::ui::PressGuard;
    // The next player's Ready, and the scorecard's Next.
    for next in [PuttPhase::Handover, PuttPhase::Scorecard] {
        let mut app = if next == PuttPhase::Handover {
            let mut app = course(SHARED);
            app.world_mut().trigger(TakeTurn);
            app.update();
            app
        } else {
            practice()
        };
        for _ in 0..MAX_STROKES / 2 {
            shoot(&mut app);
            // Left over from the last stroke.
            app.insert_resource(PressGuard(0.0));
            app.world_mut().trigger(OffCourse { member: 0 });
            app.update();
            app.update();
        }
        assert_eq!(phase(&app), next);
        assert!(app.world().resource::<PressGuard>().0 > 0.0, "{next:?}");
    }
}

/// The line that names the hop button.
fn hint(app: &mut App) -> Option<String> {
    app.update();
    app.update();
    let mut texts = app.world_mut().query::<&Text>();
    let mut texts = texts.iter(app.world());
    texts
        .find(|text| text.0.contains("hop ("))
        .map(|text| text.0.clone())
}

#[test]
fn the_hint_is_for_the_current_players_device() {
    use crate::actions::Controls;
    for (mine, last, shown) in [
        (0, Controls::Gamepad, Some("Space: hop (2 left)")),
        (0, Controls::Keyboard, Some("Space: hop (2 left)")),
        (0, Controls::Touch, None),
        (1, Controls::Keyboard, Some("A: hop (2 left)")),
        (1, Controls::Touch, Some("A: hop (2 left)")),
    ] {
        let mut app = app();
        let pad = app.world_mut().spawn(Gamepad::default()).id();
        let mut devices = [Device::KeyboardPointer, Device::Gamepad(pad)];
        devices.rotate_left(mine);
        start_in_order(&mut app, devices, TurnOrder::OneAtATime);
        shoot(&mut app);
        app.insert_resource(last);
        assert_eq!(hint(&mut app).as_deref(), shown, "{mine} {last:?}");
    }
}
