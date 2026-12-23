//! The windmill: a tower with a gateway through its foot, and sails that sweep past it.
//!
//! The sails are driven by a motor on their hinge. A motor pushes only as hard as its
//! `max_torque`, so they're a real part of the physics: they knock balls away, and a ball caught
//! in them holds them up.
use avian3d::prelude::*;
use bevy::prelude::*;

use super::{MachineModels, ModelParts, fade::Fades, water_wheel::Rotor};
use crate::{ball::GameLayer, level::Windmill};

/// How dense the sails are, for their weight (a ball's is 1).
const DENSITY: f32 = 1.0;
/// How hard the motor can push, in newton-metres. In trials, a ball rolled straight through at
/// 0.05; at 0.4 the sails stop it but don't throw it about. How many putts get past hardly
/// depends on this or the weight, though: that's down to how wide the sails are.
const MAX_TORQUE: f32 = 0.4;
/// How quickly the motor brings the sails back to their speed.
const MOTOR_DAMPING: f32 = 20.0;

pub fn build(app: &mut App) {
    app.add_systems(Update, raise_windmills);
}

/// Gives each new [`Windmill`] its tower and turning sails.
///
/// As with the water wheel, the level's entity is the axle: a body that never moves. Here it's
/// the tower too. The sails are its child, so removing the level removes everything.
#[allow(clippy::type_complexity)]
fn raise_windmills(
    windmills: Query<(Entity, &Windmill, &GlobalTransform), Without<RigidBody>>,
    models: Res<MachineModels>,
    parts: ModelParts,
    mut commands: Commands,
) {
    for (tower, windmill, at) in &windmills {
        let Some((tower_shape, tower_look)) = parts.get(&models.windmill_tower) else {
            continue;
        };
        let Some((sails_shape, sails_look)) = parts.get(&models.windmill_sails) else {
            continue;
        };
        commands
            .entity(tower)
            .insert((RigidBody::Static, tower_shape, Fades::default()));
        if let Some(look) = tower_look {
            commands.entity(tower).with_child(look);
        }
        let mut sails = commands.spawn((
            Name::new("Sails"),
            Rotor,
            RigidBody::Dynamic,
            sails_shape,
            ColliderDensity(DENSITY),
            Friction::new(0.1),
            // Only balls: brushing against the tower or a wall would jam them.
            CollisionLayers::new(GameLayer::Default, GameLayer::Ball),
            // Already turning when the first ball arrives.
            AngularVelocity(at.rotation() * Vec3::Z * windmill.speed),
            Transform::default(),
            Visibility::default(),
            TransformInterpolation,
            ChildOf(tower),
        ));
        if let Some(look) = sails_look {
            sails.with_child(look);
        }
        let sails = sails.id();
        let motor = AngularMotor {
            target_velocity: windmill.speed,
            max_torque: MAX_TORQUE,
            ..AngularMotor::new(MotorModel::AccelerationBased {
                stiffness: 0.0,
                damping: MOTOR_DAMPING,
            })
        };
        commands.spawn((
            RevoluteJoint::new(tower, sails)
                .with_hinge_axis(Vec3::Z)
                .with_motor(motor),
            ChildOf(tower),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ball::{BALL_RADIUS, Ball, ball_bundle},
        level::LevelRoot,
        machines::tests::machine_app,
        minigames::putt::physics::surface,
    };

    const AXLE: Vec3 = Vec3::new(3.0, 2.0, -2.0);

    /// A windmill at `angle` (degrees) on a floor. Returns the level and the sails too.
    fn app(angle: f32) -> (App, Entity, Entity) {
        let mut app = machine_app();
        let level = app
            .world_mut()
            .spawn((LevelRoot, Transform::default(), Visibility::default()))
            .id();
        app.world_mut().spawn((
            RigidBody::Static,
            Collider::cuboid(40.0, 1.0, 40.0),
            Transform::from_xyz(0.0, -0.5, 0.0),
            ChildOf(level),
        ));
        app.world_mut().spawn((
            Windmill { speed: 1.2 },
            Transform::from_translation(AXLE)
                .with_rotation(Quat::from_rotation_y(angle.to_radians())),
            ChildOf(level),
        ));
        for _ in 0..3 {
            app.update();
        }
        let sails = all_sails(&mut app);
        assert_eq!(sails.len(), 1, "one set of sails");
        (app, level, sails[0])
    }

    fn all_sails(app: &mut App) -> Vec<Entity> {
        let mut sails = app.world_mut().query_filtered::<Entity, With<Rotor>>();
        sails.iter(app.world()).collect()
    }

    fn run(app: &mut App, seconds: f32) {
        for _ in 0..(seconds * 60.0) as usize {
            app.update();
        }
    }

    fn spin(app: &App, sails: Entity) -> f32 {
        app.world().get::<AngularVelocity>(sails).unwrap().length()
    }

    fn at_speed(speed: f32) -> bool {
        (speed - 1.2).abs() < 0.06
    }

    #[test]
    fn sails_turn_at_their_speed() {
        for angle in [0.0f32, 90.0] {
            let (mut app, _, sails) = app(angle);
            run(&mut app, 5.0);
            assert!(at_speed(spin(&app, sails)), "{}", spin(&app, sails));
            let at = app.world().get::<GlobalTransform>(sails).unwrap();
            assert!(at.translation().distance(AXLE) < 0.01, "{at:?}");
            let axis = Quat::from_rotation_y(angle.to_radians()) * Vec3::Z;
            let spin = app.world().get::<AngularVelocity>(sails).unwrap().0;
            assert!(spin.normalize().dot(axis) > 0.999, "{spin}");
        }
    }

    #[test]
    fn a_ball_slows_the_sails() {
        let (mut app, _, sails) = app(0.0);
        // Held there, as if wedged.
        let ball = app
            .world_mut()
            .spawn((
                RigidBody::Static,
                Collider::sphere(BALL_RADIUS),
                CollisionLayers::new([GameLayer::Default, GameLayer::Ball], LayerMask::ALL),
                Transform::from_translation(AXLE - Vec3::Y * 1.5),
            ))
            .id();
        run(&mut app, 4.0);
        assert!(spin(&app, sails) < 0.1, "{}", spin(&app, sails));
        app.world_mut().despawn(ball);
        run(&mut app, 3.0);
        assert!(at_speed(spin(&app, sails)), "{}", spin(&app, sails));
    }

    #[test]
    fn sails_push_a_ball() {
        let (mut app, _, _) = app(0.0);
        let player = app.world_mut().spawn_empty().id();
        let ball = app
            .world_mut()
            .spawn((
                Ball { player },
                ball_bundle(BALL_RADIUS),
                Transform::from_xyz(AXLE.x, BALL_RADIUS, AXLE.z),
            ))
            .insert(surface())
            .id();
        let mut fastest = 0f32;
        for _ in 0..180 {
            app.update();
            let speed = app.world().get::<LinearVelocity>(ball).unwrap().length();
            fastest = fastest.max(speed);
        }
        assert!(fastest > 0.3, "{fastest}");
    }

    #[test]
    fn sails_ignore_the_level() {
        let (mut app, _, sails) = app(0.0);
        app.world_mut().spawn((
            RigidBody::Static,
            Collider::cuboid(1.0, 1.0, 1.0),
            Transform::from_translation(AXLE - Vec3::Y * 1.5),
        ));
        run(&mut app, 4.0);
        assert!(at_speed(spin(&app, sails)), "{}", spin(&app, sails));
    }

    #[test]
    fn a_windmill_goes_away_with_its_level() {
        let (mut app, level, _) = app(0.0);
        app.world_mut().entity_mut(level).despawn();
        run(&mut app, 0.2);
        assert!(all_sails(&mut app).is_empty());
        let mut left = app
            .world_mut()
            .query_filtered::<Entity, Or<(With<RevoluteJoint>, With<Windmill>)>>();
        assert_eq!(left.iter(app.world()).count(), 0);
    }
}
