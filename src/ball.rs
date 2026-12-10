//! The ball: a physics sphere per player, spawned at the level's `ball_start`.
use avian3d::prelude::*;
use bevy::prelude::*;
use bevy_trenchbroom::physics::SceneCollidersReady;

use crate::{
    input::Player,
    level::{BallStart, LevelRoot},
};

/// The ball's radius in metres.
pub const BALL_RADIUS: f32 = 0.25;

/// A player's ball.
#[derive(Component, Debug, Clone, Copy)]
pub struct Ball {
    /// The [`Player`] entity that controls it.
    pub player: Entity,
}

/// Sent when a ball is (re)spawned at the start of a level. The camera listens for it.
#[derive(EntityEvent, Debug, Clone, Copy)]
pub struct BallSpawned {
    /// The new ball.
    #[event_target]
    pub ball: Entity,
    pub player: Entity,
    /// Which way the level's start faces (camera yaw, radians).
    pub yaw: f32,
}

/// The physics parts of a ball.
///
/// - [`GravityScale(0.0)`](GravityScale): the ball ignores Avian's global gravity. Its gravity
///   is its own [`ConstantLinearAcceleration`], tilted by its player's input (see `tilt.rs`).
///   Per-ball gravity means two players on one level could tilt independently one day.
/// - [`SweptCcd`]: continuous collision detection. Each physics step only checks where things
///   *are*, so a fast ball could move further than a thin floor's thickness in one step and
///   pass straight through ("tunnelling"). Avian's speculative contacts already catch this in
///   our tests (300 m/s onto a 1 cm floor); swept CCD, which checks the path in between, is an
///   extra guard for fast-spinning or odd-shaped cases.
pub fn ball_bundle(radius: f32) -> impl Bundle {
    (
        RigidBody::Dynamic,
        Collider::sphere(radius),
        GravityScale(0.0),
        ConstantLinearAcceleration::default(),
        SweptCcd::default(),
        Friction::new(0.8),
        Restitution::new(0.2),
        AngularDamping(0.3),
        // Contacts with coins, goals and fall zones are reported as collision events.
        CollisionEventsEnabled,
        // Physics runs at a fixed rate (64 Hz) that doesn't match the screen's. This draws the
        // ball part-way between its last two physics positions, so it moves smoothly.
        TransformInterpolation,
    )
}

/// Look of the balls, created when there's a renderer.
#[derive(Resource)]
struct BallAssets {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
}

/// Spawns balls when a level is ready, and gives them their look.
pub struct BallPlugin;

impl Plugin for BallPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(spawn_balls).add_observer(dress_ball);
    }
}

/// Adds the ball's mesh and material; only for apps that render.
pub fn ball_assets_plugin(app: &mut App) {
    app.add_systems(Startup, create_ball_assets);
}

fn create_ball_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    use bevy::{
        asset::RenderAssetUsages,
        render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    };
    // A two-tone checker, so you can see the ball roll.
    let (width, height, cell) = (64u32, 32u32, 8u32);
    let mut data = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let light = (x / cell + y / cell).is_multiple_of(2);
            data.extend_from_slice(if light {
                &[235, 80, 60, 255]
            } else {
                &[250, 240, 230, 255]
            });
        }
    }
    let image = Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    commands.insert_resource(BallAssets {
        mesh: meshes.add(Sphere::new(BALL_RADIUS).mesh().uv(32, 16)),
        material: materials.add(StandardMaterial {
            base_color_texture: Some(images.add(image)),
            perceptual_roughness: 0.4,
            ..default()
        }),
    });
}

fn dress_ball(add: On<Add<Ball>>, assets: Option<Res<BallAssets>>, mut commands: Commands) {
    let Some(assets) = assets else { return };
    commands.entity(add.entity).insert((
        Mesh3d(assets.mesh.clone()),
        MeshMaterial3d(assets.material.clone()),
    ));
}

/// When a level's colliders are ready, put a fresh ball for every player at its `ball_start`.
///
/// We wait for [`SceneCollidersReady`] (not just for the scene to spawn) because the level's
/// colliders are built a few frames after its meshes; a ball spawned earlier would fall through
/// the floor.
fn spawn_balls(
    ready: On<SceneCollidersReady>,
    level_roots: Query<(), With<LevelRoot>>,
    children: Query<&Children>,
    starts: Query<&GlobalTransform, With<BallStart>>,
    players: Query<Entity, With<Player>>,
    old_balls: Query<Entity, With<Ball>>,
    mut commands: Commands,
) {
    let root = ready.scene_root_entity;
    if !level_roots.contains(root) {
        return;
    }
    let Some(start) = children
        .iter_descendants(root)
        .find_map(|entity| starts.get(entity).ok())
    else {
        error!("Level has no ball_start");
        return;
    };
    let (_, rotation, translation) = start.to_scale_rotation_translation();
    // The start's facing, as a yaw angle about +Y (0 = looking along -Z).
    let yaw = rotation.to_euler(EulerRot::YXZ).0;

    for ball in &old_balls {
        commands.entity(ball).despawn();
    }
    for player in &players {
        let ball = commands
            .spawn((
                Name::new("Ball"),
                Ball { player },
                ball_bundle(BALL_RADIUS),
                Transform::from_translation(translation + Vec3::Y * BALL_RADIUS),
            ))
            .id();
        commands.trigger(BallSpawned { ball, player, yaw });
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::time::TimeUpdateStrategy;
    use bevy_trenchbroom::physics::SceneCollidersReady;

    use super::*;
    use crate::{
        input::{InputSource, Player, TiltInput},
        level::{BallStart, LevelRoot},
        tilt::TiltPlugin,
    };

    /// A headless app with real physics, stepping 1/60 s per update.
    fn physics_app() -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            TransformPlugin,
            // Avian listens for mesh asset events (for colliders built from meshes).
            AssetPlugin::default(),
            bevy::mesh::MeshPlugin,
            // ...and for scenes (for colliders built from scene meshes).
            bevy::world_serialization::WorldSerializationPlugin,
            PhysicsPlugins::default(),
            BallPlugin,
            TiltPlugin,
        ))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )));
        // `App::run` calls each plugin's `finish` (Avian sets up resources there), but tests
        // drive the app with `update`, so call it ourselves.
        app.finish();
        app
    }

    fn spawn_player(app: &mut App, tilt: Vec2) -> Entity {
        app.world_mut()
            .spawn((
                Player { index: 0 },
                InputSource::KeyboardMouse,
                TiltInput {
                    tilt,
                    yaw_rate: 0.0,
                },
            ))
            .id()
    }

    /// A static floor whose top is at y = 0.
    fn spawn_floor(app: &mut App, thickness: f32) {
        app.world_mut().spawn((
            RigidBody::Static,
            Collider::cuboid(40.0, thickness, 40.0),
            Transform::from_xyz(0.0, -thickness / 2.0, 0.0),
        ));
    }

    fn ball_translation(app: &mut App) -> Vec3 {
        let mut balls = app.world_mut().query_filtered::<&Transform, With<Ball>>();
        balls.single(app.world()).expect("one ball").translation
    }

    #[test]
    fn tilt_right_rolls_ball_right() {
        let mut app = physics_app();
        let player = spawn_player(&mut app, Vec2::X);
        spawn_floor(&mut app, 0.1);
        app.world_mut().spawn((
            Ball { player },
            ball_bundle(BALL_RADIUS),
            Transform::from_xyz(0.0, BALL_RADIUS, 0.0),
        ));
        for _ in 0..120 {
            app.update();
        }
        let position = ball_translation(&mut app);
        assert!(position.x > 0.5, "{position}");
        assert!(position.y > 0.0, "fell through the floor: {position}");
    }

    #[test]
    fn untilted_ball_stays_put() {
        let mut app = physics_app();
        let player = spawn_player(&mut app, Vec2::ZERO);
        spawn_floor(&mut app, 0.1);
        app.world_mut().spawn((
            Ball { player },
            ball_bundle(BALL_RADIUS),
            Transform::from_xyz(0.0, BALL_RADIUS, 0.0),
        ));
        for _ in 0..120 {
            app.update();
        }
        let position = ball_translation(&mut app);
        assert!(position.xz().length() < 0.01, "{position}");
    }

    #[test]
    fn fast_ball_does_not_tunnel() {
        let mut app = physics_app();
        let player = spawn_player(&mut app, Vec2::ZERO);
        spawn_floor(&mut app, 0.01);
        app.world_mut().spawn((
            Ball { player },
            ball_bundle(BALL_RADIUS),
            Transform::from_xyz(0.0, 2.0, 0.0),
            LinearVelocity(Vec3::new(0.0, -300.0, 0.0)),
        ));
        for _ in 0..30 {
            app.update();
        }
        let position = ball_translation(&mut app);
        assert!(position.y > 0.0, "tunnelled through the floor: {position}");
    }

    /// Physics steps at a fixed 64 Hz, but screens refresh at 60, 120 or 144 Hz. Without
    /// interpolation the ball would be drawn where the last step left it: a visible stutter.
    #[test]
    fn ball_motion_is_interpolated_between_physics_steps() {
        let mut world = World::new();
        let ball = world.spawn(ball_bundle(BALL_RADIUS)).id();
        assert!(world.entity(ball).contains::<TransformInterpolation>());
    }

    #[test]
    fn ball_waits_for_colliders() {
        let mut app = physics_app();
        spawn_player(&mut app, Vec2::ZERO);
        let start = Vec3::new(1.0, 2.0, -3.0);
        let root = app
            .world_mut()
            .spawn((LevelRoot, Transform::default()))
            .with_child((BallStart, Transform::from_translation(start)))
            .id();
        for _ in 0..5 {
            app.update();
        }
        let mut balls = app.world_mut().query_filtered::<(), With<Ball>>();
        assert_eq!(balls.iter(app.world()).count(), 0);

        app.world_mut().trigger(SceneCollidersReady {
            scene_root_entity: root,
            collider_entities: Vec::new(),
        });
        app.update();
        assert_eq!(balls.iter(app.world()).count(), 1);
        let position = ball_translation(&mut app);
        assert!(
            (position - (start + Vec3::Y * BALL_RADIUS)).length() < 0.05,
            "{position}"
        );
    }
}
