//! Pickups: abilities lying about in a level. A ball holds one at a time, and its player decides
//! when to spend it.
//!
//! What a ball holds, and what it's under the effect of, are components on the ball itself. So a
//! new ball, at the start of an attempt, has nothing, without anyone having to clear anything.
use std::collections::HashSet;

use bevy::prelude::*;

use super::{
    boost::{BOOST_SECS, Boost},
    hop::DoubleHop,
    paused,
};
use crate::{
    ball::{BALL_RADIUS, Ball},
    level::{Pickup, PickupKind},
};

/// A pickup's radius in metres.
pub const PICKUP_RADIUS: f32 = 0.3;
/// How long until a pickup that was taken is back, in seconds.
pub const RETURN_SECS: f32 = 10.0;
/// How long a double hop lasts, in seconds.
pub const DOUBLE_HOP_SECS: f32 = 10.0;
/// How fast pickups turn, in radians per second.
const SPIN: f32 = 1.5;

/// The pickup this ball's player can spend.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Holding(pub PickupKind);

/// Somebody took this pickup, so for now it isn't there.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Away {
    /// Seconds until it's back.
    pub left: f32,
}

/// The player wants to use what their ball holds. Does nothing if that's nothing, or while
/// another effect is running.
#[derive(EntityEvent, Debug, Clone, Copy)]
pub struct Spend {
    #[event_target]
    pub ball: Entity,
}

/// When balls take pickups, in `Update`. A mini-game can limit when that is.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct TakeSystems;

/// A pickup's visible part.
#[derive(Component)]
struct Gem;

/// The look of each kind of pickup.
#[derive(Resource)]
struct PickupAssets {
    mesh: Handle<Mesh>,
    double_hop: Handle<StandardMaterial>,
    boost: Handle<StandardMaterial>,
}

pub(super) fn build(app: &mut App) {
    app.add_observer(spend)
        .add_systems(
            Update,
            (come_back, take.in_set(TakeSystems))
                .chain()
                .run_if(not(paused)),
        )
        .add_systems(FixedUpdate, wear_off.run_if(not(paused)));
}

/// Gives pickups their look; only for apps that render.
pub fn pickup_assets_plugin(app: &mut App) {
    app.add_systems(Startup, create_assets)
        .add_systems(Update, spin)
        .add_observer(dress);
}

/// Seconds left of the effect this ball is under, if any.
pub fn effect_left(double_hop: Option<&DoubleHop>, boost: Option<&Boost>) -> Option<f32> {
    double_hop
        .map(|effect| effect.left)
        .or(boost.map(|effect| effect.left))
}

/// Balls take the pickups they touch, if their hands are free.
///
/// This looks at distances every frame, where coins wait for Avian to report a collision. Those
/// reports only say when touching *starts*, which isn't enough here: the ball may be on the spot
/// already when a pickup comes back, or when its player spends what it held.
#[allow(clippy::type_complexity)]
fn take(
    pickups: Query<(Entity, &Pickup, &GlobalTransform), Without<Away>>,
    balls: Query<(Entity, &Transform), (With<Ball>, Without<Holding>)>,
    mut commands: Commands,
) {
    // Commands only run after this system, so remember whose hands were just filled.
    let mut full = HashSet::new();
    for (entity, pickup, place) in &pickups {
        let taker = balls.iter().find(|(ball, at)| {
            !full.contains(ball)
                && at.translation.distance(place.translation()) <= BALL_RADIUS + PICKUP_RADIUS
        });
        let Some((ball, _)) = taker else { continue };
        full.insert(ball);
        commands.entity(ball).insert(Holding(pickup.kind));
        commands
            .entity(entity)
            .insert((Away { left: RETURN_SECS }, Visibility::Hidden));
    }
}

/// Counts down to taken pickups coming back.
fn come_back(time: Res<Time>, mut away: Query<(Entity, &mut Away)>, mut commands: Commands) {
    for (entity, mut away) in &mut away {
        away.left -= time.delta_secs();
        if away.left <= 0.0 {
            commands
                .entity(entity)
                .remove::<Away>()
                .insert(Visibility::Inherited);
        }
    }
}

#[allow(clippy::type_complexity)]
fn spend(
    spend: On<Spend>,
    balls: Query<(&Holding, Option<&DoubleHop>, Option<&Boost>)>,
    mut commands: Commands,
) {
    let Ok((holding, double_hop, boost)) = balls.get(spend.ball) else {
        return;
    };
    if effect_left(double_hop, boost).is_some() {
        return;
    }
    let mut ball = commands.entity(spend.ball);
    ball.remove::<Holding>();
    match holding.0 {
        PickupKind::DoubleHop => ball.insert(DoubleHop {
            left: DOUBLE_HOP_SECS,
        }),
        PickupKind::Boost => ball.insert(Boost { left: BOOST_SECS }),
    };
}

/// Ends effects whose time is up.
fn wear_off(
    time: Res<Time>,
    mut double_hops: Query<(Entity, &mut DoubleHop)>,
    mut boosts: Query<(Entity, &mut Boost)>,
    mut commands: Commands,
) {
    for (ball, mut effect) in &mut double_hops {
        effect.left -= time.delta_secs();
        if effect.left <= 0.0 {
            commands.entity(ball).remove::<DoubleHop>();
        }
    }
    for (ball, mut effect) in &mut boosts {
        effect.left -= time.delta_secs();
        if effect.left <= 0.0 {
            commands.entity(ball).remove::<Boost>();
        }
    }
}

fn create_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut glowing = |colour: Color| {
        materials.add(StandardMaterial {
            base_color: colour,
            // A little light of its own, so it stands out in the shade as well.
            emissive: colour.to_linear() * 0.6,
            perceptual_roughness: 0.3,
            ..default()
        })
    };
    commands.insert_resource(PickupAssets {
        double_hop: glowing(Color::srgb(0.25, 0.65, 1.0)),
        boost: glowing(Color::srgb(1.0, 0.45, 0.1)),
        // Twenty flat sides, like a cut gem. Flat shading needs a corner of its own for every
        // side, since a corner can only have one normal.
        mesh: meshes.add(
            Sphere::new(PICKUP_RADIUS)
                .mesh()
                .ico(0)
                .expect("few enough corners")
                .with_duplicated_vertices()
                .with_computed_flat_normals(),
        ),
    });
}

fn dress(
    add: On<Add<Pickup>>,
    pickups: Query<&Pickup>,
    assets: Option<Res<PickupAssets>>,
    mut commands: Commands,
) {
    let (Some(assets), Ok(pickup)) = (assets, pickups.get(add.entity)) else {
        return;
    };
    let material = match pickup.kind {
        PickupKind::DoubleHop => &assets.double_hop,
        PickupKind::Boost => &assets.boost,
    };
    commands.entity(add.entity).with_child((
        Gem,
        Mesh3d(assets.mesh.clone()),
        MeshMaterial3d(material.clone()),
    ));
}

fn spin(time: Res<Time>, mut gems: Query<&mut Transform, With<Gem>>) {
    for mut gem in &mut gems {
        gem.rotate_y(SPIN * time.delta_secs());
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::time::TimeUpdateStrategy;

    use super::*;
    use crate::input::CalibrationCountdown;

    const AT: Vec3 = Vec3::new(2.0, 0.25, -3.0);

    /// No physics; 0.1 s passes with every update.
    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::abilities::AbilitiesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                100,
            )));
        app.update();
        app
    }

    fn ball(app: &mut App, at: Vec3) -> Entity {
        let player = app.world_mut().spawn_empty().id();
        app.world_mut()
            .spawn((Ball { player }, Transform::from_translation(at)))
            .id()
    }

    fn pickup(app: &mut App, kind: PickupKind, at: Vec3) -> Entity {
        app.world_mut()
            .spawn((
                Pickup { kind },
                GlobalTransform::from_translation(at),
                Visibility::Inherited,
            ))
            .id()
    }

    fn run(app: &mut App, seconds: f32) {
        for _ in 0..(seconds * 10.0).round() as usize {
            app.update();
        }
    }

    fn held(app: &App, ball: Entity) -> Option<PickupKind> {
        app.world().get::<Holding>(ball).map(|holding| holding.0)
    }

    fn there(app: &App, pickup: Entity) -> bool {
        let away = app.world().get::<Away>(pickup).is_some();
        let hidden = *app.world().get::<Visibility>(pickup).unwrap() == Visibility::Hidden;
        assert_eq!(away, hidden);
        !away
    }

    fn move_to(app: &mut App, ball: Entity, at: Vec3) {
        app.world_mut()
            .get_mut::<Transform>(ball)
            .unwrap()
            .translation = at;
    }

    fn spend(app: &mut App, ball: Entity) {
        app.world_mut().trigger(Spend { ball });
        app.world_mut().flush();
    }

    #[test]
    fn touching_takes_it() {
        let mut app = app();
        let gem = pickup(&mut app, PickupKind::DoubleHop, AT);
        let ball = ball(&mut app, AT + Vec3::X * 0.6);
        app.update();
        assert_eq!(held(&app, ball), None, "just out of reach");
        assert!(there(&app, gem));
        move_to(&mut app, ball, AT + Vec3::X * 0.5);
        app.update();
        assert_eq!(held(&app, ball), Some(PickupKind::DoubleHop));
        assert!(!there(&app, gem));
    }

    #[test]
    fn full_hands_leave_it() {
        let mut app = app();
        let gem = pickup(&mut app, PickupKind::DoubleHop, AT);
        let ball = ball(&mut app, AT);
        app.world_mut()
            .entity_mut(ball)
            .insert(Holding(PickupKind::Boost));
        run(&mut app, 0.5);
        assert_eq!(held(&app, ball), Some(PickupKind::Boost));
        assert!(there(&app, gem));
    }

    #[test]
    fn it_comes_back() {
        let mut app = app();
        let gem = pickup(&mut app, PickupKind::Boost, AT);
        let ball = ball(&mut app, AT);
        app.update();
        move_to(&mut app, ball, Vec3::ZERO);
        run(&mut app, 9.8);
        assert!(!there(&app, gem));
        run(&mut app, 0.4);
        assert!(there(&app, gem));
    }

    #[test]
    fn a_freed_hand_takes_what_it_touches() {
        let mut app = app();
        let gem = pickup(&mut app, PickupKind::Boost, AT);
        let ball = ball(&mut app, AT);
        app.world_mut()
            .entity_mut(ball)
            .insert(Holding(PickupKind::DoubleHop));
        run(&mut app, 0.5);
        spend(&mut app, ball);
        app.update();
        assert_eq!(held(&app, ball), Some(PickupKind::Boost));
        assert!(!there(&app, gem));
        assert!(app.world().get::<DoubleHop>(ball).is_some());
    }

    #[test]
    fn spending_starts_the_effect() {
        let mut app = app();
        let ball = ball(&mut app, AT);
        spend(&mut app, ball);
        assert!(app.world().get::<DoubleHop>(ball).is_none(), "empty-handed");
        app.world_mut()
            .entity_mut(ball)
            .insert(Holding(PickupKind::DoubleHop));
        spend(&mut app, ball);
        assert_eq!(held(&app, ball), None);
        assert_eq!(
            app.world().get::<DoubleHop>(ball),
            Some(&DoubleHop { left: 10.0 })
        );
        run(&mut app, 9.8);
        assert!(app.world().get::<DoubleHop>(ball).is_some());
        run(&mut app, 0.4);
        assert!(app.world().get::<DoubleHop>(ball).is_none());
    }

    #[test]
    fn no_spending_during_an_effect() {
        let mut app = app();
        let ball = ball(&mut app, AT);
        app.world_mut()
            .entity_mut(ball)
            .insert((Holding(PickupKind::Boost), DoubleHop { left: 5.0 }));
        spend(&mut app, ball);
        assert_eq!(held(&app, ball), Some(PickupKind::Boost));
        assert!(app.world().get::<Boost>(ball).is_none());
        run(&mut app, 5.2);
        spend(&mut app, ball);
        assert!(app.world().get::<Boost>(ball).is_some());
    }

    #[test]
    fn nothing_runs_while_calibrating() {
        let mut app = app();
        let gem = pickup(&mut app, PickupKind::Boost, AT);
        app.world_mut().entity_mut(gem).insert(Away { left: 3.0 });
        let ball = ball(&mut app, AT);
        app.world_mut()
            .entity_mut(ball)
            .insert(DoubleHop { left: 5.0 });
        app.insert_resource(CalibrationCountdown(Timer::from_seconds(
            4.0,
            TimerMode::Once,
        )));
        run(&mut app, 3.5);
        assert_eq!(app.world().get::<Away>(gem).unwrap().left, 3.0);
        assert_eq!(app.world().get::<DoubleHop>(ball).unwrap().left, 5.0);
    }

    #[test]
    fn two_balls_cannot_share_one() {
        let mut app = app();
        pickup(&mut app, PickupKind::Boost, AT);
        let balls = [Vec3::X, Vec3::NEG_X].map(|side| ball(&mut app, AT + side * 0.3));
        app.update();
        let holding = balls.iter().filter(|ball| held(&app, **ball).is_some());
        assert_eq!(holding.count(), 1);
    }
}
