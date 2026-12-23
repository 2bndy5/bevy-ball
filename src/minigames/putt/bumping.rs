//! Putt with everyone's ball on the course at once ([`TurnOrder::Bumping`]): players take one
//! stroke each, and may knock each other's balls about.
//!
//! Turns go through the same [`PuttPhase`]s as one at a time. What differs is that a stroke isn't
//! over until *every* ball has stopped, and that a ball may be sunk, lost or stuck without its
//! player having done anything: that never costs them a stroke.
use avian3d::prelude::{Collider, Position, Sensor, SpatialQuery, SpatialQueryFilter};
use bevy::prelude::*;

use super::{
    ENJOY_SECS, Flow, HitFrom, MAX_STROKES, Next, PuttPhase, PuttRound, Tee, facing,
    hud::Announce,
    out_of_strokes_text,
    physics::{PuttBall, Resting},
};
use crate::{
    ball::{BALL_RADIUS, BallSpawned},
    camera::OffCamera,
    party::{Party, TurnOrder},
};

/// A ball that has been put back this often in one stroke counts as stopped, whatever it does.
/// Otherwise a machine that won't leave it alone would hold up the turn for ever.
const MAX_PUT_BACK: u8 = 2;

/// Where a ball lay when the stroke began, and what has happened to it since.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Lie {
    /// For the player whose putt it is, where the putt came to rest, once it has.
    pub at: Vec3,
    /// How often it's been put back during this stroke.
    pub put_back: u8,
    /// The putt that sent it off is over. Whatever moves it now, its player didn't.
    pub putt_over: bool,
}

/// Time to read a message or enjoy a sunk ball before the next turn, in seconds.
#[derive(Resource, Debug, Default)]
pub struct Pause(pub f32);

/// A run condition: whether this round is played with everyone's ball on the course.
pub fn is_bumping(round: Option<Res<PuttRound>>) -> bool {
    round.is_some_and(|round| round.0.order() == TurnOrder::Bumping)
}

/// While nobody's ball is meant to be moving: remember where each one lies.
pub(super) fn note_lies(mut balls: Query<(&Transform, &Resting, &mut Lie)>) {
    for (at, resting, mut lie) in &mut balls {
        if resting.at_rest() && !resting.held {
            // Comparing first means Bevy doesn't mark every ball as changed every frame.
            lie.set_if_neq(Lie {
                at: at.translation,
                put_back: 0,
                putt_over: false,
            });
        }
    }
}

/// A putt (or a push) sets things rolling: wait for every ball afresh.
pub(super) fn begin_stroke(mut balls: Query<(&mut Resting, &mut Lie)>) {
    for (mut resting, mut lie) in &mut balls {
        *resting = Resting::default();
        lie.put_back = 0;
        lie.putt_over = false;
    }
}

/// While balls roll: notices the putted ball coming to rest. The others may roll on for a while,
/// and what they or a machine do to it by then isn't its player's doing.
pub(super) fn note_putt_over(
    party: Option<Res<Party>>,
    mut balls: Query<(&PuttBall, &Transform, &Resting, &mut Lie)>,
) {
    let Some(party) = party else { return };
    for (ball, at, resting, mut lie) in &mut balls {
        let stopped = resting.at_rest() && !resting.held;
        if ball.member == party.current && stopped && !lie.putt_over {
            lie.putt_over = true;
            lie.at = at.translation;
        }
    }
}

/// While a player takes their turn: if their ball has dropped in without them, there's nothing
/// left to putt. Watching the balls again gives the turn to whoever is next.
///
/// This looks every frame, rather than when the ball drops in, because that may happen in the very
/// frame the turn passes to them, before the new phase has begun.
pub(super) fn skip_finished(mut flow: Flow) {
    if !matches!(*flow.next_phase, NextState::Unchanged) {
        return;
    }
    let (Some(round), Some(party)) = (&flow.round, &flow.party) else {
        return;
    };
    if round.0.finished(party.current) {
        flow.next_phase.set(PuttPhase::Rolling);
    }
}

/// Counts the pause down, then takes sunk balls out of the cup, to make room for the next.
pub(super) fn tick_pause(time: Res<Time>, mut flow: Flow) {
    if flow.pause.0 <= 0.0 {
        return;
    }
    flow.pause.0 -= time.delta_secs();
    if flow.pause.0 <= 0.0 {
        flow.clear_finished();
    }
}

/// While balls roll: once they've all stopped, the stroke is over.
pub(super) fn watch_balls(mut flow: Flow) {
    if flow.pause.0 > 0.0 {
        return;
    }
    let Some(round) = &flow.round else { return };
    let (mut moving, mut stuck) = (false, Vec::new());
    for ball in &flow.balls {
        let member = ball.ball.member;
        let put_back = ball.lie.map_or(0, |lie| lie.put_back);
        let stopped = ball.resting.at_rest() && !ball.resting.held;
        if round.0.finished(member) || stopped || put_back >= MAX_PUT_BACK {
            continue;
        }
        if ball.resting.jammed() {
            stuck.push(member);
        } else {
            moving = true;
        }
    }
    for &member in &stuck {
        let text = if flow.is_current(member) {
            "Stuck! No extra stroke".into()
        } else {
            format!("{}'s ball got stuck: back where it lay", flow.name(member))
        };
        flow.give_back(member, flow.is_current(member), text);
    }
    if !moving && stuck.is_empty() {
        flow.end_stroke();
    }
}

/// Where to put a ball down that belongs at `at`, so it doesn't share the place with one of the
/// balls at `taken`: right there if it can, otherwise beside it, where there's `open` ground.
fn free_spot(at: Vec3, taken: &[Vec3], open: impl Fn(Vec3) -> bool) -> Vec3 {
    let free = |spot: Vec3| {
        taken
            .iter()
            .all(|ball| ball.distance(spot) >= 2.0 * BALL_RADIUS)
    };
    if free(at) {
        return at;
    }
    // Eight places around it, then eight a ball's width further out.
    [2.2, 4.4]
        .into_iter()
        .flat_map(|rings| (0..8).map(move |i| (rings, i as f32 * std::f32::consts::FRAC_PI_4)))
        .map(|(rings, turn)| at + Quat::from_rotation_y(turn) * Vec3::X * rings * BALL_RADIUS)
        .find(|&spot| free(spot) && open(spot))
        // Never needed on a real course, but on top is better than inside.
        .unwrap_or(at + Vec3::Y * 2.1 * BALL_RADIUS)
}

/// Moves a ball aside that was put down on top of another.
///
/// It runs in `PostUpdate`, after the commands that spawned the ball and before the next physics
/// step: two balls in one place would be flung apart.
///
/// `If` skips the system when its parameter isn't available: headless tests have no physics.
#[allow(clippy::type_complexity)]
pub(super) fn make_room(
    mut balls: Query<(
        Entity,
        Ref<PuttBall>,
        &mut Transform,
        &mut HitFrom,
        Option<&mut Lie>,
    )>,
    not_solid: Query<(), Or<(With<PuttBall>, With<Sensor>)>>,
    space: If<SpatialQuery>,
    mut commands: Commands,
) {
    let placed: Vec<Entity> = balls
        .iter()
        .filter(|(_, ball, ..)| ball.is_added())
        .map(|(entity, ..)| entity)
        .collect();
    let shape = Collider::sphere(BALL_RADIUS);
    let anything = SpatialQueryFilter::default();
    let open = |spot: Vec3| {
        // Raised a little, so the ground it lies on isn't in its way.
        let clear = space
            .shape_intersections(&shape, spot + Vec3::Y * 0.02, Quat::IDENTITY, &anything)
            .into_iter()
            .all(|entity| not_solid.contains(entity));
        let ground = space.cast_ray_predicate(
            spot,
            Dir3::NEG_Y,
            BALL_RADIUS + 0.1,
            true,
            &anything,
            &|entity| !not_solid.contains(entity),
        );
        clear && ground.is_some()
    };
    for entity in placed {
        let others: Vec<Vec3> = balls
            .iter()
            .filter(|(other, ..)| *other != entity)
            .map(|(_, _, at, ..)| at.translation)
            .collect();
        let Ok((_, _, mut at, mut hit_from, lie)) = balls.get_mut(entity) else {
            continue;
        };
        let asked = at.translation;
        let spot = free_spot(asked, &others, open);
        if spot == asked {
            continue;
        }
        at.translation = spot;
        // Avian copied the `Transform` when the ball was spawned, and goes by its own copy now.
        // (`SpatialQuery` reads every `Position`, so this system can't also write them directly.)
        commands.entity(entity).insert(Position(spot));
        let there = |place: Vec3| place.distance(asked) < 0.1;
        if there(hit_from.0) {
            hit_from.0 = spot;
        }
        if let Some(mut lie) = lie
            && there(lie.at)
        {
            lie.at = spot;
        }
    }
}

impl Flow<'_, '_> {
    pub(super) fn bumping(&self) -> bool {
        self.round
            .as_ref()
            .is_some_and(|round| round.0.order() == TurnOrder::Bumping)
    }

    /// Whether it's `member`'s turn.
    pub(super) fn is_current(&self, member: usize) -> bool {
        self.party
            .as_ref()
            .is_some_and(|party| party.current == member)
    }

    fn name(&self, member: usize) -> &str {
        self.party
            .as_ref()
            .map_or("", |party| &party.members[member].profile)
    }

    /// How far each player's ball is from the cup. 0 for a player without one.
    fn to_cup(&self) -> Vec<f32> {
        let players = self.round.as_ref().map_or(0, |round| round.0.players());
        let mut far = vec![0.0; players];
        if let Some(cup) = &self.cup {
            for ball in &self.balls {
                far[ball.ball.member] = ball.at.translation.distance(cup.0);
            }
        }
        far
    }

    /// Removes the balls of everyone who has finished the hole.
    fn clear_finished(&mut self) {
        let Some(round) = &self.round else { return };
        for ball in &self.balls {
            if round.0.finished(ball.ball.member) {
                self.commands.entity(ball.entity).try_despawn();
            }
        }
    }

    /// Turns the camera to `member`'s ball, or gives them one on the tee if it's their first turn.
    pub(super) fn take_up_ball(&mut self, member: usize, tee: Tee) {
        for ball in &self.balls {
            if ball.ball.member != member {
                self.commands.entity(ball.entity).try_insert(OffCamera);
            }
        }
        let lying = self
            .ball_of(member)
            .map(|ball| (ball.entity, ball.at.translation));
        let Some((ball, at)) = lying else {
            let ball = self.place_ball(member, tee.position, tee.position, Some(tee.yaw));
            self.lay(ball, tee.position, 0);
            return;
        };
        self.commands.entity(ball).remove::<OffCamera>();
        let yaw = self.cup.as_ref().map_or(tee.yaw, |cup| facing(at, cup.0));
        if let Some((player, _)) = self.players.iter().find(|(_, player)| player.index == 0) {
            // It isn't new, but everything that starts afresh for a new ball should for this one:
            // the camera goes to it, and the last player's aim is dropped.
            self.commands.trigger(BallSpawned { ball, player, yaw });
        }
    }

    fn lay(&mut self, ball: Option<Entity>, at: Vec3, put_back: u8) {
        if let Some(ball) = ball {
            self.commands.entity(ball).insert(Lie {
                at,
                put_back,
                putt_over: false,
            });
        }
    }

    /// Another player's ball dropped in: it's sunk, with the strokes they've taken so far.
    pub(super) fn knocked_in(&mut self, member: usize) {
        let text = format!("{}'s ball was knocked in!", self.name(member));
        self.commands.trigger(Announce(text));
        self.record(member);
        self.pause.0 = ENJOY_SECS;
    }

    /// `member`'s ball left the course. `rolling`: during a stroke.
    pub(super) fn went_off(&mut self, member: usize, rolling: bool) {
        let current = self.is_current(member);
        let Some(ball) = self.ball_of(member) else {
            return;
        };
        let putt_over = ball
            .lie
            .is_some_and(|lie| lie.putt_over || lie.put_back > 0);
        let own_putt = current && rolling && !putt_over && ball.pushed.is_none();
        let entity = ball.entity;
        let Some(round) = &mut self.round else { return };
        if round.0.finished(member) {
            return;
        }
        if !own_putt {
            let text = if current {
                "Pushed off! No extra stroke".into()
            } else {
                format!("{}'s ball went off: back where it lay", self.name(member))
            };
            self.give_back(member, false, text);
            return;
        }
        round.0.fell(member);
        if round.0.strokes(member) >= MAX_STROKES {
            // The hole is over for them, once the others have stopped.
            self.commands.entity(entity).despawn();
            self.commands.trigger(Announce(out_of_strokes_text()));
            self.pause.0 = ENJOY_SECS;
        } else {
            self.give_back(member, true, "Off the course: +1 stroke".into());
        }
    }

    /// Puts `member`'s ball back where it lay when the stroke began, or where it was last putted
    /// from: if `to_last_putt`, or if it has been put back so often that it clearly can't stay
    /// where it lay.
    fn give_back(&mut self, member: usize, to_last_putt: bool, text: String) {
        let Some(ball) = self.ball_of(member) else {
            return;
        };
        let HitFrom(hit_from) = *ball.hit_from;
        let lie = ball.lie.copied().unwrap_or(Lie {
            at: hit_from,
            put_back: 0,
            putt_over: false,
        });
        let to = if to_last_putt || lie.put_back >= MAX_PUT_BACK {
            hit_from
        } else {
            lie.at
        };
        let pushed = ball.pushed.copied();
        let view = self.is_current(member).then(|| self.yaw());
        let ball = self.place_ball(member, to, hit_from, view);
        self.lay(ball, lie.at, lie.put_back.saturating_add(1));
        if let (Some(ball), Some(pushed)) = (ball, pushed) {
            // They still haven't had their stroke.
            self.commands.entity(ball).insert(pushed);
        }
        self.commands.trigger(Announce(text));
        self.pause.0 = ENJOY_SECS;
    }

    /// Every ball has stopped: on to whoever is next.
    fn end_stroke(&mut self) {
        let to_cup = self.to_cup();
        let (Some(party), Some(tee)) = (&self.party, self.tee.as_deref().copied()) else {
            return;
        };
        let member = party.current;
        let pushed = self
            .ball_of(member)
            .is_some_and(|ball| ball.pushed.is_some());
        let Some(round) = &mut self.round else { return };
        let recorded = round.0.finished(member);
        let next = if pushed && !recorded {
            // Something moved their ball while they aimed. They haven't had their stroke yet.
            Next::SamePlayer
        } else {
            round.0.settle(member, &to_cup)
        };
        if !recorded && round.0.finished(member) {
            self.commands.trigger(Announce(out_of_strokes_text()));
            self.record(member);
        }
        match next {
            Next::SamePlayer => self.start_turn(Some(member), member, tee),
            Next::Player(next) => self.start_turn(Some(member), next, tee),
            Next::HoleOver => {
                self.clear_finished();
                self.next_phase.set(PuttPhase::Scorecard);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use avian3d::prelude::RigidBody;

    use super::*;
    use crate::ball::{Ball, ball_bundle, tests::physics_app};

    #[test]
    fn a_free_spot_is_where_you_asked() {
        assert_eq!(free_spot(Vec3::ZERO, &[Vec3::X], |_| true), Vec3::ZERO);
    }

    #[test]
    fn a_taken_spot_moves_you_right_beside_it() {
        let spot = free_spot(Vec3::ZERO, &[Vec3::ZERO], |at| at.x < -0.1);
        assert!(spot.x < -0.1, "{spot}");
        assert!((spot.length() - 2.2 * BALL_RADIUS).abs() < 1e-4, "{spot}");
        // The next one goes somewhere else again.
        let third = free_spot(Vec3::ZERO, &[Vec3::ZERO, spot], |_| true);
        assert!(third.distance(spot) > 2.0 * BALL_RADIUS, "{third}");
    }

    #[test]
    fn nowhere_to_go_is_on_top() {
        let spot = free_spot(Vec3::ZERO, &[Vec3::ZERO], |_| false);
        assert_eq!(spot, Vec3::Y * 2.1 * BALL_RADIUS);
    }

    /// Two balls put down in the same place, with a wall 0.3 m to one side and a drop 0.3 m to
    /// the other.
    #[test]
    fn a_crowded_tee_uses_neither_the_wall_nor_the_drop() {
        let mut app = physics_app();
        app.add_systems(PostUpdate, make_room);
        for (size, at) in [
            (Vec3::new(5.0, 1.0, 20.0), Vec3::new(2.2, -0.5, 0.0)),
            (Vec3::new(1.0, 2.0, 20.0), Vec3::new(0.8, 1.0, 0.0)),
        ] {
            app.world_mut().spawn((
                RigidBody::Static,
                Collider::cuboid(size.x, size.y, size.z),
                Transform::from_translation(at),
            ));
        }
        for _ in 0..5 {
            app.update();
        }
        let tee = Vec3::Y * BALL_RADIUS;
        let balls = [0, 1].map(|member| {
            let player = app.world_mut().spawn_empty().id();
            let ball = app
                .world_mut()
                .spawn((
                    Ball { player },
                    PuttBall { member },
                    HitFrom(tee),
                    Lie {
                        at: tee,
                        put_back: 0,
                        putt_over: false,
                    },
                    ball_bundle(BALL_RADIUS),
                    Transform::from_translation(tee),
                ))
                .insert(crate::minigames::putt::physics::surface())
                .id();
            for _ in 0..5 {
                app.update();
            }
            ball
        });
        for _ in 0..60 {
            app.update();
        }
        let at = |ball| app.world().get::<Transform>(ball).unwrap().translation;
        let [first, second] = balls.map(at);
        assert!(first.distance(second) >= 2.0 * BALL_RADIUS - 0.01);
        assert!(first.distance(tee) < 0.02, "the first stays put: {first}");
        assert!((second.y - BALL_RADIUS).abs() < 0.02, "{second}");
        // Putting back must use the new place too.
        let HitFrom(from) = *app.world().get::<HitFrom>(balls[1]).unwrap();
        assert!(from.distance(second) < 0.05, "{from} {second}");
    }
}
