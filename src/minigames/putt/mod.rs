//! The putt mini-game: aim, putt, and sink the ball in as few strokes as you can, taking turns.
//!
//! The rules of a round are plain data in [`round`]; this module connects them to the game
//! world. A turn goes through the [`PuttPhase`]s: maybe hand the device over, aim, watch the
//! ball roll, and either aim again, pass the turn on, or see the scorecard.
//!
//! - [`shot`]: the math of a putt.
//! - [`aim`]: reading the player's device, and the arrow.
//! - [`physics`]: rolling to a stop, the cup, leaving the course.
//! - `hopping`: hops during a putt.
//! - [`bumping`]: strokes with everyone's ball on the course.
//! - [`hud`]: everything on screen.
use avian3d::prelude::{Collider, SimpleCollider};
use bevy::{
    ecs::{query::QueryData, system::SystemParam},
    prelude::*,
};
use bevy_trenchbroom::physics::SceneCollidersReady;

use crate::{
    ball::{BALL_RADIUS, Ball, BallColour, BallSpawned, ball_bundle, ball_start},
    camera::{OffCamera, PlayerCamera},
    input::Player,
    level::{
        BallStart, CurrentLevel, Hole, LevelEntry, LevelRoot, LevelSet, LevelSets, despawn_level,
        spawn_level,
    },
    menu::{BackToMenu, PlayLevel, wants_menu},
    minigames::MiniGameKind,
    party::{Party, TurnOrder, must_pass},
    progress::{course_key, level_key},
    save::Save,
    state::MiniGame,
};
use aim::Shoot;
use bumping::{Lie, Pause, is_bumping};
use hud::Announce;
use physics::{OffCourse, PuttBall, Resting, Sunk, launch, surface};
use round::{MAX_STROKES, Next, Round};

pub mod aim;
pub mod bumping;
mod hopping;
pub mod hud;
pub mod physics;
pub mod round;
pub mod shot;

/// How long to look at a ball in the cup before moving on, in seconds.
const ENJOY_SECS: f32 = 1.2;
/// How far behind and above the ball the camera sits: further than when tilting, to see the
/// way ahead.
const CAMERA_DISTANCE: f32 = 5.5;
const CAMERA_HEIGHT: f32 = 3.2;

/// Whether a ball that lay at `from` while its player aimed has been knocked away: moved by more
/// than its own width. (Not how fast it is: a passing sail can jolt it without moving it far.)
pub fn knocked_away(from: Vec3, at: Vec3) -> bool {
    (at - from).xz().length() > 2.0 * BALL_RADIUS
}

/// Where a round of putt is at.
#[derive(SubStates, Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[source(MiniGame = MiniGame::Putt)]
pub enum PuttPhase {
    /// The hole is loading.
    #[default]
    Loading,
    /// Waiting for the next player to take the device they share.
    Handover,
    Aiming,
    Rolling,
    /// The hole is over.
    Scorecard,
}

/// The round being played.
#[derive(Resource, Debug, Clone)]
pub struct PuttRound(pub Round);

/// Present while playing the whole course, rather than practising one hole.
#[derive(Resource, Debug, Clone, Copy)]
pub struct PuttCourse;

/// Play the whole course with the [`Party`] (which must be set up first).
#[derive(Event, Debug, Clone, Copy)]
pub struct StartCourse;

/// From the scorecard: on to the next hole, also when practising.
#[derive(Event, Debug, Clone, Copy)]
pub struct NextHole;

/// From the scorecard: start over, with the same players.
#[derive(Event, Debug, Clone, Copy)]
pub struct PlayAgain;

/// "I've got the controller": ends [`PuttPhase::Handover`].
#[derive(Event, Debug, Clone, Copy)]
pub struct TakeTurn;

/// The hole's start: where balls go, and which way they face.
#[derive(Resource, Debug, Clone, Copy)]
struct Tee {
    position: Vec3,
    yaw: f32,
}

/// Where the cup is: the middle of the [`Hole`].
#[derive(Resource, Debug, Clone, Copy)]
pub struct Cup(pub Vec3);

/// The camera's yaw to look from one place towards another.
pub fn facing(from: Vec3, to: Vec3) -> f32 {
    // Yaw θ looks along (-sin θ, -cos θ).
    let way = to - from;
    (-way.x).atan2(-way.z)
}

/// Where a ball was last hit from, to put it back if it leaves the course.
#[derive(Component, Debug, Clone, Copy)]
struct HitFrom(Vec3);

/// Something pushed this ball after it had come to rest, so its roll isn't a putt.
#[derive(Component, Debug, Clone, Copy)]
struct Pushed {
    /// Where it lay.
    from: Vec3,
}

pub struct PuttPlugin;

impl Plugin for PuttPlugin {
    fn build(&self, app: &mut App) {
        aim::build(app);
        physics::build(app);
        hud::build(app);
        hopping::build(app);
        app.add_sub_state::<PuttPhase>()
            .add_observer(start_course)
            .add_observer(hole_ready)
            .add_observer(take_turn)
            .add_observer(on_shoot)
            .init_resource::<Pause>()
            .add_observer(on_sunk)
            .add_observer(on_off_course)
            .add_observer(next_hole)
            .add_observer(play_again)
            .add_systems(OnEnter(MiniGame::Putt), (start_round, aim::spawn_arrow))
            .add_systems(OnExit(MiniGame::Putt), leave_putt)
            .add_systems(
                OnEnter(PuttPhase::Rolling),
                bumping::begin_stroke.run_if(is_bumping),
            )
            .add_systems(PostUpdate, bumping::make_room.run_if(is_bumping))
            .add_systems(
                Update,
                (
                    frame_camera,
                    aim::turn_camera
                        .run_if(in_state(PuttPhase::Aiming).or_else(in_state(PuttPhase::Rolling))),
                    aim::locate_ball,
                    // Also while the ball rolls: dragging turns the camera then.
                    aim::read_aim.run_if(
                        in_state(PuttPhase::Rolling)
                            .or_else(in_state(PuttPhase::Aiming).and_then(not(phase_is_new))),
                    ),
                    // After reading the devices, which could start a new aim.
                    notice_push.run_if(in_state(PuttPhase::Aiming)),
                    aim::draw_arrow,
                    watch_ball
                        .run_if(in_state(PuttPhase::Rolling))
                        .run_if(not(is_bumping)),
                    (
                        bumping::note_lies.run_if(not(in_state(PuttPhase::Rolling))),
                        bumping::note_putt_over.run_if(in_state(PuttPhase::Rolling)),
                        bumping::skip_finished.run_if(
                            in_state(PuttPhase::Aiming).or_else(in_state(PuttPhase::Handover)),
                        ),
                        bumping::tick_pause,
                        bumping::watch_balls.run_if(in_state(PuttPhase::Rolling)),
                    )
                        .chain()
                        .run_if(is_bumping),
                    quit,
                )
                    .chain()
                    .run_if(in_state(MiniGame::Putt)),
            );
    }
}

/// Whether the phase changed this very frame. The press that ended the last phase (such as
/// Space on "Ready") is still "just pressed" then, and mustn't count as a putt too.
fn phase_is_new(phase: Res<State<PuttPhase>>) -> bool {
    phase.is_changed()
}

/// The level being played, looked up in its set.
#[derive(SystemParam)]
struct Levels<'w> {
    current: Option<Res<'w, CurrentLevel>>,
    sets: Option<Res<'w, LevelSets>>,
    set_assets: Option<Res<'w, Assets<LevelSet>>>,
}

impl Levels<'_> {
    /// Every hole of the course.
    fn holes(&self) -> &[LevelEntry] {
        self.sets
            .as_ref()
            .and_then(|sets| sets.0.get(&MiniGameKind::Putt))
            .and_then(|handle| self.set_assets.as_ref()?.get(handle))
            .map_or(&[], |set| &set.levels)
    }

    fn entry(&self) -> Option<&LevelEntry> {
        self.holes().get(self.current.as_ref()?.index)
    }

    /// Whether the set has a hole after this one.
    fn has_next(&self) -> bool {
        self.current
            .as_ref()
            .is_some_and(|current| current.index + 1 < self.holes().len())
    }
}

/// What the rules need to know about a ball. (Deriving [`QueryData`] gives a query's parts
/// names, which reads better than a long tuple.)
#[derive(QueryData)]
struct BallParts {
    entity: Entity,
    ball: &'static PuttBall,
    at: &'static Transform,
    hit_from: &'static HitFrom,
    pushed: Option<&'static Pushed>,
    /// Only while [`bumping`].
    lie: Option<&'static Lie>,
    resting: &'static Resting,
}

/// Everything moving a round along needs, so the systems and observers below stay short.
#[derive(SystemParam)]
struct Flow<'w, 's> {
    commands: Commands<'w, 's>,
    round: Option<ResMut<'w, PuttRound>>,
    party: Option<ResMut<'w, Party>>,
    course: Option<Res<'w, PuttCourse>>,
    tee: Option<Res<'w, Tee>>,
    cup: Option<Res<'w, Cup>>,
    pause: ResMut<'w, Pause>,
    levels: Levels<'w>,
    save: Option<ResMut<'w, Save>>,
    players: Query<'w, 's, (Entity, &'static Player)>,
    balls: Query<'w, 's, BallParts>,
    cameras: Query<'w, 's, &'static PlayerCamera>,
    gamepads: Query<'w, 's, Entity, With<Gamepad>>,
    next_phase: ResMut<'w, NextState<PuttPhase>>,
}

impl Flow<'_, '_> {
    /// Starts `member`'s turn. `previous` is who played last on this hole.
    fn start_turn(&mut self, previous: Option<usize>, member: usize, tee: Tee) {
        let bumping = self.bumping();
        let (Some(round), Some(party)) = (&self.round, &mut self.party) else {
            return;
        };
        party.current = member;
        let gamepads: Vec<Entity> = self.gamepads.iter().collect();
        let pass = must_pass(party, previous, member, &gamepads);
        if !pass && party.members.len() > 1 {
            let name = &party.members[member].profile;
            self.commands.trigger(Announce(format!("{name}'s turn")));
        }
        for ball in &self.balls {
            if round.0.finished(ball.ball.member) {
                self.commands.entity(ball.entity).despawn();
            }
        }
        if bumping {
            self.take_up_ball(member, tee);
        } else {
            self.place_ball(member, tee.position, tee.position, Some(tee.yaw));
        }
        self.next_phase.set(if pass {
            PuttPhase::Handover
        } else {
            PuttPhase::Aiming
        });
    }

    /// The ball of `member`, if it's on the course.
    fn ball_of(&self, member: usize) -> Option<BallPartsItem<'_, '_>> {
        self.balls.iter().find(|ball| ball.ball.member == member)
    }

    /// Puts a fresh, still ball for `member` at `position`, instead of any they had. `hit_from`
    /// is where it goes if it's lost before the next putt. The camera turns to it, looking along
    /// the yaw `view`; with `None` it stays on another player's ball.
    fn place_ball(
        &mut self,
        member: usize,
        position: Vec3,
        hit_from: Vec3,
        view: Option<f32>,
    ) -> Option<Entity> {
        if let Some(old) = self.ball_of(member) {
            let old = old.entity;
            self.commands.entity(old).despawn();
        }
        // There's one screen and one camera, so every ball belongs to player 0 as far as the
        // camera is concerned; `PuttBall` says whose it is in the round.
        let (player, _) = self.players.iter().find(|(_, player)| player.index == 0)?;
        let ball = self
            .commands
            .spawn((
                Name::new("Putt ball"),
                Ball { player },
                PuttBall { member },
                BallColour(member),
                HitFrom(hit_from),
                ball_bundle(BALL_RADIUS),
                Transform::from_translation(position),
            ))
            .insert(surface())
            .id();
        match view {
            Some(yaw) => self.commands.trigger(BallSpawned { ball, player, yaw }),
            None => {
                self.commands.entity(ball).insert(OffCamera);
            }
        }
        Some(ball)
    }

    /// Which way the camera looks now.
    fn yaw(&self) -> f32 {
        self.cameras.iter().next().map_or(0.0, |camera| camera.yaw)
    }

    /// Puts `member`'s ball back where it was hit from, looking the same way.
    fn return_ball(&mut self, member: usize) {
        let from = self.ball_of(member).map(|ball| ball.hit_from.0);
        if let Some(from) = from {
            self.place_ball(member, from, from, Some(self.yaw()));
        }
    }

    /// Puts `member`'s ball down at `position`, looking the same way, to putt again.
    fn put_back(&mut self, member: usize, position: Vec3, hit_from: Vec3) {
        self.place_ball(member, position, hit_from, Some(self.yaw()));
        self.next_phase.set(PuttPhase::Aiming);
    }

    /// `member`'s ball is done moving: they putt again, or the next player does, or the hole
    /// is over. `put_back` returns the ball to where it was hit from first, if it stays.
    fn settle(&mut self, member: usize, put_back: bool) {
        let Some(round) = &mut self.round else { return };
        // A sunk ball was recorded when it dropped in.
        let recorded = round.0.finished(member);
        let next = round.0.settle(member, &[]);
        if !recorded && next != Next::SamePlayer {
            self.record(member);
        }
        // Not when it's the next player's turn: `start_turn` clears finished players' balls, but
        // can't see one spawned by a command that hasn't run yet.
        if put_back && !matches!(next, Next::Player(_)) {
            self.return_ball(member);
        }
        match next {
            Next::SamePlayer => self.next_phase.set(PuttPhase::Aiming),
            Next::Player(next) => {
                if let Some(tee) = self.tee.as_deref().copied() {
                    self.start_turn(Some(member), next, tee);
                }
            }
            Next::HoleOver => self.next_phase.set(PuttPhase::Scorecard),
        }
    }

    /// Saves what's decided once `member` has finished the hole. Call it once for each.
    fn record(&mut self, member: usize) {
        self.record_hole(member);
        if self.round.as_ref().is_some_and(|round| round.0.over()) {
            self.record_course();
        }
    }

    /// Saves how `member` did on this hole.
    fn record_hole(&mut self, member: usize) {
        let (Some(round), Some(party), Some(save), Some(entry)) = (
            &self.round,
            &self.party,
            &mut self.save,
            self.levels.entry(),
        ) else {
            return;
        };
        let profile = &party.members[member].profile;
        let hole = round.0.hole();
        if let Some(score) = round.0.score(member, hole)
            && save.0.profiles.contains(profile)
        {
            save.0.record_hole(
                &level_key(MiniGameKind::Putt, &entry.file),
                profile,
                round.0.par(hole),
                score.strokes,
                score.sunk,
            );
        }
    }

    /// Saves everyone's total, if this is the whole course.
    fn record_course(&mut self) {
        let (Some(round), Some(party), Some(save), Some(_)) =
            (&self.round, &self.party, &mut self.save, &self.course)
        else {
            return;
        };
        let files: Vec<&str> = self
            .levels
            .holes()
            .iter()
            .map(|entry| entry.file.as_str())
            .collect();
        let key = course_key(&files);
        for (member, who) in party.members.iter().enumerate() {
            if save.0.profiles.contains(&who.profile) {
                save.0
                    .record_course(&key, &who.profile, round.0.total(member));
            }
        }
    }
}

fn start_course(_: On<StartCourse>, mut commands: Commands) {
    commands.insert_resource(PuttCourse);
    commands.trigger(PlayLevel(CurrentLevel {
        mini_game: MiniGameKind::Putt,
        index: 0,
    }));
}

/// The pars of the holes this round plays: all of them, or just the one being practised.
fn pars(levels: &Levels, whole_course: bool) -> Vec<u32> {
    let par = |entry: &LevelEntry| entry.par();
    if whole_course {
        levels.holes().iter().filter_map(par).collect()
    } else {
        levels.entry().and_then(par).into_iter().collect()
    }
}

/// On entering putt: a new round for the party, or for the active profile alone when
/// practising.
fn start_round(
    levels: Levels,
    course: Option<Res<PuttCourse>>,
    party: Option<Res<Party>>,
    save: Res<Save>,
    mut commands: Commands,
) {
    let pars = pars(&levels, course.is_some());
    if pars.is_empty() {
        error!("There's no putt hole to play");
        commands.trigger(BackToMenu);
        return;
    }
    let (players, order) = match party.filter(|_| course.is_some()) {
        Some(party) => (party.members.len(), party.order),
        None => {
            let me = save.0.active_profile.clone();
            commands.insert_resource(Party::solo(me.unwrap_or_else(|| "Player".into())));
            (1, TurnOrder::OneAtATime)
        }
    };
    commands.insert_resource(PuttRound(Round::new(players, pars).in_order(order)));
}

/// The hole's colliders are ready: note where its start is, put the flag up, and tee off.
#[allow(clippy::too_many_arguments)]
fn hole_ready(
    ready: On<SceneCollidersReady>,
    level_roots: Query<(), With<LevelRoot>>,
    children: Query<&Children>,
    starts: Query<&GlobalTransform, With<BallStart>>,
    holes: Query<(&Collider, &GlobalTransform), With<Hole>>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
    mut flow: Flow,
) {
    let root = ready.scene_root_entity;
    let is_putt = flow
        .levels
        .current
        .as_ref()
        .is_some_and(|current| current.mini_game == MiniGameKind::Putt);
    if !is_putt || !level_roots.contains(root) {
        return;
    }
    let Some((position, yaw)) = ball_start(root, &children, &starts) else {
        error!("The hole has no ball_start");
        return;
    };
    let tee = Tee { position, yaw };
    flow.commands.insert_resource(tee);
    let first = flow
        .round
        .as_ref()
        .and_then(|round| round.0.next_player(&vec![0.0; round.0.players()]));
    if let Some(first) = first {
        flow.start_turn(None, first, tee);
    }

    let Some((collider, transform)) = children
        .iter_descendants(root)
        .find_map(|entity| holes.get(entity).ok())
    else {
        error!("The hole has no cup");
        return;
    };
    let (_, rotation, translation) = transform.to_scale_rotation_translation();
    let foot = collider.aabb(translation, rotation, 0.0).center();
    flow.commands.insert_resource(Cup(foot));
    if let (Some(mut meshes), Some(mut materials)) = (meshes, materials) {
        // A child of the level, so it goes away with it. It has no collider: balls roll
        // straight through the pole.
        flow.commands
            .entity(root)
            .with_child(flag(foot, &mut meshes, &mut materials));
    }
}

/// A flag standing in the cup, to see it from afar.
fn flag(
    foot: Vec3,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) -> impl Bundle {
    let height = 1.9;
    let pennant = Triangle2d::new(
        Vec2::new(0.0, 0.0),
        Vec2::new(0.55, 0.17),
        Vec2::new(0.0, 0.34),
    );
    (
        Name::new("Flag"),
        Transform::from_translation(foot),
        Visibility::default(),
        children![
            (
                Mesh3d(meshes.add(Cylinder::new(0.02, height))),
                MeshMaterial3d(materials.add(Color::srgb(0.95, 0.95, 0.9))),
                Transform::from_xyz(0.0, height / 2.0, 0.0),
            ),
            (
                Mesh3d(meshes.add(Extrusion::new(pennant, 0.02))),
                MeshMaterial3d(materials.add(Color::srgb(1.0, 0.45, 0.1))),
                Transform::from_xyz(0.0, height - 0.36, 0.0),
            ),
        ],
    )
}

fn take_turn(
    _: On<TakeTurn>,
    phase: Option<Res<State<PuttPhase>>>,
    mut next: ResMut<NextState<PuttPhase>>,
) {
    if phase.is_some_and(|phase| *phase.get() == PuttPhase::Handover) {
        next.set(PuttPhase::Aiming);
    }
}

fn on_shoot(shoot: On<Shoot>, phase: Option<Res<State<PuttPhase>>>, mut flow: Flow) {
    if phase.is_none_or(|phase| *phase.get() != PuttPhase::Aiming) {
        return;
    }
    let (Some(round), Some(party)) = (&mut flow.round, &flow.party) else {
        return;
    };
    let member = party.current;
    let Some(ball) = flow.balls.iter().find(|ball| ball.ball.member == member) else {
        return;
    };
    let entity = ball.entity;
    round.0.shoot(member);
    flow.commands.entity(entity).insert((
        HitFrom(ball.at.translation),
        Resting::default(),
        launch(shoot.0),
    ));
    flow.commands.entity(entity).remove::<Pushed>();
    flow.next_phase.set(PuttPhase::Rolling);
}

/// While they aim, a sail may still knock their ball away. The aim is off then, and
/// [`watch_ball`] waits for the ball to stop again. It costs nothing.
///
/// Little nudges don't count: the arrow follows the ball, and in front of the windmill there'd be
/// no time to aim between one sail and the next.
#[allow(clippy::too_many_arguments)]
fn notice_push(
    phase: Res<State<PuttPhase>>,
    mut lie: Local<Option<(Entity, Vec3)>>,
    party: Option<Res<Party>>,
    mut balls: Query<(Entity, &PuttBall, &Transform, &mut Resting)>,
    mut aiming: ResMut<aim::Aiming>,
    mut aim: ResMut<aim::Aim>,
    mut next_phase: ResMut<NextState<PuttPhase>>,
    mut commands: Commands,
) {
    let Some(party) = party else { return };
    // They've just putted, or it has sunk: it's meant to move.
    if !matches!(*next_phase, NextState::Unchanged) {
        return;
    }
    for (entity, ball, at, mut resting) in &mut balls {
        if ball.member != party.current {
            continue;
        }
        // Where it lay when they started aiming.
        let from = match *lie {
            Some((lying, from)) if lying == entity && !phase.is_changed() => from,
            _ => at.translation,
        };
        *lie = Some((entity, from));
        if !knocked_away(from, at.translation) {
            continue;
        }
        *resting = Resting::default();
        *aiming = default();
        *aim = default();
        commands.entity(entity).insert(Pushed { from });
        commands.trigger(Announce("Your ball was pushed".into()));
        next_phase.set(PuttPhase::Rolling);
    }
}

/// The ball dropped in. [`watch_ball`] moves on after a moment.
fn on_sunk(sunk: On<Sunk>, phase: Option<Res<State<PuttPhase>>>, mut flow: Flow) {
    let bumping = flow.bumping();
    let knocked_in = bumping && !flow.is_current(sunk.member);
    let Some(round) = &mut flow.round else { return };
    if round.0.finished(sunk.member) {
        return;
    }
    round.0.sink(sunk.member);
    if knocked_in {
        flow.knocked_in(sunk.member);
        return;
    }
    let (strokes, par) = (round.0.strokes(sunk.member), round.0.par(round.0.hole()));
    let cheer = match strokes {
        1 => "Hole in one!",
        strokes if strokes < par => "Under par!",
        strokes if strokes == par => "Par!",
        _ => "In the hole!",
    };
    flow.commands.trigger(Announce(cheer.into()));
    // Now, not after the pause: they may quit during it.
    flow.record(sunk.member);
    if bumping {
        flow.pause.0 = ENJOY_SECS;
    }
    // A ball that had come to rest can still drop in; `watch_ball` only watches rolling ones.
    if phase.is_some_and(|phase| *phase.get() == PuttPhase::Aiming) {
        flow.next_phase.set(PuttPhase::Rolling);
    }
}

fn on_off_course(off: On<OffCourse>, phase: Option<Res<State<PuttPhase>>>, mut flow: Flow) {
    let member = off.member;
    if flow.bumping() {
        let rolling = phase.is_some_and(|phase| *phase.get() == PuttPhase::Rolling);
        flow.went_off(member, rolling);
        return;
    }
    let Some(round) = &mut flow.round else { return };
    if round.0.finished(member) {
        return;
    }
    let pushed = flow
        .balls
        .iter()
        .find(|ball| ball.ball.member == member)
        .and_then(|ball| Some((ball.hit_from.0, ball.pushed.copied()?)));
    if let Some((hit_from, Pushed { from })) = pushed {
        // They didn't hit it there. Back to where it lay.
        flow.commands
            .trigger(Announce("Pushed off! No extra stroke".into()));
        flow.put_back(member, from, hit_from);
        return;
    }
    round.0.fell(member);
    let out_of_strokes = round.0.strokes(member) >= MAX_STROKES;
    flow.commands.trigger(Announce(if out_of_strokes {
        out_of_strokes_text()
    } else {
        "Off the course: +1 stroke".into()
    }));
    flow.settle(member, true);
}

fn out_of_strokes_text() -> String {
    format!("That's {MAX_STROKES} strokes: hole over")
}

/// While the current ball rolls: move on once it's in the cup, at rest, or stuck.
fn watch_ball(
    time: Res<Time>,
    resting: Query<(&PuttBall, &Resting)>,
    mut enjoyed: Local<f32>,
    mut flow: Flow,
) {
    let (Some(round), Some(party)) = (&flow.round, &flow.party) else {
        return;
    };
    let member = party.current;
    if round.0.finished(member) {
        *enjoyed += time.delta_secs();
        if *enjoyed >= ENJOY_SECS {
            *enjoyed = 0.0;
            flow.settle(member, false);
        }
        return;
    }
    *enjoyed = 0.0;
    let Some((_, resting)) = resting.iter().find(|(ball, _)| ball.member == member) else {
        return;
    };
    let stuck = resting.jammed();
    if !stuck && !resting.at_rest() {
        return;
    }
    if round.0.strokes(member) >= MAX_STROKES {
        flow.commands.trigger(Announce(out_of_strokes_text()));
    } else if stuck {
        flow.commands
            .trigger(Announce("Stuck! No extra stroke".into()));
    }
    flow.settle(member, stuck);
}

/// Everything needed to swap the hole being played.
#[derive(SystemParam)]
struct Swap<'w, 's> {
    commands: Commands<'w, 's>,
    asset_server: Res<'w, AssetServer>,
    sets: Res<'w, LevelSets>,
    set_assets: Res<'w, Assets<LevelSet>>,
    current: ResMut<'w, CurrentLevel>,
    roots: Query<'w, 's, Entity, With<LevelRoot>>,
    balls: Query<'w, 's, Entity, With<PuttBall>>,
    next_phase: ResMut<'w, NextState<PuttPhase>>,
}

impl Swap<'_, '_> {
    /// Loads hole `index` afresh; the first turn starts when it's ready.
    fn to(&mut self, index: usize) {
        self.current.index = index;
        despawn_level(&mut self.commands, &self.roots);
        for ball in &self.balls {
            self.commands.entity(ball).despawn();
        }
        spawn_level(
            &mut self.commands,
            &self.asset_server,
            &self.sets,
            &self.set_assets,
            *self.current,
        );
        self.next_phase.set(PuttPhase::Loading);
    }
}

fn at_scorecard(phase: &Option<Res<State<PuttPhase>>>) -> bool {
    phase
        .as_ref()
        .is_some_and(|phase| *phase.get() == PuttPhase::Scorecard)
}

fn next_hole(
    _: On<NextHole>,
    phase: Option<Res<State<PuttPhase>>>,
    round: Option<ResMut<PuttRound>>,
    course: Option<Res<PuttCourse>>,
    mut swap: Swap,
) {
    let Some(mut round) = round.filter(|_| at_scorecard(&phase)) else {
        return;
    };
    let next = swap.current.index + 1;
    if course.is_some() {
        if !round.0.next_hole() {
            return;
        }
    } else {
        // Practising: each hole is a round of its own.
        let par = swap.sets.0.get(&MiniGameKind::Putt);
        let par = par.and_then(|set| swap.set_assets.get(set)?.levels.get(next)?.par());
        let Some(par) = par else { return };
        round.0 = Round::new(1, vec![par]);
    }
    swap.to(next);
}

fn play_again(
    _: On<PlayAgain>,
    phase: Option<Res<State<PuttPhase>>>,
    round: Option<ResMut<PuttRound>>,
    course: Option<Res<PuttCourse>>,
    mut swap: Swap,
) {
    let Some(mut round) = round.filter(|_| at_scorecard(&phase)) else {
        return;
    };
    round.0 = round.0.restarted();
    let first = if course.is_some() {
        0
    } else {
        swap.current.index
    };
    swap.to(first);
}

fn frame_camera(mut cameras: Query<&mut PlayerCamera, Added<PlayerCamera>>) {
    for mut camera in &mut cameras {
        camera.distance = CAMERA_DISTANCE;
        camera.height = CAMERA_HEIGHT;
    }
}

/// Esc / Start / Select abandons the round and opens the menu.
fn quit(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    gamepads: Query<&Gamepad>,
    mut commands: Commands,
) {
    if wants_menu(&keys, &gamepads) {
        commands.trigger(BackToMenu);
    }
}

/// Leaving putt: remove the hole, balls, camera, and everything about the round.
fn leave_putt(
    mut commands: Commands,
    roots: Query<Entity, With<LevelRoot>>,
    balls: Query<Entity, With<Ball>>,
    cameras: Query<Entity, With<PlayerCamera>>,
) {
    despawn_level(&mut commands, &roots);
    for entity in balls.iter().chain(&cameras) {
        commands.entity(entity).despawn();
    }
    commands.remove_resource::<PuttRound>();
    commands.remove_resource::<PuttCourse>();
    commands.remove_resource::<Party>();
    commands.remove_resource::<Tee>();
    commands.remove_resource::<Cup>();
    commands.insert_resource(Pause::default());
}

#[cfg(test)]
mod tests;
