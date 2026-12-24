//! What a putt ball does on its own: roll to a stop, drop into the cup, or leave the course.
use std::collections::HashSet;

use avian3d::prelude::*;
use bevy::prelude::*;

use super::shot::{Shot, velocity};
use crate::{
    ball::{BALL_RADIUS, BallBounce, WallBounce},
    level::{FallZone, Hole, LevelBounds},
    minigames::original::fell_below,
};

/// How quickly a rolling ball slows down, in m/s².
pub const ROLL_DECELERATION: f32 = 0.8;
/// Slower than this (m/s) counts as still...
const STILL_SPEED: f32 = 0.05;
/// ...if it also stays within this height (metres). Speed won't do for that: after a hop, a ball
/// can go on bouncing less than a centimetre high for good.
const STILL_HEIGHT: f32 = 0.025;
/// ...and after this many seconds of being still, the ball is at rest.
const REST_AFTER: f32 = 0.5;
/// A ball still moving after this many seconds is stuck in something.
pub const JAMMED_AFTER: f32 = 30.0;
/// How much speed two balls keep when they hit each other: a lively click.
const BALL_BOUNCE: f32 = 0.9;
/// How far below the level's lowest point a ball counts as off the course, in metres.
const FALL_MARGIN: f32 = 3.0;

/// A ball in play, and which member of the party it belongs to.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
#[require(Resting)]
pub struct PuttBall {
    pub member: usize,
}

/// How long a ball has been still, and how long since it was hit, in seconds.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
pub struct Resting {
    pub still_for: f32,
    pub rolling_for: f32,
    /// How high it was when it last began to be still.
    pub height: f32,
    /// A machine has hold of it (see [`crate::machines`]): it can't be played from there.
    pub held: bool,
}

impl Resting {
    /// `dt` more seconds have passed, with the ball going sideways at `speed`, and now at `height`.
    pub fn tick(&mut self, speed: f32, height: f32, dt: f32) {
        self.rolling_for += dt;
        if speed < STILL_SPEED && (height - self.height).abs() < STILL_HEIGHT {
            self.still_for += dt;
        } else {
            self.still_for = 0.0;
            self.height = height;
        }
    }

    /// Waiting a moment matters: a ball rolling up a slope is still for an instant too.
    pub fn at_rest(&self) -> bool {
        self.still_for >= REST_AFTER
    }

    /// It stopped in a machine's grip, or has been rolling for so long that something must be
    /// keeping it going.
    pub fn jammed(&self) -> bool {
        if self.at_rest() {
            self.held
        } else {
            self.rolling_for >= JAMMED_AFTER
        }
    }
}

/// A ball that has sunk or left the course, so neither is reported again.
#[derive(Component)]
struct Done;

/// This member's ball dropped into the cup.
#[derive(Event, Debug, Clone, Copy)]
pub struct Sunk {
    pub member: usize,
}

/// This member's ball left the course.
#[derive(Event, Debug, Clone, Copy)]
pub struct OffCourse {
    pub member: usize,
}

pub fn build(app: &mut App) {
    app.add_systems(FixedUpdate, (roll_to_a_stop, track_rest).chain())
        .add_systems(Update, report_balls.run_if(any_with_component::<PuttBall>));
}

/// The velocities that send a ball off on `shot`. It starts out rolling, not sliding: a ball
/// that slid first would lose some of its speed to friction before it rolled.
pub fn launch(shot: Shot) -> (LinearVelocity, AngularVelocity) {
    let velocity = velocity(shot);
    (
        LinearVelocity(velocity),
        AngularVelocity(Vec3::Y.cross(velocity) / BALL_RADIUS),
    )
}

/// How a putting ball meets the world: it banks off walls instead of stopping at them, and is
/// more slippery than the ball for tilting, so its spin doesn't drag it back into the wall.
/// Insert it over `ball_bundle`'s.
pub fn surface() -> impl Bundle {
    (
        // `Min`: use this instead of averaging it with the wall's own (default) friction.
        Friction::new(0.1).with_combine_rule(CoefficientCombine::Min),
        WallBounce(0.7),
        BallBounce(BALL_BOUNCE),
        // `roll_to_a_stop` does all the slowing down; damping the spin would add to it.
        AngularDamping(0.0),
    )
}

/// Slows balls down by the same amount every second, as grass does.
///
/// Avian's own damping takes away a *fraction* of the speed each second, so the ball would
/// creep for a long time before it stopped.
fn roll_to_a_stop(
    time: Res<Time>,
    mut balls: Query<(&mut LinearVelocity, &mut AngularVelocity), With<PuttBall>>,
) {
    for (mut linear, mut angular) in &mut balls {
        let speed = linear.xz().length();
        if speed == 0.0 {
            continue;
        }
        let keep = (1.0 - ROLL_DECELERATION * time.delta_secs() / speed).max(0.0);
        // Not `y`: that's falling, which grass doesn't slow.
        linear.x *= keep;
        linear.z *= keep;
        angular.0 *= keep;
    }
}

fn track_rest(time: Res<Time>, mut balls: Query<(&LinearVelocity, &Transform, &mut Resting)>) {
    for (velocity, at, mut resting) in &mut balls {
        let speed = velocity.xz().length();
        resting.tick(speed, at.translation.y, time.delta_secs());
    }
}

/// Turns contacts with the cup and fall zones into [`Sunk`] and [`OffCourse`], at most one of
/// them per ball. Sinking wins if both happen in the same frame.
fn report_balls(
    mut contacts: MessageReader<CollisionStart>,
    balls: Query<(Entity, &PuttBall, &Transform), Without<Done>>,
    holes: Query<(), With<Hole>>,
    fall_zones: Query<(), With<FallZone>>,
    bounds: Option<Res<LevelBounds>>,
    mut commands: Commands,
) {
    let (mut sunk, mut fallen) = (HashSet::new(), HashSet::new());
    for contact in contacts.read() {
        for (ball, other) in [
            (contact.collider1, contact.collider2),
            (contact.collider2, contact.collider1),
        ] {
            if holes.contains(other) {
                sunk.insert(ball);
            } else if fall_zones.contains(other) {
                fallen.insert(ball);
            }
        }
    }
    for (entity, &PuttBall { member }, transform) in &balls {
        let below = bounds
            .as_ref()
            .is_some_and(|bounds| fell_below(transform.translation.y, bounds, FALL_MARGIN));
        let sunk = sunk.contains(&entity);
        if !sunk && !below && !fallen.contains(&entity) {
            continue;
        }
        // Mark it before triggering: observers may despawn the ball, and inserting on an entity
        // that's gone panics. (`try_insert` forgives one despawned earlier this frame.)
        commands.entity(entity).try_insert(Done);
        if sunk {
            commands.trigger(Sunk { member });
        } else {
            commands.trigger(OffCourse { member });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ball::{Ball, ball_bundle, tests::physics_app};

    #[derive(Resource, Default)]
    struct Reports {
        sunk: usize,
        off: usize,
    }

    /// A 40 m square of floor, 0.75 m thick, round a 0.75 m square cup at the origin (the size
    /// `cup-floor` in tools/brush.nu makes), and a ball `start` m short of it at `speed`.
    fn putt(start: f32, speed: f32) -> (App, Entity) {
        let mut app = physics_app();
        build(&mut app);
        app.init_resource::<Reports>()
            .add_observer(|_: On<Sunk>, mut reports: ResMut<Reports>| reports.sunk += 1)
            .add_observer(|_: On<OffCourse>, mut reports: ResMut<Reports>| reports.off += 1);
        let (r, side) = (0.375, 20.0 - 0.375);
        let slab = |x: f32, z: f32, w: f32, d: f32| {
            (
                Vec3::new(x, -0.375, z),
                Quat::IDENTITY,
                Collider::cuboid(w, 0.75, d),
            )
        };
        let middle = r + side / 2.0;
        app.world_mut().spawn((
            RigidBody::Static,
            Collider::compound(vec![
                slab(-middle, 0.0, side, 40.0),
                slab(middle, 0.0, side, 40.0),
                slab(0.0, -middle, 2.0 * r, side),
                slab(0.0, middle, 2.0 * r, side),
                (
                    Vec3::new(0.0, -0.72, 0.0),
                    Quat::IDENTITY,
                    Collider::cuboid(2.0 * r, 0.06, 2.0 * r),
                ),
            ]),
            Transform::default(),
        ));
        app.world_mut().spawn((
            Hole,
            Sensor,
            RigidBody::Static,
            Collider::cuboid(2.0 * r, 0.375, 2.0 * r),
            Transform::from_xyz(0.0, -0.5, 0.0),
        ));
        let player = app.world_mut().spawn_empty().id();
        let ball = app
            .world_mut()
            .spawn((
                Ball { player },
                PuttBall { member: 0 },
                ball_bundle(BALL_RADIUS),
                Transform::from_xyz(0.0, BALL_RADIUS, start),
            ))
            .insert(surface())
            .id();
        app.update();
        let (mut linear, mut angular) = launch(Shot {
            yaw: 0.0,
            power: 0.0,
        });
        let faster = speed / linear.length();
        linear.0 *= faster;
        angular.0 *= faster;
        app.world_mut().entity_mut(ball).insert((linear, angular));
        (app, ball)
    }

    fn run(app: &mut App, seconds: f32) {
        for _ in 0..(seconds * 60.0) as usize {
            app.update();
        }
    }

    fn position(app: &App, ball: Entity) -> Vec3 {
        app.world().get::<Transform>(ball).unwrap().translation
    }

    #[test]
    fn a_slow_putt_drops_in() {
        let (mut app, _) = putt(0.8, 1.5);
        run(&mut app, 3.0);
        let reports = app.world().resource::<Reports>();
        assert_eq!((reports.sunk, reports.off), (1, 0));
    }

    #[test]
    fn a_fast_putt_passes_over() {
        let (mut app, ball) = putt(1.0, 7.0);
        run(&mut app, 1.0);
        assert_eq!(app.world().resource::<Reports>().sunk, 0);
        let at = position(&app, ball);
        assert!(at.z < -2.0 && at.y < 0.5, "{at}");
    }

    /// Hits a wall 3 m ahead that's turned by `angle`, well clear of the cup. Returns the
    /// velocity just after.
    fn bank(angle: f32) -> Vec3 {
        let (mut app, ball) = putt(18.0, 6.0);
        app.world_mut().spawn((
            RigidBody::Static,
            Collider::cuboid(8.0, 1.0, 0.25),
            Transform::from_xyz(0.0, 0.5, 15.0).with_rotation(Quat::from_rotation_y(angle)),
        ));
        run(&mut app, 0.9);
        app.world().get::<LinearVelocity>(ball).unwrap().0
    }

    #[test]
    fn walls_bank_a_putt() {
        // Straight on, it comes back at a good part of its speed (over 5 m/s at the wall)...
        let back = bank(0.0);
        assert!(back.z > 2.0, "{back}");
        // ...and a wall at 45 degrees sends it round the corner.
        let turned = bank(std::f32::consts::FRAC_PI_4);
        assert!(turned.x.abs() > 3.0, "{turned}");
        assert!(turned.z.abs() < turned.x.abs() / 2.0, "{turned}");
    }

    /// What happened when a putted ball hit one lying still.
    #[derive(Debug)]
    struct Bump {
        /// How fast the putted ball was going just before.
        arrived: f32,
        /// How fast each was going just after.
        putted: Vec3,
        other: Vec3,
        /// The greatest height either ball's centre reached.
        highest: f32,
    }

    /// A putt at `speed`, straight at a ball 2 m ahead, well clear of the cup.
    fn bump(speed: f32) -> Bump {
        let (mut app, putted) = putt(18.0, speed);
        let player = app.world_mut().spawn_empty().id();
        let other = app
            .world_mut()
            .spawn((
                Ball { player },
                PuttBall { member: 1 },
                ball_bundle(BALL_RADIUS),
                Transform::from_xyz(0.0, BALL_RADIUS, 16.0),
            ))
            .insert(surface())
            .id();
        let velocity = |app: &App, ball| app.world().get::<LinearVelocity>(ball).unwrap().0;
        let mut bump = Bump {
            arrived: speed,
            putted: Vec3::ZERO,
            other: Vec3::ZERO,
            highest: 0.0,
        };
        let mut touched = false;
        for _ in 0..120 {
            app.update();
            for ball in [putted, other] {
                bump.highest = bump.highest.max(position(&app, ball).y);
            }
            if !touched {
                let before = velocity(&app, putted).length();
                bump.other = velocity(&app, other);
                bump.putted = velocity(&app, putted);
                touched = bump.other.length() > 0.5;
                if !touched {
                    bump.arrived = before;
                }
            }
        }
        assert!(touched, "they never met");
        bump
    }

    #[test]
    fn a_straight_hit_passes_the_speed_on() {
        let hit = bump(4.0);
        assert!(hit.other.z < -0.7 * hit.arrived, "{hit:?}");
        assert!(hit.putted.length() < 0.3 * hit.arrived, "{hit:?}");
    }

    #[test]
    fn a_hard_hit_keeps_both_balls_low() {
        let hit = bump(crate::minigames::putt::shot::MAX_SPEED);
        assert!(hit.highest < BALL_RADIUS + 0.05, "{hit:?}");
    }

    #[test]
    fn a_putt_rolls_to_rest() {
        let (mut app, ball) = putt(18.0, 4.0);
        // Off to the side, clear of the cup.
        app.world_mut()
            .get_mut::<Transform>(ball)
            .unwrap()
            .translation
            .x = 5.0;
        run(&mut app, 8.0);
        let stopped = position(&app, ball);
        // v^2 / 2a: nothing but `ROLL_DECELERATION` slows it.
        let expected = 4.0 * 4.0 / (2.0 * ROLL_DECELERATION);
        let rolled = 18.0 - stopped.z;
        assert!((rolled - expected).abs() < 0.3, "{rolled} for {expected}");
        assert!(
            rolled > 9.0,
            "a medium putt crosses most of a hole: {rolled}"
        );
        assert!(app.world().get::<Resting>(ball).unwrap().at_rest());
        run(&mut app, 1.0);
        assert!(position(&app, ball).distance(stopped) < 0.01);
    }

    #[test]
    fn falling_off_is_reported_once() {
        let (mut app, ball) = putt(19.5, 0.5);
        app.insert_resource(LevelBounds { min_y: -0.75 });
        app.world_mut().spawn((
            FallZone,
            Sensor,
            RigidBody::Static,
            Collider::cuboid(100.0, 1.0, 100.0),
            Transform::from_xyz(0.0, -2.5, 0.0),
        ));
        app.world_mut()
            .get_mut::<Transform>(ball)
            .unwrap()
            .translation
            .z = 21.0;
        run(&mut app, 3.0);
        assert!(position(&app, ball).y < -5.0);
        let reports = app.world().resource::<Reports>();
        assert_eq!((reports.sunk, reports.off), (0, 1));
    }

    #[test]
    fn a_tremble_is_rest_but_going_up_or_down_is_not() {
        let mut trembling = Resting::default();
        let mut lifted = Resting::default();
        let mut hopping = Resting::default();
        for i in 0..60 {
            let time = i as f32 / 60.0;
            trembling.tick(0.0, 2.0 + 0.007 * (time * 40.0).sin(), 1.0 / 60.0);
            lifted.tick(0.0, 0.06 * time, 1.0 / 60.0);
            hopping.tick(0.0, 3.13 * time - 4.9 * time * time, 1.0 / 60.0);
            assert!(!lifted.at_rest() && (time > 0.63 || !hopping.at_rest()));
        }
        assert!(trembling.at_rest());
    }

    #[test]
    fn resting_takes_a_moment_and_jamming_half_a_minute() {
        let mut resting = Resting::default();
        resting.tick(0.0, 0.0, 0.4);
        assert!(!resting.at_rest());
        resting.tick(1.0, 0.0, 0.1);
        resting.tick(0.0, 0.0, 0.4);
        assert!(!resting.at_rest(), "moving starts the wait again");
        resting.tick(0.0, 0.0, 0.2);
        assert!(resting.at_rest());
        let mut rolling = Resting::default();
        rolling.tick(1.0, 0.0, 29.0);
        assert!(!rolling.jammed());
        rolling.tick(1.0, 0.0, 1.5);
        assert!(rolling.jammed());
        rolling.tick(0.0, 0.0, 1.0);
        assert!(!rolling.jammed(), "it came to rest after all");
        rolling.held = true;
        assert!(rolling.jammed(), "but not where it can be played");
    }
}
