//! The ball: a physics sphere per player, spawned at the level's `ball_start`.
use avian3d::prelude::*;
use bevy::{ecs::system::SystemParam, prelude::*};
use bevy_trenchbroom::physics::SceneCollidersReady;

use crate::{
    abilities::hop::Hopper,
    input::Player,
    level::{BallStart, CurrentLevel, LevelRoot},
    minigames::MiniGameKind,
    party::{COLOURS, MAX_PLAYERS},
};

/// The ball's radius in metres.
pub const BALL_RADIUS: f32 = 0.25;

/// A player's ball.
#[derive(Component, Debug, Clone, Copy)]
#[require(Hopper)]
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

/// Which kinds of thing collide. Each collider is a *member* of some layers and lists the layers
/// it can touch; two collide only if each accepts the other. Things are in `Default` and accept
/// everything unless they say otherwise.
#[derive(PhysicsLayer, Debug, Default, Clone, Copy)]
pub enum GameLayer {
    #[default]
    Default,
    /// Every ball is in this one too, for machines that should touch only balls.
    Ball,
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
        CollisionLayers::new([GameLayer::Default, GameLayer::Ball], LayerMask::ALL),
        GravityScale(0.0),
        ConstantLinearAcceleration::default(),
        SweptCcd::default(),
        Friction::new(0.8),
        Restitution::new(0.2),
        AngularDamping(0.3),
        // Contacts with coins, goals and fall zones are reported as collision events.
        CollisionEventsEnabled,
        // Lets [`BallContactHooks`] smooth the seams between floor blocks.
        ActiveCollisionHooks::MODIFY_CONTACTS,
        // Physics runs at a fixed rate (64 Hz) that doesn't match the screen's. This draws the
        // ball part-way between its last two physics positions, so it moves smoothly.
        TransformInterpolation,
    )
}

/// How far (metres) an edge contact may sit from a floor's surface and still count as a seam in
/// that floor.
const SEAM_TOLERANCE: f32 = 0.02;
/// Edge contacts tilted further than this (radians) from the floor are real edges, not seams.
const SEAM_MAX_TILT: f32 = std::f32::consts::FRAC_PI_3;

/// How much of its speed a ball keeps when it bounces off a wall (0 to 1), instead of what its
/// `Restitution` says. Floors and edges keep that, so a lively ball doesn't hop about on them.
#[derive(Component, Debug, Clone, Copy)]
pub struct WallBounce(pub f32);

/// How much of their speed two balls keep when they hit each other (0 to 1), if both have this.
/// Without it they'd thud together like a ball landing on a floor.
#[derive(Component, Debug, Clone, Copy)]
pub struct BallBounce(pub f32);

/// Contacts whose normal points less upwards or downwards than this are with walls.
const WALL_MAX_NORMAL_Y: f32 = 0.3;

/// Smooths the seams between a level's blocks for rolling balls, and applies [`WallBounce`].
///
/// A level's floor is many convex blocks (one per TrenchBroom brush) joined into one compound
/// collider. Where two blocks meet flush, a rolling ball touches the *edge* of the next block a
/// moment before it rolls onto its top. The contact with that edge pushes along the line from
/// the edge to the ball's centre, tilted backwards and up, and a fast ball hops: a "ghost
/// collision" (see <https://box2d.org/posts/2020/06/ghost-collisions/>).
///
/// Avian's *collision hooks* let a game adjust contacts after they're found and before the
/// solver uses them. This one runs for contact pairs involving a ball (balls carry
/// [`ActiveCollisionHooks::MODIFY_CONTACTS`]). All of a pair's contacts arrive together, one
/// *manifold* per block touched, so the hook can see the face the ball is rolling on next to the
/// edge it is catching. An edge or corner contact lying on that face's plane, tilted less than
/// [`SEAM_MAX_TILT`] from it, is a seam, and is dropped: the face already holds the ball up, so
/// the ball rolls straight over. (Only turning the seam's normal to match the face isn't enough:
/// its contact point is still ahead of the ball, where a rolling ball's surface moves *down*,
/// so the solver pushes up hard there.) A face contact (such as rolling into a real ramp) is never changed, and nor is an edge
/// with no face beside it (rolling off a real drop).
///
/// Two balls with [`BallBounce`] click apart here too, without friction: the front of a rolling
/// ball turns downwards, so friction would press the other ball down and let this one climb it.
#[derive(SystemParam)]
pub struct BallContactHooks<'w, 's> {
    balls: Query<'w, 's, Option<&'static WallBounce>, With<Ball>>,
    bouncy: Query<'w, 's, &'static BallBounce>,
    bodies: Query<'w, 's, &'static RigidBody>,
}

impl CollisionHooks for BallContactHooks<'_, '_> {
    fn modify_contacts(&self, contacts: &mut ContactPair, _commands: &mut Commands) -> bool {
        if let Ok([a, b]) = self
            .bouncy
            .get_many([contacts.collider1, contacts.collider2])
        {
            for manifold in &mut contacts.manifolds {
                manifold.restitution = a.0.min(b.0);
                manifold.friction = 0.0;
            }
            return true;
        }
        // Only levels have seams and walls: contacts with moving things stay as they are.
        let still = |body: Option<Entity>| {
            body.is_none_or(|body| self.bodies.get(body).is_ok_and(RigidBody::is_static))
        };
        if !still(contacts.body1) && !still(contacts.body2) {
            return true;
        }
        let ball = self.balls.get(contacts.collider1);
        if let Ok(bounce) = ball.or_else(|_| self.balls.get(contacts.collider2)) {
            smooth_seams(&mut contacts.manifolds);
            if let Some(bounce) = bounce {
                for manifold in &mut contacts.manifolds {
                    if manifold.normal.y.abs() < WALL_MAX_NORMAL_Y {
                        manifold.restitution = bounce.0;
                    }
                }
            }
        }
        // `false` would drop the contacts altogether; we only adjust them.
        true
    }
}

/// Whether a contact point touches an edge or corner (rather than a face) of either shape. A
/// ball only has "faces", so this is about the block.
fn on_edge_or_corner(point: &ContactPoint) -> bool {
    [point.feature_id1, point.feature_id2]
        .iter()
        .any(|feature| feature.is_edge() || feature.is_vertex())
}

/// See [`BallContactHooks`]. All manifolds of one pair share a normal direction convention, so
/// their normals can be compared directly.
fn smooth_seams(manifolds: &mut Vec<ContactManifold>) {
    let is_face = |manifold: &ContactManifold| {
        !manifold.points.is_empty() && !manifold.points.iter().any(on_edge_or_corner)
    };
    let faces: Vec<(Vec3, Vec3)> = manifolds
        .iter()
        .filter(|manifold| is_face(manifold))
        .map(|manifold| (manifold.normal, manifold.points[0].point))
        .collect();
    let is_seam = |manifold: &ContactManifold| {
        !is_face(manifold)
            && faces.iter().any(|(normal, on_face)| {
                manifold.normal.dot(*normal) > SEAM_MAX_TILT.cos()
                    && manifold
                        .points
                        .iter()
                        .all(|point| (point.point - *on_face).dot(*normal).abs() < SEAM_TOLERANCE)
            })
    };
    manifolds.retain(|manifold| !is_seam(manifold));
}

/// Which player's colour a ball has (an index into [`crate::party::COLOURS`]). Without one it's
/// the first.
#[derive(Component, Debug, Clone, Copy)]
pub struct BallColour(pub usize);

/// Look of the balls, created when there's a renderer.
#[derive(Resource)]
struct BallAssets {
    mesh: Handle<Mesh>,
    /// One for each of [`COLOURS`].
    materials: [Handle<StandardMaterial>; MAX_PLAYERS],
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
    let mut checker = |colour: [u8; 3]| {
        let (width, height, cell) = (64u32, 32u32, 8u32);
        let mut data = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let light = (x / cell + y / cell).is_multiple_of(2);
                let [r, g, b] = if light { colour } else { [250, 240, 230] };
                data.extend_from_slice(&[r, g, b, 255]);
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
        images.add(image)
    };
    commands.insert_resource(BallAssets {
        mesh: meshes.add(Sphere::new(BALL_RADIUS).mesh().uv(32, 16)),
        materials: COLOURS.map(|colour| {
            materials.add(StandardMaterial {
                base_color_texture: Some(checker(colour)),
                perceptual_roughness: 0.4,
                ..default()
            })
        }),
    });
}

fn dress_ball(
    add: On<Add<Ball>>,
    colours: Query<&BallColour>,
    assets: Option<Res<BallAssets>>,
    mut commands: Commands,
) {
    let Some(assets) = assets else { return };
    // Everything a ball is spawned with is there by the time this observer runs.
    let colour = colours.get(add.entity).map_or(0, |colour| colour.0);
    commands.entity(add.entity).insert((
        Mesh3d(assets.mesh.clone()),
        MeshMaterial3d(assets.materials[colour % MAX_PLAYERS].clone()),
    ));
}

/// Where a ball starts in the level under `root`: its centre, resting on the `ball_start`, and
/// the start's facing as a yaw angle about +Y (0 = looking along -Z).
pub fn ball_start(
    root: Entity,
    children: &Query<&Children>,
    starts: &Query<&GlobalTransform, With<BallStart>>,
) -> Option<(Vec3, f32)> {
    let start = children
        .iter_descendants(root)
        .find_map(|entity| starts.get(entity).ok())?;
    let (_, rotation, translation) = start.to_scale_rotation_translation();
    let yaw = rotation.to_euler(EulerRot::YXZ).0;
    Some((translation + Vec3::Y * BALL_RADIUS, yaw))
}

/// When a level's colliders are ready, put a fresh ball for every player at its `ball_start`.
///
/// We wait for [`SceneCollidersReady`] (not just for the scene to spawn) because the level's
/// colliders are built a few frames after its meshes; a ball spawned earlier would fall through
/// the floor.
#[allow(clippy::too_many_arguments)]
fn spawn_balls(
    ready: On<SceneCollidersReady>,
    level_roots: Query<(), With<LevelRoot>>,
    children: Query<&Children>,
    starts: Query<&GlobalTransform, With<BallStart>>,
    players: Query<Entity, With<Player>>,
    old_balls: Query<Entity, With<Ball>>,
    current: Option<Res<CurrentLevel>>,
    mut commands: Commands,
) {
    let root = ready.scene_root_entity;
    // Putt places its own balls, one turn at a time.
    let putt = current.is_some_and(|current| current.mini_game == MiniGameKind::Putt);
    if putt || !level_roots.contains(root) {
        return;
    }
    let Some((position, yaw)) = ball_start(root, &children, &starts) else {
        error!("Level has no ball_start");
        return;
    };

    for ball in &old_balls {
        commands.entity(ball).despawn();
    }
    for player in &players {
        let ball = commands
            .spawn((
                Name::new("Ball"),
                Ball { player },
                ball_bundle(BALL_RADIUS),
                Transform::from_translation(position),
            ))
            .id();
        commands.trigger(BallSpawned { ball, player, yaw });
    }
}

#[cfg(test)]
pub(crate) mod tests {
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
    pub(crate) fn physics_app() -> App {
        physics_app_with(|_| {})
    }

    /// [`physics_app`], with whatever plugins `extra` adds.
    pub(crate) fn physics_app_with(extra: impl FnOnce(&mut App)) -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            TransformPlugin,
            // Avian listens for mesh asset events (for colliders built from meshes).
            AssetPlugin::default(),
            bevy::mesh::MeshPlugin,
            // ...and for scenes (for colliders built from scene meshes).
            bevy::world_serialization::WorldSerializationPlugin,
            PhysicsPlugins::default().with_collision_hooks::<BallContactHooks>(),
            BallPlugin,
            crate::abilities::AbilitiesPlugin,
            TiltPlugin,
        ))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )));
        extra(&mut app);
        // `App::run` calls each plugin's `finish` (Avian sets up resources there), but tests
        // drive the app with `update`, so call it ourselves.
        app.finish();
        app
    }

    #[test]
    fn each_colour_has_its_own_material() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), BallPlugin))
            .init_asset::<Mesh>()
            .init_asset::<Image>()
            .init_asset::<StandardMaterial>();
        ball_assets_plugin(&mut app);
        app.update();
        let player = app.world_mut().spawn_empty().id();
        let looks = [None, Some(0), Some(1), Some(2), Some(3)].map(|colour| {
            let mut ball = app.world_mut().spawn_empty();
            match colour {
                Some(colour) => ball.insert((BallColour(colour), Ball { player })),
                None => ball.insert(Ball { player }),
            };
            let look = ball.get::<MeshMaterial3d<StandardMaterial>>();
            look.expect("dressed").0.id()
        });
        assert_eq!(looks[0], looks[1], "red is the usual ball");
        let different: std::collections::HashSet<_> = looks.into_iter().collect();
        assert_eq!(different.len(), 4);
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
    fn putt_levels_spawn_no_ball_by_themselves() {
        for (mini_game, balls) in [(MiniGameKind::Putt, 0), (MiniGameKind::Original, 1)] {
            let mut world = World::new();
            world.add_observer(spawn_balls);
            world.insert_resource(CurrentLevel {
                mini_game,
                index: 0,
            });
            world.spawn(Player { index: 0 });
            let root = world.spawn(LevelRoot).id();
            world.spawn((BallStart, GlobalTransform::default(), ChildOf(root)));
            world.trigger(SceneCollidersReady {
                scene_root_entity: root,
                collider_entities: vec![],
            });
            world.flush();
            let mut query = world.query::<&Ball>();
            assert_eq!(query.iter(&world).count(), balls, "{mini_game:?}");
        }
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

    /// Rolls a ball at `speed` m/s along +X over a floor made of two blocks whose tops meet
    /// flush at x = 0 (as two brushes in a level do), and returns the highest the ball got.
    fn highest_over_a_join(speed: f32) -> f32 {
        let mut app = physics_app();
        let player = spawn_player(&mut app, Vec2::ZERO);
        // One static body made of both blocks, like a level's worldspawn: one convex hull per
        // brush (as bevy_trenchbroom builds them, not `Collider::cuboid`, whose edges and corners
        // are reported a little differently), joined into a compound collider.
        let corners: Vec<Vec3> = [-1.0, 1.0]
            .into_iter()
            .flat_map(|x| [-1.0, 1.0].map(|y| (x, y)))
            .flat_map(|(x, y)| [-1.0, 1.0].map(|z| Vec3::new(x * 2.0, y * 0.125, z * 2.0)))
            .collect();
        let block = Collider::convex_hull(&corners).unwrap();
        app.world_mut().spawn((
            RigidBody::Static,
            Collider::compound(vec![
                (Vec3::new(-2.0, -0.125, 0.0), Quat::IDENTITY, block.clone()),
                (Vec3::new(2.0, -0.125, 0.0), Quat::IDENTITY, block),
            ]),
            Transform::default(),
        ));
        app.world_mut().spawn((
            Ball { player },
            ball_bundle(BALL_RADIUS),
            Transform::from_xyz(-1.5, BALL_RADIUS, 0.0),
            LinearVelocity(Vec3::X * speed),
            AngularVelocity(Vec3::NEG_Z * speed / BALL_RADIUS),
        ));
        let mut highest: f32 = 0.0;
        for _ in 0..90 {
            app.update();
            let position = ball_translation(&mut app);
            if position.x < 1.9 {
                highest = highest.max(position.y);
            }
        }
        highest
    }

    #[test]
    fn rolling_across_a_flush_join_stays_on_the_floor() {
        for speed in [3.0, 6.0, 9.0] {
            let highest = highest_over_a_join(speed);
            assert!(
                highest < BALL_RADIUS + 0.02,
                "at {speed} m/s the ball rose to {highest} (resting height {BALL_RADIUS})"
            );
        }
    }

    #[test]
    fn a_fast_ball_still_climbs_ramps_and_flies_off_crests() {
        // Flat (top y = 0) to x = -3, a 15 degree ramp up to x = 0, then flat again at its top.
        let top = 3.0 * 15f32.to_radians().tan();
        let mut app = physics_app();
        let player = spawn_player(&mut app, Vec2::ZERO);
        let wedge = Collider::convex_hull(&[
            Vec3::new(-3.0, 0.0, -2.0),
            Vec3::new(-3.0, 0.0, 2.0),
            Vec3::new(0.0, top, -2.0),
            Vec3::new(0.0, top, 2.0),
            Vec3::new(-3.0, -0.25, -2.0),
            Vec3::new(-3.0, -0.25, 2.0),
            Vec3::new(0.0, -0.25, -2.0),
            Vec3::new(0.0, -0.25, 2.0),
        ])
        .unwrap();
        app.world_mut().spawn((
            RigidBody::Static,
            Collider::compound(vec![
                (
                    Vec3::new(-5.0, -0.125, 0.0),
                    Quat::IDENTITY,
                    Collider::cuboid(4.0, 0.25, 4.0),
                ),
                (Vec3::ZERO, Quat::IDENTITY, wedge),
                (
                    Vec3::new(2.0, top - 0.5, 0.0),
                    Quat::IDENTITY,
                    Collider::cuboid(4.0, 1.0, 4.0),
                ),
            ]),
            Transform::default(),
        ));
        app.world_mut().spawn((
            Ball { player },
            ball_bundle(BALL_RADIUS),
            Transform::from_xyz(-5.0, BALL_RADIUS, 0.0),
            LinearVelocity(Vec3::X * 9.0),
            AngularVelocity(Vec3::NEG_Z * 9.0 / BALL_RADIUS),
        ));
        let (mut reached_top, mut highest_past_crest) = (false, f32::MIN);
        for _ in 0..120 {
            app.update();
            let position = ball_translation(&mut app);
            // Never sinks into the ramp: the ramp's face contacts are left alone.
            if (-3.0..0.0).contains(&position.x) {
                let surface = (position.x + 3.0) * top / 3.0;
                assert!(
                    position.y > surface + BALL_RADIUS - 0.05,
                    "sank into the ramp: {position}"
                );
            }
            if (0.0..2.0).contains(&position.x) {
                reached_top = true;
                highest_past_crest = highest_past_crest.max(position.y);
            }
        }
        assert!(reached_top, "the ball never climbed the ramp");
        // Going over the crest fast, it leaves the floor for a moment, as a real ball would.
        assert!(
            highest_past_crest > top + BALL_RADIUS + 0.03,
            "no lift-off at the crest: highest {highest_past_crest}, resting {}",
            top + BALL_RADIUS
        );
    }
}
