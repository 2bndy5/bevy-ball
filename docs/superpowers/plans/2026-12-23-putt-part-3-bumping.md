# Putt Part 3 (Bumping) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A putt course where everyone's ball is on the hole at once, players take one stroke each, and balls can knock each other about.

**Architecture:** One `Round` with a `TurnOrder` setting, so scores, saves and screens stay shared. Today's turn code keeps running One at a time untouched. A new module, `putt/bumping.rs`, watches all the balls when the order is Bumping, using the same phases and the same `Flow` helpers.

**Tech Stack:** Rust, Bevy 0.20.1, avian3d 0.8.

**Spec:** `docs/superpowers/specs/2026-12-23-putt-bumping-design.md`

## Global Constraints

- Default order: Bumping if at least two gamepads are connected, otherwise One at a time. The keyboard doesn't count.
- One at a time plays exactly as today. Every existing putt test passes; the only edit allowed in them is adding `order: TurnOrder::OneAtATime` to `Party` literals.
- One player always plays One at a time, and never sees the Turns button.
- 10 strokes per hole; a ball put off by its own player costs 1 extra stroke; nobody pays for what another player or a machine did.
- Colours by place in the party: red (today's ball), blue, yellow, purple.
- Sizes to check: 390×844, 844×390, 1280×720.
- The save format doesn't change. Both orders share stars, records and the top ten.
- Comments teach Bevy concepts, as in the rest of the code. No new dependencies.
- Commits are conventional and end with the co-author line. Never commit `.claude/`; add files by name.
- Tests: `cargo test --lib --target-dir /c/dev/bevy-ball/target <filter>`. Clippy uses `/c/dev/bevy-ball/target/clippy`.

## Review Focus

- A ball that a sail keeps nudging, so it never rests: the turn still ends. (Task 3)
- Your putt goes off, you're put back, and then a rolling ball knocks you off again in the same stroke: 1 extra stroke, not 2. (Task 3)
- Two balls drop into the cup in one stroke, one of them the last on the last hole: both are recorded, and the course is recorded once. (Task 3)
- A short tee shot leaves a ball on the tee: the next one tees off beside it, on the green and not in a wall. (Task 4)
- A gamepad connects while the player screen has focus on a profile: the button's text changes and the focus stays. (Task 5)

## Files

| File | Responsibility |
|------|----------------|
| `src/party.rs` | `TurnOrder`, `Party::order`, `COLOURS` |
| `src/minigames/putt/round.rs` | Who's next, in both orders |
| `src/ball.rs` | How balls bounce off each other; ball colours |
| `src/minigames/putt/bumping.rs` (new) | A stroke with several balls: waiting, putting back, whose turn |
| `src/minigames/putt/mod.rs` | `Flow` helpers shared by both orders |
| `src/camera.rs` | Following one of several balls |
| `src/menu/party.rs` | The Turns button |
| `src/minigames/putt/hud.rs` | Colours by the names |
| `src/machines/trials/bumping.rs` (new) | Trials with several balls |

---

### Task 1: The rules

**Files:** Modify `src/party.rs`, `src/minigames/putt/round.rs`, `src/minigames/putt/mod.rs`, and every `Party { .. }` literal (`src/menu/party.rs`, `src/menu/layout_tests.rs`, `src/minigames/putt/{aim,hud,tests}.rs`).

**Interfaces — Produces:**
- `party::TurnOrder { #[default] OneAtATime, Bumping }` (`Debug, Default, Clone, Copy, PartialEq, Eq`), `Party.order: TurnOrder`; `Party::solo` is `OneAtATime`.
- `party::default_order(gamepads: usize) -> TurnOrder`.
- `Round::in_order(self, order: TurnOrder) -> Self` (a builder after `Round::new`, which stays One at a time); `restarted` keeps the order.
- `Round::next_player(&self, to_cup: &[f32]) -> Option<usize>`: `None` once everyone has finished. `to_cup[player]` is that ball's distance in metres. One at a time ignores it. Replaces `Round::current`.
- `Round::settle(&mut self, player: usize, to_cup: &[f32]) -> Next`.

- [ ] **Step 1: Write the failing tests** in `round.rs` and `party.rs`

```rust
fn bumping(players: usize) -> Round {
    Round::new(players, vec![3, 3]).in_order(TurnOrder::Bumping)
}

#[test]
fn everyone_tees_off_before_the_farthest_goes() {
    let mut round = bumping(3);
    // Ana's ball is the farthest away, but the others haven't teed off.
    for (player, next) in [(0, 1), (1, 2)] {
        round.shoot(player);
        assert_eq!(round.settle(player, &[9.0, 1.0, 0.0]), Next::Player(next));
    }
    round.shoot(2);
    assert_eq!(round.settle(2, &[4.0, 7.0, 5.0]), Next::Player(1));
    round.shoot(1);
    assert_eq!(round.settle(1, &[4.0, 6.0, 5.0]), Next::SamePlayer, "still the farthest");
}

#[test]
fn a_tie_goes_by_playing_order() {
    let mut round = bumping(3);
    assert!(round.next_hole());
    // The second hole starts with player 1.
    assert_eq!(round.next_player(&[0.0; 3]), Some(1));
    for player in [1, 2, 0] {
        round.shoot(player);
    }
    assert_eq!(round.next_player(&[5.0; 3]), Some(1));
}

#[test]
fn a_ball_bumped_in_scores_what_it_had() {
    let mut round = bumping(2);
    round.shoot(0);
    round.shoot(1);
    round.sink(0); // knocked in by player 1
    assert_eq!(round.score(0, 0), Some(HoleScore { strokes: 1, sunk: true }));
    assert_eq!(round.settle(1, &[0.0, 3.0]), Next::SamePlayer);
    round.sink(1);
    assert_eq!(round.settle(1, &[0.0, 0.0]), Next::HoleOver);
}

#[test]
fn ten_strokes_end_a_bumping_hole_for_that_player() {
    let mut round = bumping(2);
    round.shoot(1);
    for _ in 0..MAX_STROKES {
        round.shoot(0);
    }
    assert_eq!(round.settle(0, &[9.0, 1.0]), Next::Player(1));
    assert_eq!(round.score(0, 0), Some(HoleScore { strokes: 10, sunk: false }));
}

#[test]
fn starting_over_keeps_the_order() {
    let mut round = bumping(2).restarted();
    round.shoot(0);
    assert_eq!(round.settle(0, &[1.0, 0.0]), Next::Player(1));
}

// party.rs
#[test]
fn two_gamepads_make_it_bumping() {
    let orders = [0, 1, 2, 3].map(default_order);
    use TurnOrder::*;
    assert_eq!(orders, [OneAtATime, OneAtATime, Bumping, Bumping]);
}
```

- [ ] **Step 2: Run them.** `… round:: party::` Expected: doesn't compile (`in_order`, `TurnOrder` missing).
- [ ] **Step 3: Implement.** In Bumping, `next_player` is the first unfinished player in this hole's order with 0 strokes; if there's none, the unfinished one with the largest `to_cup`, the earliest in the hole's order on a tie. In `mod.rs`, `start_round` builds the round with the party's order, and existing callers pass `&[]`. Existing `round.rs` tests change `current()` to `next_player(&[])` and nothing else.
- [ ] **Step 4: Run the whole lib suite.** Expected: PASS, 300 + 6 tests.
- [ ] **Step 5: Commit** `feat(putt): turn order rules for bumping`

---

### Task 2: Balls that click apart

**Files:** Modify `src/ball.rs`, `src/minigames/putt/physics.rs`.

**Interfaces — Produces:** `ball::BallBounce(pub f32)`, a component: how much speed a ball keeps when it hits another ball that has one too. `physics::surface()` includes `BallBounce(0.9)`.

- [ ] **Step 1: Write the failing tests** in `physics.rs`, next to `walls_bank_a_putt`. Add a helper that puts a second still ball on the test green, 2 m ahead of `putt(18.0, speed)`'s ball, and returns both velocities and the greatest height either centre reached.

```rust
#[test]
fn a_straight_hit_passes_the_speed_on() {
    let hit = bump(4.0); // m/s
    // Just after they touch.
    assert!(hit.other.z < -0.7 * hit.arrived, "{hit:?}");
    assert!(hit.putted.length() < 0.3 * hit.arrived, "{hit:?}");
}

#[test]
fn a_hard_hit_keeps_both_balls_low() {
    let hit = bump(MAX_SPEED);
    assert!(hit.highest < BALL_RADIUS + 0.05, "{hit:?}");
}
```

- [ ] **Step 2: Run them.** Expected: the first FAILS on speed (balls bounce at 0.2 now). The second may pass already; keep it, it guards Step 3.
- [ ] **Step 3: Implement in `BallContactHooks::modify_contacts`.** Before the early return for two moving bodies: if both colliders are balls with `BallBounce`, set every manifold's `restitution` to the smaller of the two and its `friction` to 0, then return true. (No friction: a rolling ball's front turns downwards, and would press the other ball into the ground and climb it.)
- [ ] **Step 4: Run** `… physics:: ball::` Expected: PASS.
- [ ] **Step 5: Commit** `feat(putt): balls bounce off each other`

---

### Task 3: A stroke with several balls

**Files:** Create `src/minigames/putt/bumping.rs` (its tests in a `tests` submodule that reuses `putt/tests.rs`'s helpers, made `pub(super)`). Modify `src/minigames/putt/mod.rs`, `src/camera.rs`.

**Interfaces**
- Consumes: Task 1's `Round` and `TurnOrder`.
- Produces, in `mod.rs`: `Cup(Vec3)`, a resource set in `hole_ready` before the first turn and removed in `leave_putt`; `facing(from: Vec3, to: Vec3) -> f32` (the yaw that looks from one to the other); `Flow::bumping(&self) -> bool`; `Flow::to_cup(&self) -> Vec<f32>` (3D straight line; 0.0 for a player with no ball); `Flow::place_ball(&mut self, member, position, hit_from, view: Option<f32>)`, where `None` leaves the camera and the aim alone (no `BallSpawned`).
- Produces, in `camera.rs`: `OffCamera`, a component `chase` skips. Exactly the balls that aren't the current player's have it.
- Produces, in `bumping.rs`:

```rust
/// Where a ball lay when the stroke began, and how often it's been put back since.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Lie { pub at: Vec3, pub put_back: u8 }

/// Time to read a message or enjoy a sunk ball before the next turn, in seconds.
#[derive(Resource, Debug, Default)]
pub struct Pause(pub f32);
```

**How it works.** All of it runs only while `Flow::bumping()`; `watch_ball` runs only when it isn't.

| When | What happens |
|------|--------------|
| `Aiming`, every frame | `note_lies`: a ball that's at rest and not `held` gets `Lie { at: where it is, put_back: 0 }` |
| Entering `Rolling` | `begin_stroke`: every ball gets a fresh `Resting` and `put_back: 0` |
| Sunk | The current player: as today. Anyone else: record it, announce "{name}'s ball was knocked in!", and stay in the current phase. Either way `Pause` = `ENJOY_SECS` |
| Off the course, current player, not `Pushed`, `put_back == 0` | `round.fell`; back to `HitFrom`, or no ball if that was stroke 10 |
| Off the course, anyone else or again | Free. Back to `Lie.at` if `put_back == 0`, otherwise to `HitFrom`. Another player's: "{name}'s ball went off: back where it lay" |
| Jammed while `Rolling` | Free. The current player's goes back to `HitFrom` as today; others as in the row above, "{name}'s ball got stuck: back where it lay" |
| `Pause` runs out, any phase | Finished players' balls are removed |
| `Rolling`, no `Pause` left, every unfinished player's ball stopped | `round.settle`, then the next turn |

- Putting a ball back sets `Pause` to `ENJOY_SECS` and carries `put_back + 1` over to the new entity.
- A ball counts as **stopped** if it's at rest and not `held`, or if `put_back >= 2`. So a turn lasts at most three times `JAMMED_AFTER`, whatever a machine does.
- If the current player's ball was `Pushed` while they aimed, and hasn't sunk, they go next: they haven't had their stroke.
- A turn starts by placing a ball on the tee (0 strokes, the start's yaw) or by turning the camera to the ball there is, facing the cup. Both reset the aim, move `OffCamera`, and set `Handover` or `Aiming` by `must_pass` as today. It's announced even when the same player goes again.

- [ ] **Step 1: Write the failing tests.** Extend the helper `ready` to also spawn a `Hole` with a small cuboid `Collider` at `CUP = Vec3::new(1.0, -0.5, -20.0)`. Add `bumping_course()` (Ana and Bo with their own gamepads, `order: Bumping`), and `stop_all(app, &[(member, at)])`, which moves balls and gives them `STILL`, then runs updates past `ENJOY_SECS`.

```rust
#[test]
fn turns_alternate_with_every_ball_on_the_course() {
    let mut app = bumping_course();
    assert_eq!((phase(&app), current(&app)), (PuttPhase::Aiming, 0));
    assert_eq!(balls(&mut app).len(), 1, "Bo hasn't teed off");
    shoot(&mut app);
    stop_all(&mut app, &[(0, NEAR)]);
    assert_eq!((phase(&app), current(&app)), (PuttPhase::Aiming, 1));
    assert_eq!(balls(&mut app).len(), 2);
    shoot(&mut app);
    stop_all(&mut app, &[(1, FAR)]);
    assert_eq!(current(&app), 1, "Bo is farther away");
    // One camera, on Bo's ball, looking at the cup.
    let mut cameras = app.world_mut().query::<&PlayerCamera>();
    let camera = cameras.single(app.world()).unwrap();
    assert!((camera.yaw - facing(FAR, CUP)).abs() < 1e-4);
    assert_eq!(followed(&mut app), [1]); // members whose ball isn't `OffCamera`
}

#[test]
fn the_turn_waits_for_every_ball() {
    let mut app = both_teed_off();
    shoot(&mut app);
    stop_only_current(&mut app); // Ana's ball still rolls
    assert_eq!(phase(&app), PuttPhase::Rolling);
    stop_all(&mut app, &[(0, NEAR), (1, NEAR)]);
    assert_eq!(phase(&app), PuttPhase::Aiming);
}

#[test]
fn a_ball_knocked_in_is_sunk_with_its_own_strokes() {
    let mut app = both_teed_off(); // one stroke each, Bo next
    shoot(&mut app);
    app.world_mut().trigger(Sunk { member: 0 });
    stop_all(&mut app, &[(1, NEAR)]);
    assert_eq!(round(&app).score(0, 0), Some(HoleScore { strokes: 1, sunk: true }));
    assert_eq!((current(&app), round(&app).strokes(1)), (1, 2));
    assert_eq!(members(&mut app), [1], "Ana's ball is out of the way");
    assert!(app.world().resource::<Save>().0.putt.holes["putt/a.map"].contains_key("Ana"));
}

#[test]
fn a_ball_knocked_off_goes_back_for_free() {
    let mut app = both_teed_off(); // Ana lies at NEAR
    shoot(&mut app);
    app.world_mut().trigger(OffCourse { member: 0 });
    app.update();
    assert_eq!(round(&app).strokes(0), 1);
    assert_eq!(place_of(&mut app, 0), NEAR);
    assert_eq!(phase(&app), PuttPhase::Rolling, "Bo's ball is still going");
}

#[test]
fn putting_yourself_off_costs_one_stroke_only_once() {
    let mut app = both_teed_off();
    let from = place_of(&mut app, 1);
    shoot(&mut app);
    for _ in 0..2 {
        app.world_mut().trigger(OffCourse { member: 1 });
        app.update();
        assert_eq!(place_of(&mut app, 1), from);
        assert_eq!(round(&app).strokes(1), 3, "tee shot, putt, penalty");
    }
}

#[test]
fn a_ball_a_machine_wont_leave_alone_doesnt_hold_up_the_turn() {
    let mut app = both_teed_off();
    shoot(&mut app);
    // Ana's ball never rests: 100 ms an update, for a bit over 90 s.
    keep_moving(&mut app, 0, 950);
    assert_eq!(phase(&app), PuttPhase::Aiming);
    assert_eq!(round(&app).strokes(0), 1);
}

#[test]
fn a_ball_held_by_a_machine_is_given_back() {
    let mut app = both_teed_off();
    shoot(&mut app);
    stop_with(&mut app, 0, Vec3::ZERO, Resting { held: true, ..STILL });
    assert_eq!((place_of(&mut app, 0), round(&app).strokes(0)), (NEAR, 1));
}

#[test]
fn two_balls_sinking_at_once_end_the_course_once() {
    let mut app = last_hole_with_both_teed_off();
    shoot(&mut app);
    app.world_mut().trigger(Sunk { member: 0 });
    app.world_mut().trigger(Sunk { member: 1 });
    wait(&mut app);
    assert_eq!(phase(&app), PuttPhase::Scorecard);
    let putt = &app.world().resource::<Save>().0.putt;
    assert_eq!(putt.courses["a.map+b.map"].top_ten.len(), 2);
}

#[test]
fn a_push_while_aiming_doesnt_lose_the_turn() {
    let mut app = both_teed_off(); // Bo is aiming
    push(&mut app, 1.0);
    stop_all(&mut app, &[(1, CLOSER_THAN_NEAR)]);
    assert_eq!((current(&app), round(&app).strokes(1)), (1, 1));
}

#[test]
fn another_ball_moving_doesnt_spoil_the_aim() {
    let mut app = both_teed_off();
    let aim = aim_with_keys(&mut app);
    app.world_mut().trigger(OffCourse { member: 0 }); // a sail swept Ana's away
    app.update();
    assert_eq!(phase(&app), PuttPhase::Aiming);
    assert_eq!(app.world().resource::<aim::Aim>().0, aim);
    assert_eq!(round(&app).strokes(0), 1);
}

#[test]
fn a_shared_device_is_passed_only_when_the_player_changes() {
    let mut app = bumping_course_on(SHARED);
    assert_eq!((phase(&app), current(&app)), (PuttPhase::Handover, 0));
    take_turn_and_shoot(&mut app);
    stop_all(&mut app, &[(0, NEAR)]);
    assert_eq!((phase(&app), current(&app)), (PuttPhase::Handover, 1));
    take_turn_and_shoot(&mut app);
    stop_all(&mut app, &[(1, FAR)]);
    assert_eq!((phase(&app), current(&app)), (PuttPhase::Aiming, 1));
}
```

- [ ] **Step 2: Run them.** Expected: doesn't compile; then, with empty stubs, every test FAILS on its first phase or turn assertion.
- [ ] **Step 3: Implement** `Cup`, `facing`, `place_ball`'s `view`, and `OffCamera`. Run the old putt and camera tests. Expected: PASS.
- [ ] **Step 4: Implement `bumping.rs`** from the table. `on_sunk` and `on_off_course` hand over to it when bumping.
- [ ] **Step 5: Run** `… putt:: camera::` Expected: PASS, old tests unchanged.
- [ ] **Step 6: Commit** `feat(putt): everyone's ball on the course at once`

---

### Task 4: Room for every ball

**Files:** Modify `src/minigames/putt/bumping.rs`.

**Interfaces — Produces:**
- `free_spot(at: Vec3, taken: &[Vec3], open: impl Fn(Vec3) -> bool) -> Vec3`: `at` if no ball in `taken` is within `2.0 * BALL_RADIUS`; otherwise the first open, untaken point of eight around it at `2.2 * BALL_RADIUS`, then at `4.4 * BALL_RADIUS`; if there's none, `at` raised by `2.1 * BALL_RADIUS`.
- `make_room`: a `PostUpdate` system over `Added<PuttBall>`, so a ball moves in the same frame it spawns, before physics first sees it. It also updates that ball's `Lie`, and its `HitFrom` if that was the same place. It takes `If<SpatialQuery>`. A point is open if a ball there touches nothing solid when raised by 0.02 m, and there's ground no more than 0.1 m below it. Sensors and other balls don't count.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn a_free_spot_is_where_you_asked() {
    assert_eq!(free_spot(Vec3::ZERO, &[Vec3::X], |_| true), Vec3::ZERO);
}

#[test]
fn a_taken_spot_moves_you_right_beside_it() {
    let spot = free_spot(Vec3::ZERO, &[Vec3::ZERO], |at| at.x < -0.1);
    assert!(spot.x < -0.1);
    assert!((spot.length() - 2.2 * BALL_RADIUS).abs() < 1e-4);
}

#[test]
fn nowhere_to_go_is_on_top() {
    let spot = free_spot(Vec3::ZERO, &[Vec3::ZERO], |_| false);
    assert_eq!(spot, Vec3::Y * 2.1 * BALL_RADIUS);
}

/// Real physics: a floor that ends 0.3 m to one side of the tee, with a wall 0.3 m to the other.
#[test]
fn a_crowded_tee_uses_neither_the_wall_nor_the_drop() {
    let (mut app, first, second) = two_balls_on_a_narrow_tee();
    run(&mut app, 1.0);
    let (a, b) = (position(&app, first), position(&app, second));
    assert!(a.distance(b) >= 2.0 * BALL_RADIUS - 0.01, "{a} {b}");
    for ball in [a, b] {
        assert!((ball.y - BALL_RADIUS).abs() < 0.02, "{ball}");
    }
    assert!(a.distance(Vec3::Y * BALL_RADIUS) < 0.02, "the first one stays put: {a}");
}
```

- [ ] **Step 2: Run them.** Expected: doesn't compile; the last one FAILS with stubs because the balls push each other away.
- [ ] **Step 3: Implement both.**
- [ ] **Step 4: Run** `… putt::` Expected: PASS.
- [ ] **Step 5: Commit** `feat(putt): balls never share a spot`

---

### Task 5: Choosing the turn order

**Files:** Modify `src/menu/party.rs`, `src/menu/layout_tests.rs`.

**Interfaces**
- Consumes: `default_order`, `TurnOrder`, `Party.order`.
- Produces: `PartyAction::Turns`; `OrderChoice(Option<TurnOrder>)`, a resource reset in `spawn`. It's separate from `PartySetup` because a change to that rebuilds the list, which moves the focus.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn the_turns_button_needs_two_players() {
    let mut app = party_app(&["Ana", "Bo"]);
    assert_eq!(turns_text(&mut app), None);
    act(&mut app, PartyAction::Toggle(1));
    assert_eq!(turns_text(&mut app).as_deref(), Some("Turns: One at a time"));
}

#[test]
fn the_default_follows_the_gamepads_until_someone_chooses() {
    let mut app = party_app(&["Ana", "Bo"]);
    act(&mut app, PartyAction::Toggle(1));
    let focus = focused(&mut app);
    let pads = [(); 2].map(|_| app.world_mut().spawn(Gamepad::default()).id());
    app.update();
    assert_eq!(turns_text(&mut app).as_deref(), Some("Turns: Bumping"));
    assert_eq!(focused(&mut app), focus, "the list wasn't rebuilt");
    act(&mut app, PartyAction::Turns);
    assert_eq!(turns_text(&mut app).as_deref(), Some("Turns: One at a time"));
    act(&mut app, PartyAction::Turns);
    app.world_mut().despawn(pads[0]);
    app.update();
    assert_eq!(turns_text(&mut app).as_deref(), Some("Turns: Bumping"), "chosen");
}

#[test]
fn the_party_gets_the_order_shown() {
    let mut app = party_app(&["Ana", "Bo"]);
    act(&mut app, PartyAction::Toggle(1));
    act(&mut app, PartyAction::Turns);
    act(&mut app, PartyAction::TeeOff);
    assert_eq!(app.world().resource::<Party>().order, TurnOrder::Bumping);
}

#[test]
fn alone_its_never_bumping() {
    let mut app = party_app(&["Ana", "Bo"]);
    act(&mut app, PartyAction::Toggle(1));
    act(&mut app, PartyAction::Turns);
    act(&mut app, PartyAction::Toggle(1));
    act(&mut app, PartyAction::TeeOff);
    assert_eq!(app.world().resource::<Party>().order, TurnOrder::OneAtATime);
}
```

  In `every_other_screen_fits`, press Turns until it shows the longer text before the "Party" check.

- [ ] **Step 2: Run them.** Expected: doesn't compile (`PartyAction::Turns`).
- [ ] **Step 3: Implement.** The button goes in the footer before Tee off, with `ButtonRole::Menu`. One system sets its text only when it differs. The order shown when Tee off is pressed is kept through the question about controllers.
- [ ] **Step 4: Run** `… menu::` Expected: PASS at all three sizes.
- [ ] **Step 5: Commit** `feat(menu): choose the turn order for putt`

---

### Task 6: Whose ball is whose

**Files:** Modify `src/party.rs`, `src/ball.rs`, `src/minigames/putt/mod.rs`, `src/minigames/putt/hud.rs`, `src/menu/layout_tests.rs`.

**Interfaces — Produces:**
- `party::COLOURS: [Color; MAX_PLAYERS]`: sRGB bytes (235, 80, 60), (60, 120, 235), (245, 200, 40), (160, 80, 210).
- `ball::BallColour(pub usize)`, an index into `COLOURS`. `place_ball` spawns it in the ball's bundle, so `dress_ball` can read it. Without one, a ball is red.
- `hud::Swatch(pub usize)`: marks a round 14-unit node filled with that player's colour.

- [ ] **Step 1: Write the failing tests**

```rust
// ball.rs, with `ball_assets_plugin` and asset types but no renderer
#[test]
fn each_colour_has_its_own_material() {
    let looks = dressed(&[None, Some(0), Some(1), Some(2), Some(3)]); // material ids
    assert_eq!(looks[0], looks[1], "red is the usual ball");
    assert_eq!(looks.iter().collect::<HashSet<_>>().len(), 4);
}

// putt tests
#[test]
fn the_turn_line_shows_the_players_colour() {
    let mut app = course(SHARED);
    assert_eq!(turn_swatch(&mut app), Some(0));
    ace(&mut app);
    app.world_mut().trigger(TakeTurn);
    app.update();
    app.update();
    assert_eq!(turn_swatch(&mut app), Some(1));
    assert_eq!(turn_swatch(&mut practice()), None, "alone there's nothing to tell apart");
}

#[test]
fn the_scorecard_shows_everyones_colour() {
    let mut app = course(SHARED);
    ace(&mut app);
    ace(&mut app);
    assert_eq!(card_swatches(&mut app), [0, 1]);
}
```

  In `putt_scorecards_fit`, change the text size it assumes from 26 to 24, and use four players.

- [ ] **Step 2: Run them.** Expected: doesn't compile; the layout test FAILS on height once the swatches are in at size 26.
- [ ] **Step 3: Implement.** The scorecard's text goes from 26 to 24, which makes room for the swatches on a phone held upright. The heading and par lines get an empty node of the same width, so the columns still line up.
- [ ] **Step 4: Run** `… ball:: putt:: layout` Expected: PASS.
- [ ] **Step 5: Commit** `feat(putt): a colour for each player`

---

### Task 7: Trials, a real look, and the docs

**Files:** Create `src/machines/trials/bumping.rs`. Modify `src/machines/trials/mod.rs`, `README.md`, `docs/backlog.md`, `docs/superpowers/specs/2026-12-22-putt-design.md`.

**Interfaces — Consumes:** everything above; `volley` and `Course` from the trials.

- [ ] **Step 1: Write the bump trial.** `every_shot_at_another_ball` (`#[ignore]`, like the others): on each of the seven holes, a ball lies 1 m, 3 m and 6 m from the tee towards the cup (only where there's ground), and the putted ball hits it at 3.5 m/s and `MAX_SPEED`, straight on and 0.5 and 0.9 of a ball's radius off centre to either side. Compare with the same putt without the other ball. Count a ball as "off because of the bump" if it leaves the course and the putt alone didn't.

  Assert: at most 1 in 100 strokes per hole are off because of the bump; no ball is `Endless`.

- [ ] **Step 2: Write the whole-game trial.** `every_shot_in_a_bumping_game` (`#[ignore]`): the real `PuttPlugin` and physics, four players, Bumping, each hole once. Every turn aims at the cup with a fixed-seed error of up to 0.3 rad and a random power, so failures repeat.

  Assert: every turn ends within 100 simulated seconds; every hole reaches the scorecard; no two balls overlap when a turn starts; strokes only ever go up for the player who putted.

- [ ] **Step 3: Run each hole's trials in parallel**, one process per filter, on at most half the cores. Expected: PASS. If too many balls leave a hole, lower `BallBounce` first (not below 0.7); don't raise walls without asking the owner.
- [ ] **Step 4: Run the old trials.** `nur trials` Expected: PASS with the same results as before; one ball alone must behave exactly as it did.
- [ ] **Step 5: Try it in the browser** at 390×844 and 844×390 with a wasm release build: two players, both orders, by touch. Check the Turns button, "Pass to …" after each stroke, both colours, a real bump, the camera facing the cup, and the scorecard. Expected: no console errors. Take a screenshot of two balls on a green and one of the scorecard.
- [ ] **Step 6: Update the docs.** README's Putt section: both orders, the default, bumped balls. Putt design: part 3 points to its own design. Backlog: strike what this fixes, and add pickups with temporary effects (such as a hop) as the next feature.
- [ ] **Step 7: Full check, in parallel:** the lib suite; clippy `--all-targets --all-features -- -D warnings`; `cargo fmt --check`. Expected: all clean.
- [ ] **Step 8: Commit** `test(putt): bumping trials on every hole` and `docs: bumping balls`
