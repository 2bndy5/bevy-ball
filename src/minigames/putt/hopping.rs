//! Hopping in putt: a few per hole for each player, while their own putt rolls.
use bevy::{input::InputSystems, prelude::*};

use super::{
    BallParts, BallPartsItem, PuttPhase, PuttRound, aim::Devices, phase_is_new, round::Round,
};
use crate::{
    abilities::hop::{Hopped, Hopper},
    action_hud::{ActionStatus, HopStatus},
    party::Party,
    state::MiniGame,
};

pub(super) fn build(app: &mut App) {
    app.add_observer(count_hop)
        .add_systems(
            PreUpdate,
            read_hop
                .after(InputSystems)
                .run_if(in_state(PuttPhase::Rolling).and_then(not(phase_is_new))),
        )
        .add_systems(Update, show_hops.run_if(in_state(MiniGame::Putt)));
}

/// Whether this ball is rolling from its player's own putt: nothing has pushed it since, or put it
/// back, and no machine has hold of it.
fn on_its_way(ball: &BallPartsItem, round: &Round) -> bool {
    !round.finished(ball.ball.member)
        && ball.pushed.is_none()
        && !ball.resting.held
        && !ball.resting.at_rest()
        && ball
            .lie
            .is_none_or(|lie| !lie.putt_over && lie.put_back == 0)
}

/// The current player pressed hop: tell their ball, if it may.
///
/// This doesn't use up a hop yet. The ball may be in the air, and then nothing comes of it.
fn read_hop(
    devices: Devices,
    round: Option<Res<PuttRound>>,
    party: Option<Res<Party>>,
    mut balls: Query<(BallParts, &mut Hopper)>,
) {
    let (Some(round), Some(party)) = (round, party) else {
        return;
    };
    if !devices.pressed_hop() || round.0.hops_left(party.current) == 0 {
        return;
    }
    for (ball, mut hopper) in &mut balls {
        if ball.ball.member == party.current && on_its_way(&ball, &round.0) {
            hopper.press();
        }
    }
}

fn count_hop(
    hopped: On<Hopped>,
    balls: Query<&super::physics::PuttBall>,
    round: Option<ResMut<PuttRound>>,
) {
    if let (Ok(ball), Some(mut round)) = (balls.get(hopped.ball), round) {
        round.0.hop(ball.member);
    }
}

/// Tells the HUD how many hops are left, while the player could use one.
fn show_hops(
    phase: Res<State<PuttPhase>>,
    round: Option<Res<PuttRound>>,
    party: Option<Res<Party>>,
    balls: Query<BallParts>,
    mut status: ResMut<ActionStatus>,
) {
    let mut hop = None;
    if let (PuttPhase::Rolling, Some(round), Some(party)) = (phase.get(), round, party)
        && balls
            .iter()
            .any(|ball| ball.ball.member == party.current && on_its_way(&ball, &round.0))
    {
        let left = Some(round.0.hops_left(party.current));
        hop = Some(HopStatus { left });
    }
    status.set_if_neq(ActionStatus { hop, ..default() });
}
