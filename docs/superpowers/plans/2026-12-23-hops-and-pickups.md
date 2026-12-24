# Hops and Pickups Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every ball can hop, in Original and putt, and Original gets two pickups to hold and spend: double hop, and a boost with a glowing ribbon.

**Architecture:** Abilities are components on a ball, in a new `src/abilities/` module that knows nothing about mini-games. Each mini-game decides when a press counts and passes it to the ball. `src/actions.rs` turns keys, pads and on-screen buttons into presses; `src/action_hud.rs` draws the buttons and the status line and tells `actions` where the buttons are, as putt's `CancelZone` does.

**Tech Stack:** Rust, Bevy 0.20.1, avian3d 0.8, bevy_trenchbroom 0.16.

**Spec:** `docs/superpowers/specs/2026-12-23-hops-and-pickups-design.md`

## Global Constraints

- Hop: 0.5 m (`HOP_SPEED` = √(2·9.81·0.5) ≈ 3.13 m/s), from solid ground only. It *sets* the upward speed unless that's already higher, and leaves sideways speed alone. 0.1 s grace before landing and after leaving an edge. One press is never two hops.
- Putt: 2 hops per player per hole, free, not given back. Only the current player's own ball, while it rolls from their putt, and not in a machine's grip.
- Pickups: Original only. One held; with full hands it stays put. No spending while an effect runs. Back after 10 s. A new attempt starts empty.
- Double hop: 10 s, one mid-air hop per flight. Boost: 1 s, about 5 m/s in all, towards the tilt, else the way it rolls, else the way the camera faces. Ribbon: fades over 0.4 s.
- Keyboard Space / F; gamepad South / West; touch bottom right / bottom left. Touch buttons act on press.
- No hopping, spending, effect time or pickup return while a `CalibrationCountdown` exists.
- The first half second of Original's results ignores button presses.
- The four current levels, all putt holes, star times, top tens and the save format don't change.
- Sizes to check: 390×844, 844×390, 1280×720.
- Comments teach Bevy concepts, as in the rest of the code. No new dependencies.
- Commits are conventional and end with the co-author line. Never commit `.claude/`; add files by name.
- Tests: `cargo test --lib --target-dir /c/dev/bevy-ball/target <filter>`. Clippy uses `/c/dev/bevy-ball/target/clippy`. "Suite" below means the first command with no filter: expect 0 failed.

## Review Focus

- A finger holds the camera drag in putt (or a second finger taps Hop): the hop works and the camera doesn't jump. (Task 7)
- A hop lands a putt ball somewhere it was never meant to be, such as on a wall, a tunnel's lid or behind the windmill: it can still be putted away. (Task 7)
- The player spends a pickup while touching the next one: the freed hand takes it, though the ball never stopped touching it. (Task 3)
- Retry, Next or Menu in the middle of a boost: no effect, ribbon or held pickup carries over. (Tasks 4 and 5)
- A phone player with a Bluetooth gamepad switches between touch and pad mid-run: the buttons follow, and a hidden button can't be pressed. (Tasks 2 and 6)

## Files

| File | Responsibility |
|------|----------------|
| `src/abilities/mod.rs` (new) | The plugin; `running` run condition |
| `src/abilities/hop.rs` (new) | `Hopper`: timing, ground, the hop itself |
| `src/abilities/pickup.rs` (new) | `Holding`, taking, spending, coming back, the look of pickups |
| `src/abilities/boost.rs` (new) | `Boost`: direction and push |
| `src/abilities/ribbon.rs` (new) | The streak |
| `src/actions.rs` (new) | `Controls`, `ActionZones`, `ActionInput` |
| `src/action_hud.rs` (new) | On-screen buttons and status line |
| `src/level/entities.rs`, `mod.rs`, `validate.rs` | The `pickup` entity |
| `src/minigames/original/mod.rs` | When presses count; what stops with the run |
| `src/minigames/putt/{mod,round,aim}.rs` | Two hops each; touches on Hop |
| `src/ui.rs`, `src/hud.rs` | `PressGuard` on the results |
| `src/icons.rs`, `assets/fonts/` | Three icons |
| `tools/levels/original/0{5,6,7}_*.nu`, `.map`s, `set.ron` | New levels |
| `src/machines/trials/{mod,original,hops}.rs` | Trials |

---

### Task 1: A ball that hops

**Files:** Create `src/abilities/mod.rs`, `src/abilities/hop.rs`. Modify `src/lib.rs`, `src/ball.rs` (`Ball` gets `#[require(Hopper)]`; `tests::physics_app_with` adds `AbilitiesPlugin`).

**Interfaces — Produces:**
- `abilities::AbilitiesPlugin`, added in `GamePlugin`.
- `hop::{HOP_SPEED: f32, GRACE: f32 = 0.1}`.
- `hop::Hopper` (Component, Default, private fields), `Hopper::press(&mut self)`, `Hopper::step(&mut self, on_ground: bool, double: bool, dt: f32) -> bool` (whether to hop now).
- `hop::Hopped { ball: Entity }` (EntityEvent), triggered once for each hop.
- `hop::HopSystems` (SystemSet) in `FixedUpdate`.
- `DoubleHop { left: f32 }` (Component) is defined here too; Task 3 gives it out.

The timing, which the tests below don't fully determine:

```rust
pub fn step(&mut self, on_ground: bool, double: bool, dt: f32) -> bool {
    // Contacts are a step old, so just after a hop the ball still seems to touch the ground.
    if on_ground && self.rising <= 0.0 {
        self.ground = GRACE;
        self.air_hops = 1;
    }
    let from_ground = self.ground > 0.0;
    let hop = self.wanted > 0.0 && (from_ground || (double && self.air_hops > 0));
    if hop {
        if !from_ground { self.air_hops = 0; }
        (self.wanted, self.ground, self.rising) = (0.0, 0.0, GRACE);
    } else {
        self.wanted -= dt; self.ground -= dt; self.rising -= dt;
    }
    hop
}
```

Ground: with Avian's `Collisions::collisions_with(ball)`, skip pairs whose other collider is a `Sensor`; a manifold counts if its normal, turned to point from the other thing to the ball (`normal` points from collider 1 to 2), has `y > 0.5`, and a point has `penetration > -0.02`. The system takes `If<Collisions>`-style optional access so apps without physics still run.

- [ ] **Step 1: Write failing unit tests of `Hopper`** (dt = 1/64)

```rust
#[test] fn a_press_on_the_ground_hops_once()   // press; step(true) is true; 20 more step(true) are all false
#[test] fn a_press_just_before_landing_counts() // press; 5 × step(false) false; step(true) true
#[test] fn an_early_press_is_forgotten()        // press; 8 × step(false); step(true) false
#[test] fn a_press_just_after_an_edge_counts()  // step(true); 5 × step(false); press; step(false) true
#[test] fn a_late_press_after_an_edge_does_nothing() // step(true); 8 × step(false); press; step(false) false
#[test] fn no_second_hop_from_old_contacts()    // press, step(true) true; press, step(true) false
#[test] fn double_hops_once_in_the_air()        // hop; 20 × step(false, double); press → true; 10 steps; press → false; land; 1 step; press → true
```

- [ ] **Step 2: Write failing physics tests** (`physics_app`, a ball on a 40 m floor)

```rust
#[test] fn a_hop_is_half_a_metre()       // highest rise is within 0.45..0.55
#[test] fn a_hop_keeps_its_way()         // at 3 m/s along X: x-speed 0.2 s after the hop is within 0.1 of before
#[test] fn walls_are_not_ground()        // ball falling beside a wall and pressed against it: a press doesn't raise it
#[test] fn sensors_are_not_ground()      // ball falling through a Sensor slab: same
#[test] fn pressing_wildly_never_stacks() // a press every update for 3 s: never above 0.55 m, counted `Hopped` ≥ 3
```

- [ ] **Step 3:** Run `… abilities::hop`. Expected: compile errors (`Hopper` not found).
- [ ] **Step 4:** Implement `hop.rs`: `linear_velocity.y = linear_velocity.y.max(HOP_SPEED)` when `step` says so, then trigger `Hopped`.
- [ ] **Step 5:** Run `… abilities::hop`, then the suite. Expected: PASS, 0 failed.
- [ ] **Step 6:** Commit `feat(abilities): balls can hop`.

### Task 2: Pressing hop in Original

**Files:** Create `src/actions.rs`. Modify `src/lib.rs`, `src/minigames/original/mod.rs`.

**Interfaces — Consumes:** `Hopper::press`. **Produces:**
- `actions::Controls { #[default] Keyboard, Gamepad, Touch }` (Resource). The last kind of device used. A key press → `Keyboard`; a pad button press → `Gamepad`; a touch start, or `MotionReading::touch_screen` turning true → `Touch`. The mouse changes nothing.
- `actions::ActionZones { hop: Option<Rect>, spend: Option<Rect> }` (Resource, logical pixels; `None` = not on screen).
- `actions::ActionInput { hop: bool, spend: bool }` (Component, required by `Player`): pressed this frame, by the player's `InputSource`. `KeyboardMouse` and `MotionSensor` both read keyboard, first gamepad and zones; `Gamepad(e)` reads only that pad.
- `actions::pressed_in(zone: Option<Rect>, touches: Option<&Touches>, mouse: Option<&ButtonInput<MouseButton>>, windows: &Query<&Window, With<PrimaryWindow>>) -> bool`: any finger or the mouse pressed inside it this frame.
- `actions::ActionSystems` (SystemSet): `PreUpdate`, after `InputSystems`.

- [ ] **Step 1: Write failing tests** in `actions.rs`

```rust
#[test] fn controls_follow_the_last_device()     // key → Keyboard, pad button → Gamepad, touch → Touch, mouse click leaves Touch
#[test] fn touch_screens_start_with_touch()      // MotionReading.touch_screen = true, no input → Touch
#[test] fn space_and_f_are_pressed_once()        // true on the press frame, false the next while held
#[test] fn south_and_west_on_the_right_pad()     // Gamepad(a) ignores pad b
#[test] fn a_second_finger_can_press()           // finger 1 held elsewhere, finger 2 starts in the hop zone → hop
#[test] fn a_hidden_button_cannot_be_pressed()   // zone None, touch there → no hop
#[test] fn motion_players_can_press()            // InputSource::MotionSensor, touch in zone → hop
```

- [ ] **Step 2: Write failing tests** in `original/mod.rs`

```rust
#[test] fn a_press_reaches_the_players_ball()  // Running: after the press and one update, a Hopper on ground hops (observe Hopped via a physics app)
#[test] fn no_hops_while_calibrating_or_over() // with CalibrationCountdown, and in Results: none
```

- [ ] **Step 3:** Run `… actions` and `… original`. Expected: compile errors.
- [ ] **Step 4:** Implement. Original's `pass_on_presses` runs in `PreUpdate` after `ActionSystems`, only in `OriginalPhase::Running` without a `CalibrationCountdown`, and presses the `Hopper` of each ball whose `Ball::player` pressed.
- [ ] **Step 5:** Run both filters, then the suite. Expected: PASS.
- [ ] **Step 6:** Commit `feat(original): hop with a key, a pad or a touch`.

### Task 3: Pickups and double hop

**Files:** Create `src/abilities/pickup.rs`. Modify `src/level/{entities,mod,validate}.rs`, `src/minigames/original/mod.rs`.

**Interfaces — Produces:**
- `level::PickupKind { #[default] DoubleHop, Boost }`. Implement `FgdType` by hand: the derive would name the values after the variants, and maps say `double_hop` and `boost`.
- `level::Pickup { kind: PickupKind }`: `#[point_class(base(Transform, Visibility), color(80 200 255), size(-16 -16 -16, 16 16 16))]`, registered in `LevelPlugin`.
- `pickup::{PICKUP_RADIUS: f32 = 0.3, RETURN_SECS: f32 = 10.0, DOUBLE_HOP_SECS: f32 = 10.0}`.
- `pickup::Holding(pub PickupKind)` (Component on a ball).
- `pickup::Away { left: f32 }` (Component on a taken pickup; hidden meanwhile).
- `pickup::Spend { ball: Entity }` (EntityEvent). Ignored with nothing held or an effect running.
- `pickup::effect_left(double: Option<&DoubleHop>, boost: Option<&Boost>) -> Option<f32>`. (`boost::Boost { left: f32 }` is defined in this task, does nothing until Task 4, and is inserted on spending a boost.)
- `abilities::paused(…) -> bool`: true while a `CalibrationCountdown` exists; effects, `Away` and taking stop.

Taking goes by distance every frame (`≤ BALL_RADIUS + PICKUP_RADIUS`), not by contact events: those only say when touching *starts*, which misses a pickup you're already on when it returns or your hands come free. Pickups therefore need no collider. State lives on the ball, so a new ball starts empty.

- [ ] **Step 1: Write failing tests** in `pickup.rs` (no physics; `ManualDuration` 0.1 s)

```rust
#[test] fn touching_takes_it()                 // Holding(DoubleHop), Away, Visibility::Hidden
#[test] fn full_hands_leave_it()               // Holding(Boost) kept, second pickup not Away
#[test] fn it_comes_back()                     // still Away at 9.8 s, back and visible at 10.2 s
#[test] fn a_freed_hand_takes_what_it_touches() // on a second pickup all along; Spend → holds the second
#[test] fn spending_starts_the_effect()        // DoubleHop{left≈10}, nothing held; gone after 10.2 s
#[test] fn no_spending_during_an_effect()      // DoubleHop running, Holding(Boost): Spend → still held
#[test] fn nothing_runs_while_calibrating()    // effect and Away keep their time
#[test] fn two_balls_cannot_share_one()        // both in reach in one frame: exactly one holds it
```

and in `level`:

```rust
#[test] fn pickup_kinds_read_from_maps() // fgd_parse("double_hop"), ("boost"); "jetpack" is an error; round trip via fgd_to_string_unquoted
```

- [ ] **Step 2:** Run `… pickup`. Expected: compile errors.
- [ ] **Step 3:** Implement. In `validate.rs`, each `pickup`'s `kind` (if given) must parse. In Original, `ActionInput::spend` triggers `Spend` under the same conditions as hopping, and pickups are only taken while Running. A pickup looks like a turning 0.3 m gem in its own colour: blue for double hop, orange for boost.
- [ ] **Step 4:** Run `… pickup`, then the suite. Expected: PASS.
- [ ] **Step 5:** Commit `feat(original): pickups to hold and spend, starting with a double hop`.

### Task 4: Boost

**Files:** Create `src/abilities/boost.rs`.

**Interfaces — Produces:** `boost::{BOOST_SECS: f32 = 1.0, BOOST_ACCEL: f32 = 7.0}` (a rolling ball turns 5/7 of a push into speed: 5 m/s); `boost::boost_way(tilt: Vec2, yaw: f32, velocity: Vec3) -> Vec3` (level, length 1). Tilt counts above zero (it has its dead zone already), velocity above 0.5 m/s.

- [ ] **Step 1: Write failing tests**

```rust
#[test] fn boosts_towards_the_tilt()      // tilt X, yaw 0, rolling along -Z → +X
#[test] fn boosts_the_way_it_rolls()      // no tilt, velocity (0,-3,-2) → -Z, y = 0
#[test] fn boosts_the_way_the_camera_faces() // still, yaw π/2 → -X
#[test] fn a_boost_adds_about_five()      // physics, on a floor, untilted from rest: speed after it is 4.0..6.0
#[test] fn it_works_in_the_air()          // falling freely: gains more than 4 m/s sideways, y-speed as without
#[test] fn a_new_ball_isnt_boosted()      // boosting, then RetryLevel and the level ready: no Boost, no Holding
```

- [ ] **Step 2:** Run `… boost`. Expected: FAIL.
- [ ] **Step 3:** Implement in `FixedUpdate` with Avian's `Forces::apply_linear_acceleration`, as `machines/river.rs` does. Yaw comes from the player's `PlayerCamera`.
- [ ] **Step 4:** Run `… boost`, then the suite. Expected: PASS.
- [ ] **Step 5:** Commit `feat(abilities): boost`.

### Task 5: The ribbon

**Files:** Create `src/abilities/ribbon.rs`. Modify `src/minigames/original/mod.rs` (leaving and `restart` despawn ribbons).

**Interfaces — Produces:** `ribbon::{RIBBON_SECS: f32 = 0.4}`; `ribbon::Ribbon { ball: Entity, trail: VecDeque<(Vec3, f32)> }` (place and age, newest first); `ribbon::strip(trail: &[(Vec3, f32)], eye: Vec3) -> (Vec<[f32; 3]>, Vec<[f32; 4]>)`: two points per place, either side of the path and square to the view, 0.4 m apart at the ball narrowing to 0 with age; colour from white-hot through orange, alpha 1 → 0.

- [ ] **Step 1: Write failing tests**

```rust
#[test] fn a_strip_narrows_and_fades()     // 3 places aged 0, 0.2, 0.4: widths 0.4, 0.2, 0; alphas 1, 0.5, 0
#[test] fn a_strip_faces_the_eye()         // every cross piece is square to the path and to the view, within 1e-4
#[test] fn a_still_ball_has_no_nans()      // three equal places: all finite
#[test] fn it_outlives_the_boost_briefly() // Boost removed: ribbon there after 0.2 s, gone after 0.5 s
#[test] fn it_outlives_its_ball()          // ball despawned mid-boost: no panic, gone after 0.5 s
#[test] fn leaving_the_game_removes_it()
```

- [ ] **Step 2:** Run `… ribbon`. Expected: FAIL.
- [ ] **Step 3:** Implement. An observer on `Add<Boost>` spawns it. One `Mesh` (`TriangleStrip`, position + colour), rewritten in place each frame in `Update` after the camera's `chase`. Material: unlit, `AlphaMode::Blend`, no culling. The entity has `NotShadowCaster` and `NoFrustumCulling` (its bounds change every frame). Without mesh assets (headless tests) only the trail is kept.
- [ ] **Step 4:** Run `… ribbon`, then the suite. Expected: PASS.
- [ ] **Step 5:** Commit `feat(abilities): a boosted ball leaves a glowing ribbon`.

### Task 6: Buttons, status and results

**Files:** Create `src/action_hud.rs`. Modify `src/icons.rs`, `src/ui.rs`, `src/hud.rs`, `assets/fonts/MesloLGS-bevy-ball.ttf`.

**Interfaces — Produces:**
- `icons::{HOP, DOUBLE_HOP, BOOST}`: `\u{f0737}` (`md-arrow_up_bold`), `\u{f013f}` (`md-chevron_double_up`), `\u{f0238}` (`md-fire`).
- `action_hud::ActionStatus { hop: Option<HopStatus>, held: Option<Option<PickupKind>>, effect: Option<f32> }` (Resource), written by the mini-game each frame. `hop: None` = no hop button now; `HopStatus { left: Option<u32> }`, where `None` is unlimited. `held: None` = this game has no pickups.
- `action_hud::hint(controls: Controls, status: &ActionStatus) -> String`.
- `ui::PressGuard(pub f32)` (Resource, seconds): while above 0, buttons made by `tap_button_with` ignore `Activate`.

- [ ] **Step 1:** Add the icons, then make the font with the environment in the main folder: `/c/dev/bevy-ball/tools/fonts/.venv/Scripts/python.exe tools/fonts/subset.py /c/dev/bevy-ball/tools/fonts/.venv/MesloLGSNerdFontPropo-Regular.ttf src/icons.rs assets/fonts/MesloLGS-bevy-ball.ttf`. Run `… icons font`. Expected: PASS (a test checks the font has exactly `ALL`).
- [ ] **Step 2: Write failing tests**

```rust
#[test] fn hints_name_the_right_button()
// Keyboard, Original, nothing held: "Space: hop"
// Keyboard, holding boost: "Space: hop    F: <BOOST>"
// Gamepad, same: "A: hop    X: <BOOST>"
// effect 6.4 s left, nothing held: "Space: hop    7 s"
// putt, 2 left / 1 left / 0 left: "Space: hop (2 left)", "Space: hop (1 left)", "No hops left"
// Touch: "" (the buttons say it)
#[test] fn buttons_only_with_touch()       // Controls::Keyboard: hidden, zones None. Touch: both visible, zones Some
#[test] fn buttons_fit_and_stay_apart()    // at 390×844, 844×390, 1280×720, laid out as in menu/layout_tests: both zones inside the window, ≥ 24 px from its edges, ≥ 72 px each way, not over each other nor over Menu/Calibrate/coins
#[test] fn mashing_hop_keeps_the_results() // win; Space on a focused Next 0.1 s later does nothing; at 0.7 s it goes on
#[test] fn a_held_key_doesnt_skip_results() // Space held from before the win until 1 s after: still at the results
```

- [ ] **Step 3:** Run `… action_hud` and `… hud`. Expected: FAIL.
- [ ] **Step 4:** Implement. Round, see-through buttons, bottom right (Hop, with hops left in putt) and bottom left (Spend: the held icon, or a dim empty ring; the seconds left while an effect runs). They only look like buttons: a system copies their places to `ActionZones`, in logical pixels, as `show_cancel` does. The status line sits at the bottom centre. `hud.rs` sets `PressGuard(0.5)` on entering `Results`.
- [ ] **Step 5:** Run both filters, then the suite. Expected: PASS.
- [ ] **Step 6:** Commit `feat(hud): hop and pickup buttons for touch, and what you hold`.

### Task 7: Hopping in putt

**Files:** Modify `src/minigames/putt/{round,mod,aim}.rs`, `src/minigames/putt/tests.rs`. Create `src/minigames/putt/tests/hops.rs`, `src/machines/trials/hops.rs`.

**Interfaces — Consumes:** `Hopper::press`, `Hopped`, `ActionZones`, `pressed_in`, `ActionStatus`. **Produces:**
- `round::HOPS: u32 = 2`; `Round::hops_left(&self, player: usize) -> u32`; `Round::hop(&mut self, player: usize)`. Full again after `next_hole` and `restarted`.
- `Flow::may_hop(&self, member: usize) -> bool`: phase Rolling, `member` is current and unfinished, has hops left, and their ball has no `Pushed`, isn't `held` or at rest, and has no `Lie` that is `putt_over` or `put_back > 0`.

A hop is counted when `Hopped` arrives, not when it's pressed, so a press in the air costs nothing.

- [ ] **Step 1: Write failing tests** in `round.rs` and `tests/hops.rs` (both orders where marked ×2)

```rust
#[test] fn each_player_has_two_hops_a_hole()    // round: 2 → 1 → 0; the other player still 2; next_hole and restarted → 2
#[test] fn hops_only_while_your_putt_rolls()    // ×2: not Aiming, Handover or Scorecard
#[test] fn the_putting_press_doesnt_hop()       // Space putts; still 2 hops, no Hopped
#[test] fn a_press_that_does_nothing_is_free()  // ball in the air, pressed too early: still 2
#[test] fn two_hops_then_none()                 // ×2: third press: no Hopped, 0 left
#[test] fn hops_are_not_given_back()            // hop, off the course, putt again: 1 left
#[test] fn pushed_and_bumped_balls_cant_hop()   // Pushed (one at a time); putt_over and put_back (bumping)
#[test] fn only_the_current_players_device()    // Bo's pad pressed on Ana's turn: nothing
#[test] fn hopping_costs_no_stroke()            // ×2
#[test] fn a_finger_on_hop_doesnt_turn_the_camera() // touch starts in the zone and moves 200 px: yaw unchanged, hop pressed
#[test] fn hop_works_during_a_camera_drag()     // finger 1 drags, finger 2 taps Hop: hop, and the drag carries on
```

- [ ] **Step 2:** Run `… putt`. Expected: compile errors.
- [ ] **Step 3:** Implement. Presses come from `aim::Devices` (so whose turn it is decides the device) and the hop zone, not in the frame the phase changed. `Devices::pointer` skips touches that start on the hop zone.
- [ ] **Step 4:** Run `… putt`, then the suite. Expected: PASS.
- [ ] **Step 5: Write the trial** `every_shot_with_hops` (`#[ignore]`, runs under `nur trials`): on all 7 holes, from the tee in 12 directions at 3.5 m/s and full power, hopping at 0.3 s and again at 1.0 s, via `volley`. It fails on `End::Endless`. For each `End::Rest`, a full-power putt in at least one of 8 directions must move the ball over 1 m. Print the count of each ending per hole.
- [ ] **Step 6:** Run `cargo test --lib --target-dir /c/dev/bevy-ball/target every_shot_with_hops -- --ignored --nocapture`. Expected: PASS. If a ball gets trapped, treat falling into that spot as off the course by adding a `fall_zone` there, and rerun that hole's own trials.
- [ ] **Step 7:** Commit `feat(putt): two hops per player on every hole`.

### Task 8: Three levels

**Files:** Create `tools/levels/original/{05_hop_to_it,06_double_up,07_long_jump}.nu` and their `.map`s, `src/machines/trials/original.rs`. Modify `assets/levels/original/set.ron`, `src/machines/trials/mod.rs` (`Course::new` becomes a caller of `Course::load(kind: MiniGameKind, file: &str)`).

Starting layouts (map units; the course runs along +X, floors are 16 thick, side walls 16 high unless said, `fall_zone` as in the other levels, start at `64 0 8`):

| Level | Ground (x from–to, y ±) | Trick | Coins | Goal (x) |
|---|---|---|---|---|
| Hop To It | 0–320, 416–736, 864–1184, ±128 | two gaps, 1.5 m and 2 m | `200 -80 16`, `368 0 40`, `576 80 16`, `800 0 40` | 1088–1136 |
| Double Up | 0–448 at z 0, ±160; 448–832 at z 51, ±128 | the 0.8 m ledge; `double_hop` at `224 0 16` | `128 -112 16`, `128 112 16`, `560 -80 67`, `700 80 67` | 752–800 |
| Long Jump | 0–256, 544–928, ±128, wall at the far end | a 4.5 m gap; `boost` at `128 0 16` | `160 -96 16`, `160 96 16`, `720 -64 16`, `720 64 16` | 832–880 |

All: `coins_required: 3`, `stars.coins: 4`, `time_limit: 45.0`.

- [ ] **Step 1: Write failing trials** in `trials/original.rs` (`#[ignore]`, names starting `every_shot_` so `nur trials` runs them). A scripted player holds full forward tilt from several places on the first platform, and presses hop (and spends) at every 0.05 s of the approach.

```rust
fn every_shot_at_the_gaps()   // never across without a hop; across with one from ≥ 4 consecutive press times (0.2 s), each gap
fn every_shot_at_the_ledge()  // never up with single hops, however timed; up with double hop from ≥ 4 consecutive times
fn every_shot_at_the_long_jump() // never across without the boost, hop included; across with boost and hop from ≥ 4 consecutive times
```

- [ ] **Step 2:** Run them (`every_shot_at_the -- --ignored --nocapture`). Expected: FAIL (no such map).
- [ ] **Step 3:** Write the scripts, make the maps (`nur levels`, then `git status` must show only the three new maps), add the `set.ron` entries.
- [ ] **Step 4:** Run the trials. If one fails, move the gap or ledge in steps of 8 units, never the physics (the ledge stays within 48–56). Expected: PASS.
- [ ] **Step 5:** Star times: let the script finish each level with all its coins where it can, or estimate the path at 3 m/s; with `t` that time, `time_hard = 45 − 1.5t` and `time = 45 − 2.5t`, to the nearest whole second. Say in the pull request that they need playing.
- [ ] **Step 6:** Run `… validate`, `… menu` (the level page now has 7 buttons: the layout tests must cover it at all three sizes), then the suite. Expected: PASS.
- [ ] **Step 7:** Commit `feat(levels): Hop To It, Double Up and Long Jump`.

### Task 9: Docs and the whole game

**Files:** Modify `README.md` (Controls, the mini-games' text, the `pickup` entity), `docs/backlog.md` (close "next feature"; add holding several pickups or unlocking abilities as an idea **(owner)**).

- [ ] **Step 1:** Write the docs. Commit `docs: hops and pickups`.
- [ ] **Step 2:** In parallel: the suite, clippy (silent), `cargo fmt --check`.
- [ ] **Step 3:** `nur trials`. Expected: every trial passes, the old ones too. (The one-ball trials haven't run since bumping's last fixes.)
- [ ] **Step 4:** Build the web version, copy it to `C:/dev/bevy-ball/wasm` and drive it by touch with `.superpowers/drive.mjs`, at 390×844 and 844×390. In Original: hop, take and spend both pickups, see the ribbon, win, and mash hop into the results. In putt: use both hops in each turn order, and turn the camera while the ball rolls. Take screenshots, and expect no console errors other than 404s for `.meta`.
- [ ] **Step 5:** One fresh-context review of the branch, then one pass of fixes, test first.
