//! Hopping.
use avian3d::prelude::*;
use bevy::prelude::*;

use crate::ball::Ball;

/// How fast a hop sends the ball up, in m/s: √(2 · gravity · 0.5 m), so it rises half a metre.
pub const HOP_SPEED: f32 = 3.13;
/// How forgiving the timing is, in seconds: a press this long before landing still counts, and
/// so does one this long after rolling off an edge.
pub const GRACE: f32 = 0.1;
/// Something pushing the ball up at least this steeply (1 is straight up) is ground, not a wall.
const GROUND_MIN_UP: f32 = 0.5;
/// Avian also reports contacts that are about to happen. A gap up to this wide (metres) counts
/// as touching.
const TOUCHING_GAP: f32 = 0.02;

/// Decides when a ball hops. Every ball has one (it's *required* by [`Ball`], so Bevy adds it).
///
/// Players press a little early or late, so this remembers for a moment that they pressed, and
/// that the ball was on the ground. (Platform games call that "jump buffering" and "coyote time".)
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct Hopper {
    /// How much longer the last press counts.
    wanted: f32,
    /// How much longer the ball counts as on the ground.
    ground: f32,
    /// How much longer contacts with the ground mean nothing, just after a hop.
    rising: f32,
    /// Hops left in the air before it has to land, for a ball with a [`DoubleHop`].
    air_hops: u8,
}

impl Hopper {
    /// The player pressed hop.
    pub fn press(&mut self) {
        self.wanted = GRACE;
    }

    /// Whether a press is still waiting for the ground.
    pub fn pressed(&self) -> bool {
        self.wanted > 0.0
    }

    /// `dt` more seconds have passed. Whether to hop now.
    pub fn step(&mut self, on_ground: bool, double: bool, dt: f32) -> bool {
        // Contacts are a step old, so just after a hop the ball still seems to be on the ground.
        if on_ground && self.rising <= 0.0 {
            self.ground = GRACE;
            self.air_hops = 1;
        }
        let from_ground = self.ground > 0.0;
        if self.wanted > 0.0 && (from_ground || (double && self.air_hops > 0)) {
            if !from_ground {
                self.air_hops = 0;
            }
            (self.wanted, self.ground, self.rising) = (0.0, 0.0, GRACE);
            return true;
        }
        self.wanted -= dt;
        self.ground -= dt;
        self.rising -= dt;
        false
    }
}

/// For now, this ball can hop once more in mid-air each time it leaves the ground.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct DoubleHop {
    /// Seconds.
    pub left: f32,
}

/// This ball just hopped.
#[derive(EntityEvent, Debug, Clone, Copy)]
pub struct Hopped {
    #[event_target]
    pub ball: Entity,
}

/// When balls hop, in `FixedUpdate`.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct HopSystems;

pub(super) fn build(app: &mut App) {
    app.add_systems(FixedUpdate, hop.in_set(HopSystems));
}

/// Makes balls hop.
///
/// Hopping *sets* the upward speed instead of adding to it. Added up, a second hop straight after
/// the first would go four times as high; this way it's worth the same whenever it comes.
fn hop(
    time: Res<Time>,
    contacts: Option<Res<ContactGraph>>,
    sensors: Query<(), With<Sensor>>,
    mut balls: Query<(Entity, &mut Hopper, &mut LinearVelocity, Has<DoubleHop>), With<Ball>>,
    mut commands: Commands,
) {
    for (ball, mut hopper, mut velocity, double) in &mut balls {
        let on_ground = contacts
            .as_ref()
            .is_some_and(|contacts| on_ground(ball, contacts, &sensors));
        if hopper.step(on_ground, double, time.delta_secs()) {
            velocity.y = velocity.y.max(HOP_SPEED);
            commands.trigger(Hopped { ball });
        }
    }
}

/// Whether something solid is holding `ball` up, going by the last physics step's contacts.
fn on_ground(ball: Entity, contacts: &ContactGraph, sensors: &Query<(), With<Sensor>>) -> bool {
    contacts
        .contact_pairs_with(ball)
        .filter(|pair| !sensors.contains(pair.collider1) && !sensors.contains(pair.collider2))
        .any(|pair| {
            // Normals point from the first collider to the second; we want "towards the ball".
            let towards_ball = if pair.collider2 == ball { 1.0 } else { -1.0 };
            pair.manifolds.iter().any(|manifold| {
                manifold.normal.y * towards_ball > GROUND_MIN_UP
                    && manifold
                        .points
                        .iter()
                        .any(|point| point.penetration > -TOUCHING_GAP)
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ball::{BALL_RADIUS, ball_bundle, tests::physics_app};

    const DT: f32 = 1.0 / 64.0;

    /// `count` steps, none of which may hop.
    fn wait(hopper: &mut Hopper, count: usize, on_ground: bool, double: bool) {
        for _ in 0..count {
            assert!(!hopper.step(on_ground, double, DT));
        }
    }

    #[test]
    fn a_press_on_the_ground_hops_once() {
        let mut hopper = Hopper::default();
        wait(&mut hopper, 5, true, false);
        hopper.press();
        assert!(hopper.step(true, false, DT));
        wait(&mut hopper, 20, true, false);
    }

    #[test]
    fn a_press_just_before_landing_counts() {
        let mut hopper = Hopper::default();
        hopper.press();
        wait(&mut hopper, 5, false, false);
        assert!(hopper.step(true, false, DT));
    }

    #[test]
    fn an_early_press_is_forgotten() {
        let mut hopper = Hopper::default();
        hopper.press();
        wait(&mut hopper, 8, false, false);
        wait(&mut hopper, 1, true, false);
    }

    #[test]
    fn a_press_just_after_an_edge_counts() {
        let mut hopper = Hopper::default();
        wait(&mut hopper, 1, true, false);
        wait(&mut hopper, 4, false, false);
        hopper.press();
        assert!(hopper.step(false, false, DT));
    }

    #[test]
    fn a_late_press_after_an_edge_does_nothing() {
        let mut hopper = Hopper::default();
        wait(&mut hopper, 1, true, false);
        wait(&mut hopper, 8, false, false);
        hopper.press();
        wait(&mut hopper, 1, false, false);
    }

    #[test]
    fn no_second_hop_from_old_contacts() {
        let mut hopper = Hopper::default();
        hopper.press();
        assert!(hopper.step(true, false, DT));
        hopper.press();
        wait(&mut hopper, 1, true, false);
    }

    #[test]
    fn double_hops_once_in_the_air() {
        let mut hopper = Hopper::default();
        hopper.press();
        assert!(hopper.step(true, true, DT));
        wait(&mut hopper, 20, false, true);
        hopper.press();
        assert!(hopper.step(false, true, DT));
        wait(&mut hopper, 10, false, true);
        hopper.press();
        wait(&mut hopper, 10, false, true);
        // Landing gives it back.
        wait(&mut hopper, 1, true, true);
        hopper.press();
        assert!(hopper.step(true, true, DT));
    }

    /// How often balls have hopped.
    #[derive(Resource, Default)]
    struct Hops(u32);

    /// A ball resting on a big floor whose top is at y = 0.
    fn on_a_floor() -> (App, Entity) {
        let mut app = physics_app();
        app.init_resource::<Hops>()
            .add_observer(|_: On<Hopped>, mut hops: ResMut<Hops>| hops.0 += 1);
        app.world_mut().spawn((
            RigidBody::Static,
            Collider::cuboid(40.0, 0.5, 40.0),
            Transform::from_xyz(0.0, -0.25, 0.0),
        ));
        let ball = spawn_ball(&mut app, Vec3::Y * BALL_RADIUS);
        run(&mut app, 30);
        (app, ball)
    }

    fn spawn_ball(app: &mut App, at: Vec3) -> Entity {
        let player = app.world_mut().spawn_empty().id();
        app.world_mut()
            .spawn((
                Ball { player },
                ball_bundle(BALL_RADIUS),
                Transform::from_translation(at),
            ))
            .id()
    }

    fn run(app: &mut App, updates: usize) {
        for _ in 0..updates {
            app.update();
        }
    }

    fn press(app: &mut App, ball: Entity) {
        app.world_mut().get_mut::<Hopper>(ball).unwrap().press();
    }

    fn velocity(app: &App, ball: Entity) -> Vec3 {
        app.world().get::<LinearVelocity>(ball).unwrap().0
    }

    fn height(app: &App, ball: Entity) -> f32 {
        app.world().get::<Transform>(ball).unwrap().translation.y
    }

    /// The highest the ball gets above where it lay, pressing hop whenever `when` says.
    fn highest(app: &mut App, ball: Entity, updates: usize, when: impl Fn(usize) -> bool) -> f32 {
        let from = height(app, ball);
        let mut highest = from;
        for i in 0..updates {
            if when(i) {
                press(app, ball);
            }
            app.update();
            highest = highest.max(height(app, ball));
        }
        highest - from
    }

    #[test]
    fn a_hop_is_half_a_metre() {
        let (mut app, ball) = on_a_floor();
        let rise = highest(&mut app, ball, 90, |i| i == 0);
        assert!((0.45..0.55).contains(&rise), "{rise}");
        assert_eq!(app.world().resource::<Hops>().0, 1);
    }

    #[test]
    fn a_double_hop_is_a_metre() {
        let (mut app, ball) = on_a_floor();
        app.world_mut()
            .entity_mut(ball)
            .insert(DoubleHop { left: 10.0 });
        // The second press at the top of the first hop.
        let rise = highest(&mut app, ball, 120, |i| i == 0 || i == 19);
        assert!((0.9..1.1).contains(&rise), "{rise}");
        assert_eq!(app.world().resource::<Hops>().0, 2);
    }

    #[test]
    fn a_hop_keeps_its_way() {
        let (mut app, ball) = on_a_floor();
        app.world_mut().entity_mut(ball).insert((
            LinearVelocity(Vec3::X * 3.0),
            AngularVelocity(Vec3::NEG_Z * 3.0 / BALL_RADIUS),
        ));
        run(&mut app, 5);
        let before = velocity(&app, ball).x;
        press(&mut app, ball);
        run(&mut app, 12);
        assert!(height(&app, ball) > 0.5, "it should be in the air");
        assert!((velocity(&app, ball).x - before).abs() < 0.1);
    }

    #[test]
    fn walls_are_not_ground() {
        let mut app = physics_app();
        app.world_mut().spawn((
            RigidBody::Static,
            Collider::cuboid(1.0, 40.0, 40.0),
            Transform::from_xyz(0.5, 0.0, 0.0),
        ));
        let ball = spawn_ball(&mut app, Vec3::NEG_X * BALL_RADIUS);
        for _ in 0..30 {
            // Pressed against the wall as it falls.
            app.world_mut().get_mut::<LinearVelocity>(ball).unwrap().x = 1.0;
            press(&mut app, ball);
            app.update();
            assert!(velocity(&app, ball).y <= 0.0);
        }
    }

    #[test]
    fn sensors_are_not_ground() {
        let mut app = physics_app();
        app.world_mut().spawn((
            RigidBody::Static,
            Collider::cuboid(4.0, 2.0, 4.0),
            Sensor,
            Transform::from_xyz(0.0, -1.2, 0.0),
        ));
        let ball = spawn_ball(&mut app, Vec3::Y * BALL_RADIUS);
        for _ in 0..30 {
            press(&mut app, ball);
            app.update();
            assert!(velocity(&app, ball).y <= 0.0);
        }
    }

    #[test]
    fn pressing_wildly_never_stacks() {
        let (mut app, ball) = on_a_floor();
        let rise = highest(&mut app, ball, 180, |_| true);
        assert!(rise < 0.55, "{rise}");
        assert!(app.world().resource::<Hops>().0 >= 3);
    }
}
