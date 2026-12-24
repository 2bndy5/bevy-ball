//! Aiming: turns the current player's device into a [`Shot`], shows it as an arrow, and sends
//! [`Shoot`] when they putt.
//!
//! Three ways to aim, all ending in the same [`Shot`]:
//! - mouse or finger: drag back from the ball like a slingshot, and let go;
//! - gamepad: hold the left stick back and press South (the bottom button);
//! - keyboard: arrow keys turn the aim and set the power, Space putts.
//!
//! Dragging anywhere else, Q/E and the right stick turn the camera, also while the ball rolls.
//! While a shot is being aimed there's a Cancel button: let go of the drag on it, or tap it.
use avian3d::prelude::{Sensor, SpatialQuery, SpatialQueryFilter};
use bevy::{ecs::system::SystemParam, prelude::*, window::PrimaryWindow};

use super::{
    PuttPhase,
    physics::PuttBall,
    shot::{Shot, pulled},
};
use crate::{
    actions::{ActionZones, pressed_in},
    ball::{BALL_RADIUS, BallSpawned},
    camera::PlayerCamera,
    party::{Device, Party, usable},
    tilt::clamp_tilt,
    ui::PressGuard,
};

/// A drag that starts this close to the ball aims; others turn the camera. As a fraction of the
/// window's height, so a phone's small screen has room left for turning the camera...
const GRAB_FRACTION: f32 = 0.12;
/// ...but within these limits, in logical pixels: at least a fingertip.
const GRAB_RADIUS: (f32, f32) = (44.0, 80.0);
/// A drag this long is full power, as a fraction of the window's height.
const FULL_DRAG: f32 = 0.35;
/// How far (radians) the camera turns for a drag as long as the window is high.
const DRAG_TURN: f32 = 2.5;
/// How fast the keys and the right stick turn the camera, in radians per second.
const CAMERA_TURN: f32 = 2.0;
/// How fast the arrow keys turn the aim (radians per second) and change the power (per second).
const KEY_TURN: f32 = 1.2;
const KEY_POWER: f32 = 0.5;
const STICK_DEADZONE: f32 = 0.15;
/// How many straight pieces the arrow is made of, to bend over the ground.
const SEGMENTS: usize = 8;
/// The most the ground may rise or drop between two of them for the arrow to follow. More is a
/// wall, a cup or the edge of the course, which it goes straight over (or into).
const MAX_STEP: f32 = 0.25;
/// How far the arrow floats above the ground, in metres.
const HOVER: f32 = 0.05;

/// How close to the ball a drag has to start to aim, in logical pixels, in a window this high.
fn grab_radius(height: f32) -> f32 {
    (height * GRAB_FRACTION).clamp(GRAB_RADIUS.0, GRAB_RADIUS.1)
}

/// The shot being aimed, if any: what the arrow shows.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct Aim(pub Option<Shot>);

/// The current player putts.
#[derive(Event, Debug, Clone, Copy)]
pub struct Shoot(pub Shot);

/// Where the current ball is on screen, in logical pixels.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct BallOnScreen(pub Option<Vec2>);

/// What the player is in the middle of.
#[derive(Resource, Debug, Default)]
pub struct Aiming {
    drag: Option<Drag>,
    /// The aim set with the arrow keys. It stays put between key presses.
    keys: Option<Shot>,
}

impl Aiming {
    /// Whether a putt is being aimed that Cancel could call off.
    pub fn can_cancel(&self) -> bool {
        self.is_pulling() || self.keys.is_some()
    }

    /// Whether a mouse or finger is pulling back a shot.
    pub fn is_pulling(&self) -> bool {
        self.drag.is_some_and(|drag| drag.kind == DragKind::Shot)
    }
}

/// Where the Cancel button is while it shows, in logical pixels.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct CancelZone(pub Option<Rect>);

#[derive(Debug, Clone, Copy)]
pub struct Drag {
    /// Which finger, or `None` for the mouse.
    finger: Option<u64>,
    from: Vec2,
    kind: DragKind,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DragKind {
    Shot,
    Camera,
}

/// What the mouse or finger did this frame. Positions are in logical pixels, y down.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Pointer {
    Idle,
    Pressed(Option<u64>, Vec2),
    Held(Vec2),
    Released(Vec2),
    /// The browser took the touch away, the cursor left the window, or another window came to
    /// the front: whatever was being dragged is off.
    Lost,
}

pub fn build(app: &mut App) {
    app.init_resource::<Aim>()
        .init_resource::<Aiming>()
        .init_resource::<BallOnScreen>()
        .init_resource::<CancelZone>()
        .add_observer(start_fresh);
}

/// Every device a player might use. A [`SystemParam`] groups system parameters that belong
/// together, so systems can share them. They're `Option`s because headless tests lack some.
#[derive(SystemParam)]
pub struct Devices<'w, 's> {
    party: Option<Res<'w, Party>>,
    windows: Query<'w, 's, &'static Window, With<PrimaryWindow>>,
    mouse: Option<Res<'w, ButtonInput<MouseButton>>>,
    touches: Option<Res<'w, Touches>>,
    keys: Option<Res<'w, ButtonInput<KeyCode>>>,
    gamepads: Query<'w, 's, (Entity, &'static Gamepad)>,
    cancel: Res<'w, CancelZone>,
    actions: Option<Res<'w, ActionZones>>,
    phase: Option<Res<'w, State<PuttPhase>>>,
    guard: Option<Res<'w, PressGuard>>,
}

impl Devices<'_, '_> {
    /// The device whose turn it is.
    pub fn current(&self) -> Device {
        let connected: Vec<Entity> = self.gamepads.iter().map(|(pad, _)| pad).collect();
        self.party.as_ref().map_or(Device::Any, |party| {
            usable(party.members[party.current].device, &connected)
        })
    }

    /// Whether there's a ball to putt, rather than one to watch.
    fn can_putt(&self) -> bool {
        self.phase
            .as_ref()
            .is_none_or(|phase| *phase.get() == PuttPhase::Aiming)
    }

    /// Whether `at` is on the Cancel button.
    fn on_cancel(&self, at: Vec2) -> bool {
        self.cancel.0.is_some_and(|zone| zone.contains(at))
    }

    /// Whether the mouse, or a finger that isn't dragging, just pressed Cancel.
    fn pressed_cancel(&self, dragging: Option<u64>) -> bool {
        let tapped = self.touches.as_ref().is_some_and(|touches| {
            touches
                .iter_just_pressed()
                .any(|touch| Some(touch.id()) != dragging && self.on_cancel(touch.position()))
        });
        let clicked = self
            .mouse
            .as_ref()
            .is_some_and(|mouse| mouse.just_pressed(MouseButton::Left))
            && self
                .windows
                .iter()
                .next()
                .and_then(Window::cursor_position)
                .is_some_and(|at| self.on_cancel(at));
        tapped || clicked
    }

    /// Whether pressing the putt button counts yet. It's also the button for hopping, so not just
    /// after a ball stopped rolling.
    fn heeds_presses(&self) -> bool {
        self.guard.as_ref().is_none_or(|guard| guard.0 <= 0.0)
    }

    /// Whether the current player just pressed hop, on whatever they play with.
    pub fn pressed_hop(&self) -> bool {
        let on_screen = !matches!(self.current(), Device::Gamepad(_))
            && pressed_in(
                self.hop_zone(),
                self.touches.as_deref(),
                self.mouse.as_deref(),
                &self.windows,
            );
        on_screen
            || self
                .keys()
                .is_some_and(|keys| keys.just_pressed(KeyCode::Space))
            || self
                .pads()
                .any(|pad| pad.just_pressed(GamepadButton::South))
    }

    /// Where the on-screen Hop button is, while it shows.
    fn hop_zone(&self) -> Option<Rect> {
        self.actions.as_ref().and_then(|zones| zones.hop)
    }

    /// Whether `at` is on the Hop button.
    fn on_hop(&self, at: Vec2) -> bool {
        self.hop_zone().is_some_and(|zone| zone.contains(at))
    }

    pub fn any_gamepad(&self) -> bool {
        !self.gamepads.is_empty()
    }

    /// The keyboard, if the current player may use it.
    fn keys(&self) -> Option<&ButtonInput<KeyCode>> {
        let allowed = !matches!(self.current(), Device::Gamepad(_));
        self.keys.as_deref().filter(|_| allowed)
    }

    /// The gamepads the current player may use.
    fn pads(&self) -> impl Iterator<Item = &Gamepad> {
        let device = self.current();
        self.gamepads
            .iter()
            .filter(move |(entity, _)| match device {
                Device::Any => true,
                Device::Gamepad(mine) => mine == *entity,
                Device::KeyboardPointer => false,
            })
            .map(|(_, pad)| pad)
    }

    /// The mouse or finger, if the current player may use it. `finger` is the one being
    /// followed, so a second finger can't take over a drag.
    fn pointer(&self, finger: Option<u64>) -> Pointer {
        let Some(window) = self.windows.iter().next() else {
            return Pointer::Idle;
        };
        if !window.focused || matches!(self.current(), Device::Gamepad(_)) {
            return Pointer::Lost;
        }
        if let Some(touches) = &self.touches {
            if touches.any_just_canceled() {
                return Pointer::Lost;
            }
            if let Some(finger) = finger {
                return if let Some(touch) = touches.get_released(finger) {
                    // Lifted outside the window: called off, as with the mouse.
                    let window = Rect::from_corners(Vec2::ZERO, window.size());
                    if window.contains(touch.position()) {
                        Pointer::Released(touch.position())
                    } else {
                        Pointer::Lost
                    }
                } else if let Some(touch) = touches.get_pressed(finger) {
                    Pointer::Held(touch.position())
                } else {
                    Pointer::Lost
                };
            }
            // A finger on Hop is hopping, not turning the camera.
            if let Some(touch) = touches
                .iter_just_pressed()
                .find(|touch| !self.on_hop(touch.position()))
            {
                return Pointer::Pressed(Some(touch.id()), touch.position());
            }
        }
        let Some(mouse) = &self.mouse else {
            return Pointer::Idle;
        };
        let button = MouseButton::Left;
        if !mouse.pressed(button) && !mouse.just_released(button) {
            return Pointer::Idle;
        }
        // `None` when the cursor is outside the window.
        let Some(cursor) = window.cursor_position() else {
            return Pointer::Lost;
        };
        if mouse.just_pressed(button) && self.on_hop(cursor) {
            Pointer::Idle
        } else if mouse.just_pressed(button) {
            Pointer::Pressed(None, cursor)
        } else if mouse.just_released(button) {
            Pointer::Released(cursor)
        } else {
            Pointer::Held(cursor)
        }
    }
}

/// A new ball: forget the last one's aim.
fn start_fresh(_: On<BallSpawned>, mut aiming: ResMut<Aiming>, mut aim: ResMut<Aim>) {
    *aiming = Aiming::default();
    *aim = Aim::default();
}

/// Reads the current player's device: updates [`Aim`], and sends [`Shoot`] when they putt.
pub fn read_aim(
    time: Res<Time>,
    devices: Devices,
    ball: Res<BallOnScreen>,
    mut aiming: ResMut<Aiming>,
    mut aim: ResMut<Aim>,
    mut cameras: Query<&mut PlayerCamera>,
    mut commands: Commands,
) {
    let Some(mut camera) = cameras.iter_mut().next() else {
        return;
    };
    if devices.pressed_cancel(aiming.drag.and_then(|drag| drag.finger)) {
        *aiming = Aiming::default();
        aim.set_if_neq(Aim(None));
        return;
    }
    let height = devices.windows.iter().next().map_or(720.0, Window::height);
    let mut shoot = None;

    // Mouse or finger.
    let mut dragged = None;
    let pull = |drag: Drag, at: Vec2, yaw: f32| {
        (drag.kind == DragKind::Shot && !devices.on_cancel(at))
            .then(|| pulled((at - drag.from) / (height * FULL_DRAG), yaw))
            .flatten()
    };
    match (
        devices.pointer(aiming.drag.and_then(|drag| drag.finger)),
        aiming.drag,
    ) {
        (Pointer::Pressed(finger, at), _) => {
            let on_ball = devices.can_putt()
                && ball
                    .0
                    .is_some_and(|ball| ball.distance(at) <= grab_radius(height));
            aiming.drag = Some(Drag {
                finger,
                from: at,
                kind: if on_ball {
                    DragKind::Shot
                } else {
                    DragKind::Camera
                },
            });
        }
        (Pointer::Held(at), Some(mut drag)) => {
            dragged = pull(drag, at, camera.yaw);
            if drag.kind == DragKind::Camera {
                camera.yaw += (at.x - drag.from.x) / height * DRAG_TURN;
                drag.from = at;
                aiming.drag = Some(drag);
            }
        }
        (Pointer::Released(at), Some(drag)) => {
            shoot = pull(drag, at, camera.yaw);
            aiming.drag = None;
        }
        (Pointer::Idle | Pointer::Lost, Some(_)) => aiming.drag = None,
        _ => {}
    }

    if !devices.can_putt() {
        aim.set_if_neq(Aim(None));
        return;
    }

    // Gamepad: the stick pulls back, just like a drag. (A stick's y is up, a pull's is back.)
    let mut stick = None;
    for pad in devices.pads() {
        let left = pad.left_stick();
        let back = clamp_tilt(Vec2::new(left.x, -left.y), STICK_DEADZONE);
        if let Some(shot) = pulled(back, camera.yaw) {
            stick = Some(shot);
            if pad.just_pressed(GamepadButton::South) && devices.heeds_presses() {
                shoot = Some(shot);
            }
        }
    }

    // Keyboard.
    if let Some(keys) = devices.keys() {
        let axis = |more, less| keys.pressed(more) as i8 as f32 - keys.pressed(less) as i8 as f32;
        let turn = axis(KeyCode::ArrowLeft, KeyCode::ArrowRight);
        let power = axis(KeyCode::ArrowUp, KeyCode::ArrowDown);
        let putt = keys.just_pressed(KeyCode::Space) && devices.heeds_presses();
        // The first press only shows the arrow: nobody putts without seeing where to.
        if putt && let Some(shot) = aiming.keys {
            shoot = Some(shot);
        } else if putt || turn != 0.0 || power != 0.0 {
            let shot = aiming.keys.get_or_insert(Shot {
                yaw: camera.yaw,
                power: 0.5,
            });
            shot.yaw += turn * KEY_TURN * time.delta_secs();
            shot.power = (shot.power + power * KEY_POWER * time.delta_secs()).clamp(0.0, 1.0);
        }
    }

    if let Some(shot) = shoot {
        *aiming = Aiming::default();
        aim.set_if_neq(Aim(None));
        commands.trigger(Shoot(shot));
    } else {
        aim.set_if_neq(Aim(dragged.or(stick).or(aiming.keys)));
    }
}

/// Q/E and the right stick turn the camera.
pub fn turn_camera(time: Res<Time>, devices: Devices, mut cameras: Query<&mut PlayerCamera>) {
    let mut turn = 0.0;
    if let Some(keys) = devices.keys() {
        turn += keys.pressed(KeyCode::KeyQ) as i8 as f32 - keys.pressed(KeyCode::KeyE) as i8 as f32;
    }
    for pad in devices.pads() {
        turn -= clamp_tilt(Vec2::new(pad.right_stick().x, 0.0), STICK_DEADZONE).x;
    }
    if turn != 0.0 {
        for mut camera in &mut cameras {
            camera.yaw += turn.clamp(-1.0, 1.0) * CAMERA_TURN * time.delta_secs();
        }
    }
}

/// Finds the current player's ball on screen, for drags to start on.
pub fn locate_ball(
    party: Option<Res<Party>>,
    balls: Query<(&PuttBall, &GlobalTransform)>,
    cameras: Query<(&Camera, &GlobalTransform), With<PlayerCamera>>,
    mut on_screen: ResMut<BallOnScreen>,
) {
    let current = party.map(|party| party.current);
    on_screen.0 = balls
        .iter()
        .find(|(ball, _)| Some(ball.member) == current)
        .zip(cameras.iter().next())
        .and_then(|((_, ball), (camera, view))| {
            camera.world_to_viewport(view, ball.translation()).ok()
        });
}

/// The arrow's root. It stays at the origin; its pieces are placed in the world.
#[derive(Component)]
pub struct Arrow;

/// One straight piece of the arrow's shaft, counted from the ball.
#[derive(Component)]
pub struct Shaft(usize);

/// The arrow's tip, at the end of the shaft.
#[derive(Component)]
pub struct Tip;

/// Makes the arrow, hidden, when there's a renderer.
pub fn spawn_arrow(
    mut commands: Commands,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else {
        return;
    };
    let material = materials.add(StandardMaterial {
        // Unlit: the same bright colour in sun and shade.
        unlit: true,
        ..default()
    });
    let piece = meshes.add(Cuboid::new(0.09, 0.02, 1.0));
    let tip = Triangle2d::new(
        Vec2::new(-0.16, 0.0),
        Vec2::new(0.16, 0.0),
        Vec2::new(0.0, 0.3),
    );
    commands
        .spawn((
            Name::new("Aim arrow"),
            Arrow,
            DespawnOnExit(crate::state::MiniGame::Putt),
            Transform::default(),
            Visibility::Hidden,
        ))
        .with_children(|arrow| {
            for i in 0..SEGMENTS {
                arrow.spawn((
                    Shaft(i),
                    Mesh3d(piece.clone()),
                    MeshMaterial3d(material.clone()),
                    Transform::default(),
                ));
            }
            arrow.spawn((
                Tip,
                Mesh3d(meshes.add(Extrusion::new(tip, 0.02))),
                MeshMaterial3d(material),
                Transform::default(),
            ));
        });
}

/// The arrow's path: [`SEGMENTS`] + 1 points from `start`, `length` long in the direction of
/// `yaw`, lying on the ground. `ground` finds the ground's height near a point.
fn drape(start: Vec3, yaw: f32, length: f32, ground: impl Fn(Vec3) -> Option<f32>) -> Vec<Vec3> {
    let along = Quat::from_rotation_y(yaw) * Vec3::NEG_Z * length;
    let mut height = start.y;
    (0..=SEGMENTS)
        .map(|i| {
            let at = (start + along * (i as f32 / SEGMENTS as f32)).with_y(height);
            height = ground(at)
                .filter(|ground| (ground - height).abs() <= MAX_STEP)
                .unwrap_or(height);
            at.with_y(height)
        })
        .collect()
}

/// Shows the aim: the arrow points where the ball will go, longer and redder with power.
///
/// `If` skips the system when its parameter isn't available: headless tests have no physics.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn draw_arrow(
    aim: Res<Aim>,
    party: Option<Res<Party>>,
    balls: Query<(&PuttBall, &Transform), (Without<Shaft>, Without<Tip>)>,
    mut arrows: Query<&mut Visibility, With<Arrow>>,
    mut shafts: Query<(&Shaft, &mut Transform, &MeshMaterial3d<StandardMaterial>), Without<Tip>>,
    mut tips: Query<&mut Transform, With<Tip>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
    not_ground: Query<(), Or<(With<PuttBall>, With<Sensor>)>>,
    space: If<SpatialQuery>,
) {
    let (Ok(mut visibility), Some(mut materials)) = (arrows.single_mut(), materials) else {
        return;
    };
    let current = party.map(|party| party.current);
    let ball = balls.iter().find(|(b, _)| Some(b.member) == current);
    let (Some(shot), Some((_, ball))) = (aim.0, ball) else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    visibility.set_if_neq(Visibility::Inherited);

    // Cast a ray down from just above each point. Inside a wall it hits at once, which reads as
    // a step too high to follow.
    let ground = |at: Vec3| {
        let from = at + Vec3::Y * (MAX_STEP + 0.1);
        space
            .cast_ray_predicate(
                from,
                Dir3::NEG_Y,
                2.0 * MAX_STEP + 0.2,
                true,
                &SpatialQueryFilter::default(),
                &|entity| !not_ground.contains(entity),
            )
            .map(|hit| from.y - hit.distance)
    };
    // The shaft starts just outside the ball.
    let forward = Quat::from_rotation_y(shot.yaw) * Vec3::NEG_Z;
    let start = ball.translation - Vec3::Y * BALL_RADIUS + forward * 0.35;
    let path = drape(start, shot.yaw, 0.3 + 2.2 * shot.power, ground);
    let lift = Vec3::Y * HOVER;
    for (&Shaft(i), mut piece, material) in &mut shafts {
        let (a, b) = (path[i] + lift, path[i + 1] + lift);
        *piece = Transform::from_translation(a.midpoint(b))
            .looking_at(b, Vec3::Y)
            .with_scale(Vec3::new(1.0, 1.0, a.distance(b)));
        if let Some(mut material) = materials.get_mut(&material.0) {
            material.base_color =
                Color::srgb(1.0, 0.95, 0.3).mix(&Color::srgb(1.0, 0.25, 0.15), shot.power);
        }
    }
    let (before, end) = (path[SEGMENTS - 1] + lift, path[SEGMENTS] + lift);
    for mut tip in &mut tips {
        *tip = Transform::from_translation(end).looking_at(end + (end - before), Vec3::Y);
        // The triangle points up (+Y); lay it down so it points along -Z.
        tip.rotate_local_x(-std::f32::consts::FRAC_PI_2);
    }
}

#[cfg(test)]
mod tests {
    use bevy::{input::touch::TouchPhase, time::TimeUpdateStrategy};

    use super::*;
    use crate::party::Member;

    const BALL: Vec2 = Vec2::new(640.0, 400.0);

    #[derive(Resource, Default)]
    struct Shots(Vec<Shot>);

    /// Someone on `device` aiming at a ball in the middle of a 1280x720 window, camera yaw 0.
    fn app(device: Device) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(100),
            ))
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Touches>()
            .add_message::<bevy::input::touch::TouchInput>()
            .add_systems(PreUpdate, bevy::input::touch::touch_screen_input_system)
            .init_resource::<Shots>()
            .insert_resource(Party {
                members: vec![Member {
                    profile: "Sam".into(),
                    device,
                }],
                current: 0,
                order: crate::party::TurnOrder::OneAtATime,
            })
            .add_observer(|shoot: On<Shoot>, mut shots: ResMut<Shots>| shots.0.push(shoot.0));
        build(&mut app);
        app.insert_resource(BallOnScreen(Some(BALL)))
            .add_systems(Update, (turn_camera, read_aim).chain());
        app.world_mut().spawn((
            Window {
                resolution: (1280, 720).into(),
                ..default()
            },
            PrimaryWindow,
        ));
        app.world_mut().spawn(PlayerCamera {
            player: Entity::PLACEHOLDER,
            yaw: 0.0,
            distance: 5.0,
            height: 3.0,
            focus: Vec3::ZERO,
            shown_tilt: Vec2::ZERO,
        });
        // The first update has no time in it.
        app.update();
        app
    }

    fn cursor(app: &mut App, at: Option<Vec2>) {
        let mut windows = app.world_mut().query::<&mut Window>();
        let mut window = windows.single_mut(app.world_mut()).unwrap();
        window.set_cursor_position(at);
    }

    fn mouse(app: &mut App, act: impl Fn(&mut ButtonInput<MouseButton>)) {
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.clear();
        act(&mut mouse);
        app.update();
    }

    /// Presses at `from` and drags to `to`, still holding.
    fn drag(app: &mut App, from: Vec2, to: Vec2) {
        cursor(app, Some(from));
        mouse(app, |mouse| mouse.press(MouseButton::Left));
        cursor(app, Some(to));
        mouse(app, |_| {});
    }

    fn let_go(app: &mut App) {
        mouse(app, |mouse| mouse.release(MouseButton::Left));
        mouse(app, |_| {});
    }

    fn shots(app: &App) -> &[Shot] {
        &app.world().resource::<Shots>().0
    }

    fn yaw(app: &mut App) -> f32 {
        let mut cameras = app.world_mut().query::<&PlayerCamera>();
        cameras.single(app.world()).unwrap().yaw
    }

    #[test]
    fn dragging_back_from_the_ball_shoots() {
        let mut app = app(Device::KeyboardPointer);
        // Half of a full pull: 0.5 * 0.35 * 720 = 126 pixels.
        drag(&mut app, BALL, BALL + Vec2::new(0.0, 126.0));
        let aimed = app.world().resource::<Aim>().0.expect("an arrow to show");
        assert!((aimed.power - 0.5).abs() < 1e-4 && aimed.yaw.abs() < 1e-4);
        assert!(shots(&app).is_empty());
        let_go(&mut app);
        assert_eq!(shots(&app), [aimed]);
        assert_eq!(app.world().resource::<Aim>().0, None);
        assert_eq!(yaw(&mut app), 0.0, "aiming doesn't turn the camera");
    }

    #[test]
    fn dragging_elsewhere_turns_the_camera() {
        let mut app = app(Device::Any);
        let from = BALL + Vec2::new(300.0, 0.0);
        drag(&mut app, from, from + Vec2::new(72.0, 0.0));
        let_go(&mut app);
        assert!(shots(&app).is_empty());
        assert!((yaw(&mut app) - 0.1 * DRAG_TURN).abs() < 1e-4);
    }

    #[test]
    fn a_drag_can_be_called_off() {
        let back = BALL + Vec2::new(0.0, 126.0);
        // Back onto the ball.
        let mut one = app(Device::Any);
        drag(&mut one, BALL, back);
        cursor(&mut one, Some(BALL));
        let_go(&mut one);
        assert!(shots(&one).is_empty());
        // Out of the window.
        let mut two = app(Device::Any);
        drag(&mut two, BALL, back);
        cursor(&mut two, None);
        let_go(&mut two);
        assert!(shots(&two).is_empty());
        // Another window in front; coming back doesn't bring the drag back.
        let mut three = app(Device::Any);
        drag(&mut three, BALL, back);
        for focused in [false, true] {
            let mut windows = three.world_mut().query::<&mut Window>();
            windows.single_mut(three.world_mut()).unwrap().focused = focused;
            mouse(&mut three, |_| {});
        }
        let_go(&mut three);
        assert!(shots(&three).is_empty());
    }

    #[test]
    fn dragging_turns_the_camera_while_the_ball_rolls() {
        let mut app = app(Device::KeyboardPointer);
        app.insert_resource(State::new(PuttPhase::Rolling));
        // Even from the ball: there's nothing to aim.
        drag(&mut app, BALL, BALL + Vec2::new(72.0, 0.0));
        assert_eq!(app.world().resource::<Aim>().0, None);
        let_go(&mut app);
        assert!((yaw(&mut app) - 0.1 * DRAG_TURN).abs() < 1e-4);
        key(&mut app, KeyCode::Space);
        key(&mut app, KeyCode::Space);
        assert!(shots(&app).is_empty());
        assert_eq!(app.world().resource::<Aim>().0, None);
    }

    const CANCEL: Vec2 = Vec2::new(60.0, 360.0);

    /// Shows the Cancel button, as the HUD does during a swing.
    fn show_cancel(app: &mut App) {
        let zone = Rect::from_center_size(CANCEL, Vec2::new(100.0, 60.0));
        app.insert_resource(CancelZone(Some(zone)));
    }

    #[test]
    fn letting_go_on_cancel_calls_the_shot_off() {
        let mut app = app(Device::KeyboardPointer);
        drag(&mut app, BALL, BALL + Vec2::new(0.0, 126.0));
        assert!(app.world().resource::<Aiming>().can_cancel());
        show_cancel(&mut app);
        cursor(&mut app, Some(CANCEL));
        mouse(&mut app, |_| {});
        assert_eq!(
            app.world().resource::<Aim>().0,
            None,
            "no arrow over Cancel"
        );
        assert!(
            app.world().resource::<Aiming>().can_cancel(),
            "still dragging"
        );
        let_go(&mut app);
        assert!(shots(&app).is_empty());
        assert!(!app.world().resource::<Aiming>().can_cancel());
    }

    #[test]
    fn a_second_finger_on_cancel_calls_the_shot_off() {
        let mut app = app(Device::KeyboardPointer);
        let back = BALL + Vec2::new(0.0, 126.0);
        touch(&mut app, TouchPhase::Started, BALL);
        touch(&mut app, TouchPhase::Moved, back);
        show_cancel(&mut app);
        finger(&mut app, 8, TouchPhase::Started, CANCEL);
        finger(&mut app, 8, TouchPhase::Ended, CANCEL);
        touch(&mut app, TouchPhase::Ended, back);
        app.update();
        assert!(shots(&app).is_empty());
    }

    const HOP: Vec2 = Vec2::new(1150.0, 600.0);

    /// Watching a ball roll, with the Hop button on the screen.
    fn rolling() -> App {
        let mut app = app(Device::KeyboardPointer);
        app.insert_resource(State::new(PuttPhase::Rolling));
        app.insert_resource(ActionZones {
            hop: Some(Rect::from_center_size(HOP, Vec2::splat(100.0))),
            spend: None,
        });
        app
    }

    fn pressed_hop(app: &mut App) -> bool {
        app.world_mut()
            .run_system_cached(|devices: Devices| devices.pressed_hop())
            .unwrap()
    }

    #[test]
    fn a_finger_on_hop_doesnt_turn_the_camera() {
        let mut app = rolling();
        touch(&mut app, TouchPhase::Started, HOP);
        assert!(pressed_hop(&mut app));
        touch(&mut app, TouchPhase::Moved, HOP - Vec2::X * 200.0);
        assert!(!pressed_hop(&mut app), "only as it lands");
        assert_eq!(yaw(&mut app), 0.0);
        // Anywhere else, it does turn.
        touch(&mut app, TouchPhase::Ended, HOP);
        touch(&mut app, TouchPhase::Started, HOP - Vec2::X * 300.0);
        touch(&mut app, TouchPhase::Moved, HOP - Vec2::X * 500.0);
        assert_ne!(yaw(&mut app), 0.0);
    }

    #[test]
    fn hop_works_during_a_camera_drag() {
        let mut app = rolling();
        let from = Vec2::new(300.0, 300.0);
        touch(&mut app, TouchPhase::Started, from);
        touch(&mut app, TouchPhase::Moved, from + Vec2::X * 50.0);
        let before = yaw(&mut app);
        finger(&mut app, 8, TouchPhase::Started, HOP);
        assert!(pressed_hop(&mut app));
        assert_eq!(yaw(&mut app), before, "no jump");
        touch(&mut app, TouchPhase::Moved, from + Vec2::X * 100.0);
        assert!(yaw(&mut app) > before, "still turning");
    }

    #[test]
    fn cancel_clears_a_keyboard_aim() {
        let mut app = app(Device::KeyboardPointer);
        key(&mut app, KeyCode::Space);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        assert!(app.world().resource::<Aiming>().can_cancel());
        show_cancel(&mut app);
        drag(&mut app, CANCEL, CANCEL);
        let_go(&mut app);
        assert_eq!(app.world().resource::<Aim>().0, None);
        assert_eq!(yaw(&mut app), 0.0);
    }

    #[test]
    fn small_screens_leave_room_to_turn_the_camera() {
        assert_eq!(grab_radius(720.0), 80.0);
        assert!((44.0..50.0).contains(&grab_radius(390.0)));
        assert_eq!(grab_radius(200.0), 44.0, "never smaller than a fingertip");
    }

    #[test]
    fn the_arrow_lies_on_the_ground() {
        // Flat, then a hill rising 1 in 3 from z = -1, up to 0.5 m high.
        let hill = |at: Vec3| Some(((-at.z - 1.0) / 3.0).clamp(0.0, 0.5));
        let path = drape(Vec3::ZERO, 0.0, 2.4, hill);
        assert_eq!(path.len(), SEGMENTS + 1);
        for at in &path {
            assert!((at.y - hill(*at).unwrap()).abs() < 1e-4, "{at}");
        }
        assert!((path[SEGMENTS].z + 2.4).abs() < 1e-4);
        // A wall doesn't lift it, and neither a cup nor the edge drops it.
        for height in [Some(0.5), Some(-0.7), None] {
            let path = drape(Vec3::ZERO, 0.0, 2.4, |at| {
                if at.z < -1.0 { height } else { Some(0.0) }
            });
            assert!(path.iter().all(|at| at.y == 0.0), "{height:?} {path:?}");
        }
    }

    fn touch(app: &mut App, phase: TouchPhase, position: Vec2) {
        finger(app, 7, phase, position);
    }

    fn finger(app: &mut App, id: u64, phase: TouchPhase, position: Vec2) {
        app.world_mut()
            .write_message(bevy::input::touch::TouchInput {
                phase,
                position,
                window: Entity::PLACEHOLDER,
                force: None,
                id,
            });
        app.update();
    }

    #[test]
    fn a_finger_shoots_unless_the_browser_takes_it() {
        for (last, count) in [(TouchPhase::Ended, 1), (TouchPhase::Canceled, 0)] {
            let mut app = app(Device::KeyboardPointer);
            let back = BALL + Vec2::new(0.0, 126.0);
            touch(&mut app, TouchPhase::Started, BALL);
            touch(&mut app, TouchPhase::Moved, back);
            touch(&mut app, last, back);
            app.update();
            assert_eq!(shots(&app).len(), count, "{last:?}");
        }
    }

    #[test]
    fn a_finger_lifted_off_the_window_calls_the_shot_off() {
        let mut app = app(Device::Any);
        let outside = Vec2::new(BALL.x, 725.0);
        touch(&mut app, TouchPhase::Started, BALL);
        touch(&mut app, TouchPhase::Moved, outside);
        touch(&mut app, TouchPhase::Ended, outside);
        app.update();
        assert!(shots(&app).is_empty());
    }

    /// A gamepad with the left stick pulled back.
    fn pad(app: &mut App) -> Entity {
        let mut pad = Gamepad::default();
        pad.analog_mut().set(GamepadAxis::LeftStickY, -1.0);
        app.world_mut().spawn(pad).id()
    }

    fn press_south(app: &mut App, pad: Entity) {
        let mut entity = app.world_mut().entity_mut(pad);
        let mut gamepad = entity.get_mut::<Gamepad>().unwrap();
        gamepad.digital_mut().clear();
        gamepad.digital_mut().release(GamepadButton::South);
        gamepad.digital_mut().press(GamepadButton::South);
        app.update();
    }

    #[test]
    fn a_gamepad_shoots_with_the_stick_back() {
        let mut app = app(Device::Any);
        let mine = pad(&mut app);
        let other = pad(&mut app);
        app.world_mut().resource_mut::<Party>().members[0].device = Device::Gamepad(mine);
        press_south(&mut app, other);
        assert!(shots(&app).is_empty(), "it isn't their turn");
        press_south(&mut app, mine);
        assert_eq!(shots(&app).len(), 1);
        assert!(shots(&app)[0].yaw.abs() < 1e-4 && shots(&app)[0].power == 1.0);

        app.world_mut()
            .get_mut::<Gamepad>(mine)
            .unwrap()
            .analog_mut()
            .set(GamepadAxis::LeftStickY, 0.0);
        press_south(&mut app, mine);
        assert_eq!(shots(&app).len(), 1, "no pull, no putt");
    }

    fn key(app: &mut App, code: KeyCode) {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        keys.press(code);
        app.update();
    }

    #[test]
    fn the_keyboard_aims_then_shoots() {
        let mut app = app(Device::KeyboardPointer);
        key(&mut app, KeyCode::Space);
        assert!(shots(&app).is_empty(), "the first press shows the arrow");
        assert_eq!(app.world().resource::<Aim>().0.unwrap().power, 0.5);
        key(&mut app, KeyCode::ArrowLeft);
        key(&mut app, KeyCode::ArrowUp);
        key(&mut app, KeyCode::Space);
        let shot = shots(&app)[0];
        assert!((shot.yaw - 0.12).abs() < 1e-4, "{shot:?}");
        assert!((shot.power - 0.55).abs() < 1e-4, "{shot:?}");
    }

    #[test]
    fn an_unplugged_gamepad_hands_over_to_the_keyboard() {
        let mut app = app(Device::Any);
        let mine = pad(&mut app);
        app.world_mut().resource_mut::<Party>().members[0].device = Device::Gamepad(mine);
        key(&mut app, KeyCode::ArrowUp);
        key(&mut app, KeyCode::Space);
        assert!(shots(&app).is_empty(), "the keyboard isn't theirs");
        app.world_mut().despawn(mine);
        key(&mut app, KeyCode::ArrowUp);
        key(&mut app, KeyCode::Space);
        assert_eq!(shots(&app).len(), 1);
    }
}
