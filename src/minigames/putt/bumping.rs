//! Putt with everyone's ball on the course at once ([`TurnOrder::Bumping`]): players take one
//! stroke each, and may knock each other's balls about.
//!
//! Turns go through the same [`PuttPhase`]s as one at a time. What differs is that a stroke isn't
//! over until *every* ball has stopped, and that a ball may be sunk, lost or stuck without its
//! player having done anything: that never costs them a stroke.
use bevy::prelude::*;

use super::{
    ENJOY_SECS, Flow, HitFrom, MAX_STROKES, Next, PuttPhase, PuttRound, Tee, facing, hud::Announce,
    out_of_strokes_text, physics::Resting,
};
use crate::{ball::BallSpawned, camera::OffCamera, party::TurnOrder};

/// A ball that has been put back this often in one stroke counts as stopped, whatever it does.
/// Otherwise a machine that won't leave it alone would hold up the turn for ever.
const MAX_PUT_BACK: u8 = 2;

/// Where a ball lay when the stroke began, and how often it's been put back since.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Lie {
    pub at: Vec3,
    pub put_back: u8,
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
            });
        }
    }
}

/// A putt (or a push) sets things rolling: wait for every ball afresh.
pub(super) fn begin_stroke(mut balls: Query<(&mut Resting, &mut Lie)>) {
    for (mut resting, mut lie) in &mut balls {
        *resting = Resting::default();
        lie.put_back = 0;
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
            self.commands.entity(ball).insert(Lie { at, put_back });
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
        let again = ball.lie.is_some_and(|lie| lie.put_back > 0);
        let own_putt = current && rolling && !again && ball.pushed.is_none();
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
    /// from: if `to_last_putt`, or if it has been put back already (whatever took it from there
    /// might do so again).
    fn give_back(&mut self, member: usize, to_last_putt: bool, text: String) {
        let Some(ball) = self.ball_of(member) else {
            return;
        };
        let HitFrom(hit_from) = *ball.hit_from;
        let lie = ball.lie.copied().unwrap_or(Lie {
            at: hit_from,
            put_back: 0,
        });
        let to = if to_last_putt || lie.put_back > 0 {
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
