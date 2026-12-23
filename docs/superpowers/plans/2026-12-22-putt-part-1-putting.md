# Putt part 1 (putting) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A playable three-hole putt course for 1 to 4 players taking turns, with scores, stars and saves.

**Architecture:** Putt is a second `MiniGameKind` with its own plugin and phases. Its rules (`round.rs`) and shot math (`shot.rs`) are plain Rust with no ECS; thin systems connect them to physics, input and UI. Who's playing and on which device lives in `src/party.rs`, outside putt.

**Tech Stack:** Rust, Bevy 0.20.1, avian3d 0.8, bevy_trenchbroom 0.16, nushell level scripts.

**Spec:** `docs/superpowers/specs/2026-12-22-putt-design.md` (part 1 only; machines and bumping get their own plans)

## Global Constraints

- Strokes: each shot counts 1. Off the course: back to where it was hit from, plus 1. Not at rest after 30 s: back with no extra stroke. After 10 strokes the hole ends with a score of 10.
- You can only putt when your ball is at rest. Lowest total wins; ties share the win.
- A player finishes the hole, then the next one plays it. The starting player moves along by one each hole.
- 1 to 4 players. Stars: sink it; make par; beat par.
- Part 3 puts every ball on the course: putt code finds balls by `PuttBall { member }` and never uses `.single()` on balls.
- No tilt and no phone motion in putt. Existing saves load unchanged. "Original" plays exactly as before.
- Original art and holes only. Comments teach the Bevy concept at hand, as in the existing code.
- UI text is ASCII (the built-in font has no star or arrow glyphs).
- Never commit `.claude/` or `examples/water_wheel.rs`. Add files by name, never `git add -A`. Don't push.
- Before each commit: `cargo fmt`, `cargo test --lib`, `cargo clippy --all-targets -- -D warnings`.
- Commit messages end with `Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>`.

## Review Focus

1. A drag that ends off the canvas, or a touch the browser cancels: no shot is fired. (Task 6)
2. A controller unplugged mid-turn: the turn goes on with any connected device. (Tasks 4, 6)
3. The press that dismisses "Pass to Bo" doesn't also shoot. (Task 7)
4. A ball that stops, falls and sinks close together: sinking wins and is scored once. (Tasks 2, 7)
5. Quitting mid-round, then playing "original" or a new round: no leftover party, ball or score, and tilt works again. (Tasks 5, 7)

---

### Task 1: Level rules per mini-game

**Files:** Modify `src/level/mod.rs`, `src/level/validate.rs`, `assets/levels/original/set.ron`, `src/minigames/original/mod.rs`, `src/menu/level_select.rs`, `src/menu/stats.rs`, and the tests that build a `LevelEntry`.

**Interfaces — Produces:**
```rust
pub struct LevelEntry { pub file: String, pub title: String, pub rules: LevelRules }
pub enum LevelRules { Tilt(TiltRules), Putt { par: u32 } }   // Deserialize
pub struct TiltRules { pub time_limit: f32, pub coins_required: u32, pub stars: StarGoals }
impl LevelEntry { pub fn tilt(&self) -> Option<&TiltRules>; pub fn par(&self) -> Option<u32>; }
```

- [ ] **Step 1:** Save the Blender work first, without touching the working tree: with a temporary `GIT_INDEX_FILE`, commit `models/`, `tools/models/`, `assets/models/`, `nurfile`, `.gitattributes` and `examples/water_wheel.rs` to a new local branch `putt-machines` (`git read-tree HEAD`, `git add <paths>`, `git write-tree`, `git commit-tree`, `git branch`). Expected: `git show --stat putt-machines` lists them; `git status` here is unchanged. These files stay out of part 1's commits.
- [ ] **Step 2:** Failing test in `src/level/mod.rs`:
```rust
#[test]
fn each_mini_game_has_its_own_rules() {
    let set: LevelSet = ron::from_str(r#"(levels: [
        (file: "a.map", title: "A", rules: Tilt((time_limit: 60.0, coins_required: 2,
            stars: (coins: 3, time: 48.0, time_hard: 53.0)))),
        (file: "b.map", title: "B", rules: Putt(par: 3)),
    ])"#).unwrap();
    assert_eq!(set.levels[0].tilt().unwrap().coins_required, 2);
    assert_eq!((set.levels[0].par(), set.levels[1].par()), (None, Some(3)));
    assert!(set.levels[1].tilt().is_none());
}
```
- [ ] **Step 3:** `cargo test --lib each_mini_game` fails to compile (`rules` unknown).
- [ ] **Step 4:** Add the types; convert `set.ron` (same values) and every user of the old fields. In `validate.rs`, match on `entry.rules`; the `Tilt` arm runs today's checks. `LevelEntry::test` keeps its values, now inside `Tilt`.
- [ ] **Step 5:** `cargo test --lib`: all pass, with no assertion values changed in existing tests.
- [ ] **Step 6:** Commit `refactor: give each mini-game its own level rules`.

### Task 2: The rules of a round

**Files:** Create `src/minigames/putt/mod.rs` (only `pub mod round;` for now), `src/minigames/putt/round.rs`. Modify `src/minigames/mod.rs` (`pub mod putt;`).

**Interfaces — Produces:**
```rust
pub const MAX_STROKES: u32 = 10;
pub struct HoleScore { pub strokes: u32, pub sunk: bool }           // Copy, PartialEq, Debug
pub enum Next { SamePlayer, Player(usize), HoleOver }               // after a ball comes to rest
pub struct Round { /* private */ }
impl Round {
    pub fn new(players: usize, pars: Vec<u32>) -> Self;             // both at least 1
    pub fn hole(&self) -> usize;  pub fn holes(&self) -> usize;  pub fn par(&self, hole: usize) -> u32;
    pub fn current(&self) -> usize;                                 // whose turn
    pub fn strokes(&self, player: usize) -> u32;                    // on this hole
    pub fn score(&self, player: usize, hole: usize) -> Option<HoleScore>;
    pub fn shoot(&mut self, player: usize);                         // +1
    pub fn fell(&mut self, player: usize);                          // +1, at most MAX_STROKES
    pub fn sink(&mut self, player: usize);                          // finishes the hole for them
    pub fn settle(&mut self, player: usize) -> Next;                // the ball is at rest (or back)
    pub fn next_hole(&mut self) -> bool;                            // false after the last hole
    pub fn total(&self, player: usize) -> u32;
    pub fn winners(&self) -> Vec<usize>;                            // lowest total; several on a tie
}
```
Every method taking a player ignores one who has finished the hole.

- [ ] **Step 1:** Failing tests, with these assertions:
  - `a_player_finishes_the_hole_before_the_next`: 2 players; `shoot(0); settle(0) == SamePlayer`; `shoot(0); sink(0); settle(0) == Player(1)`; player 1 sinks → `HoleOver`; scores 2 and 1, both sunk.
  - `the_starting_player_moves_along`: 3 players; `current()` at the start of holes 0..3 is 0, 1, 2, 0, and on hole 1 the order is 1, 2, 0.
  - `falling_costs_a_stroke`: `shoot(0); fell(0)` → `strokes(0) == 2`, `settle(0) == SamePlayer`.
  - `ten_strokes_end_the_hole`: ten `shoot`+`settle` → the last gives `HoleOver`, score `{ strokes: 10, sunk: false }`; sinking the tenth gives `sunk: true`; falling on the tenth still scores 10.
  - `sinking_wins_over_falling`: `shoot(0); sink(0); fell(0); sink(0)` → `{ strokes: 1, sunk: true }`.
  - `ties_share_the_win`: equal totals → `winners() == [0, 1]`; otherwise only the lower.
- [ ] **Step 2:** `cargo test --lib putt::round` fails (not implemented).
- [ ] **Step 3:** Implement. The hole's order is `(hole + i) % players`.
- [ ] **Step 4:** `cargo test --lib putt::round`: all pass.
- [ ] **Step 5:** Commit `feat(putt): strokes, turns and scores`.

### Task 3: Saving putt records

**Files:** Modify `src/progress.rs`, `src/save/mod.rs` (test).

**Interfaces — Produces:**
```rust
// SaveData gains: #[serde(default)] pub putt: PuttRecords   (SAVE_VERSION stays 1: it only adds)
pub struct PuttRecords {
    pub holes: BTreeMap<String, BTreeMap<String, PuttHole>>,    // level_key -> profile
    pub courses: BTreeMap<String, CourseRecord>,                // course_key
}
pub struct PuttHole { pub stars: Stars, pub fewest_strokes: Option<u32> }
pub struct CourseRecord { pub best: BTreeMap<String, u32>, pub top_ten: Vec<CourseEntry> }
pub struct CourseEntry { pub profile: String, pub total: u32 }
pub fn stars_for_hole(par: u32, strokes: u32, sunk: bool) -> Stars;
/// The course's hole files joined with '+', so a course that gains holes starts a new table.
pub fn course_key(files: &[&str]) -> String;
impl SaveData {
    pub fn record_hole(&mut self, key: &str, profile: &str, par: u32, strokes: u32, sunk: bool);
    pub fn record_course(&mut self, key: &str, profile: &str, total: u32) -> Option<usize>; // rank
}
```

- [ ] **Step 1:** Failing tests:
  - `hole_stars`: par 3: 4 strokes `[true,false,false]`, 3 `[true,true,false]`, 2 `[true,true,true]`, unsunk 10 `[false;3]`.
  - `hole_records_keep_the_best`: 4 then 2 then 5 strokes → fewest `Some(2)`, all stars; an unsunk hole leaves `fewest_strokes` as `None`.
  - `course_top_ten_is_lowest_first`: totals 9, 7, 7(later), 12 → 7, 7(later), 9, 12; ranks returned 0, 0, 1, 3; an 11th, worse one returns `None`.
  - `putt_counts_in_star_totals_and_deletes`: `profile_star_total` adds putt stars; `delete_profile` empties their holes, bests and top-ten rows.
  - in `save/mod.rs`, `saves_from_before_putt_still_load`: `to_ron` text with the `putt:` field removed parses, with `putt` at its default and the levels intact.
- [ ] **Step 2:** `cargo test --lib` fails to compile.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `cargo test --lib`: all pass.
- [ ] **Step 5:** Commit `feat(putt): save hole and course records`.

### Task 4: The party: who's playing, on what

**Files:** Create `src/party.rs`. Modify `src/lib.rs` (module).

**Interfaces — Produces:**
```rust
pub const MAX_PLAYERS: usize = 4;
pub enum Device { Any, KeyboardPointer, Gamepad(Entity) }           // Copy; KeyboardPointer: keys, mouse, touch
pub struct Member { pub profile: String, pub device: Device }
#[derive(Resource)] pub struct Party { pub members: Vec<Member>, pub current: usize }
impl Party { pub fn solo(profile: String) -> Self }                 // Device::Any
/// The device that counts right now: a gamepad that's gone becomes `Any`.
pub fn usable(device: Device, gamepads: &[Entity]) -> Device;
/// Whether the device changes hands before `next` plays. `previous` is `None` for a round's first turn.
pub fn must_pass(party: &Party, previous: Option<usize>, next: usize, gamepads: &[Entity]) -> bool;
/// The device something was just pressed on, if any.
pub fn pressed_device(keys: &ButtonInput<KeyCode>, mouse: &ButtonInput<MouseButton>, touches: &Touches,
    gamepads: &Query<(Entity, &Gamepad)>) -> Option<Device>;
```

- [ ] **Step 1:** Failing tests:
  - `a_missing_gamepad_falls_back_to_any`.
  - `sharing_means_passing`: two on `KeyboardPointer`: passing 0→1 is true, `Some(1)`→1 false; own devices false; one member always false; when the next player's gamepad is gone, true.
  - `the_first_turn_passes_only_a_shared_device`: `previous: None` is true if another member shares the first player's device, else false.
- [ ] **Step 2:** `cargo test --lib party` fails.
- [ ] **Step 3:** Implement. Two usable devices are shared if they're equal or either is `Any`.
- [ ] **Step 4:** Tests pass.
- [ ] **Step 5:** Commit `feat: party of players and their devices`.

### Task 5: Three holes you can load

**Files:** Modify `src/minigames/mod.rs`, `src/state.rs`, `src/menu/mod.rs`, `src/level/{entities,mod,validate}.rs`, `src/ball.rs`, `src/input/mod.rs`, `src/minigames/original/mod.rs`, `src/minigames/putt/mod.rs`, `src/lib.rs`, `src/menu/{level_select,stats}.rs`, `tools/brush.nu`, `examples/gen_textures.rs`. Create `tools/levels/putt/{01_straight,02_dogleg,03_hill}.nu`, their generated `assets/levels/putt/*.map`, `assets/levels/putt/set.ron`, `assets/textures/{green,cup}.png`.

**Interfaces — Consumes:** `LevelRules::Putt`. **Produces:**
```rust
MiniGameKind::Putt                      // key "putt", name "Putt", state MiniGame::Putt, last in ALL
pub struct Hole;                        // solid class like Goal: Sensor, convex collider
pub fn ball_start(root: Entity, children: &Query<&Children>,
    starts: &Query<&GlobalTransform, With<BallStart>>) -> Option<(Vec3, f32)>;   // ball centre, yaw; src/ball.rs
pub struct PuttPlugin;                  // here: Esc / Start / Select leaves; leaving cleans up
```
nushell: `prism [corners: list, z0, z1, texture]` (convex outline of `[x y]`), and `cup-floor [min max centre]`, which returns the brushes of a floor slab with a cup in it.

- [ ] **Step 1:** Failing tests:
  - `menu/mod.rs`: `playing_a_level_starts_its_mini_game`: `PlayLevel` with `Putt` leads to `MiniGame::Putt`; then back to the menu and `PlayLevel` with `Original` leads to `MiniGame::Original`.
  - `input/mod.rs`: `putt_ignores_tilt_and_motion`: in `MiniGame::Putt`, W held gives `TiltInput::default()`, and with `MotionChoice::On` and a reading available the source is `KeyboardMouse`; back in `Original`, both work again.
  - `ball.rs`: `putt_levels_spawn_no_ball_by_themselves`: `SceneCollidersReady` with `CurrentLevel` on `Putt` leaves no `Ball`.
  - `original/mod.rs`: `putt_levels_start_no_run`: same event, no `Run`.
  - `validate.rs`: the `Putt` arm requires one `worldspawn`, one `ball_start`, exactly one `hole` with exactly one brush, at least one `fall_zone`, par in `2..=6`, and well-formed brushes.
- [ ] **Step 2:** `cargo test --lib` fails to compile.
- [ ] **Step 3:** Implement. `play_level` also sets `NextState<MiniGame>` for *every* kind. `read_player_input` writes a default `TiltInput` in putt; `apply_motion_choice` never picks motion there. Register `Hole`. Level select and stats show a hole as `par N` for now (Task 8 finishes them).
- [ ] **Step 4:** Holes, in map units (64 = 1 m), course along +X, floors 48 thick (z -48..0) textured `green`, walls 32 high, `fall_zone` as in level 1. The cup is a regular eight-sided opening, 48 across the flats, with a `cup`-textured bottom plate at z -48..-44; its `hole` volume fills the opening from z -44 to -20, low enough that a fast ball passes above it.

| File | Title | Par | Layout |
|---|---|---|---|
| `01_straight` | Straight Putt | 2 | Lane 640 × 192. Start 64 from the back wall, cup 96 from the far wall. |
| `02_dogleg` | Dogleg | 3 | Lane 512 × 192, then a left turn into 448 × 192. A 45° corner block (`prism`, 128 legs) lets a bank shot round it. |
| `03_hill` | Over the Hill | 3 | Lane 832 × 192. Over x 256..576: 128 up to z 24, 64 flat, 128 down. Cup 128 past the hill, 32 left of centre. |

- [ ] **Step 5:** `nur textures; nur levels`, then `git diff --stat assets/levels/original` is empty. `cargo test --lib`: all pass.
- [ ] **Step 6:** Let `BEVY_BALL_DEV_LEVEL` also take `putt/1`. Until Task 7 there's no ball or camera, so in `PuttPlugin` spawn a temporary overhead camera, take a `BEVY_BALL_SCREENSHOT` of each hole in parallel, look at them, then remove it. Expected: an eight-sided cup and no gaps in the floor.
- [ ] **Step 7:** Commit `feat(putt): three holes and a cup`.

### Task 6: Hitting the ball

**Files:** Create `src/minigames/putt/shot.rs`, `src/minigames/putt/aim.rs`, `src/minigames/putt/physics.rs`.

**Interfaces — Consumes:** `Party`, `usable`, `Hole`. **Produces:**
```rust
// shot.rs: plain math
pub struct Shot { pub yaw: f32, pub power: f32 }                    // yaw as PlayerCamera's; power 0..=1
pub const MIN_SPEED: f32 = 0.5;  pub const MAX_SPEED: f32 = 7.0;  pub const CANCEL_POWER: f32 = 0.06;
pub fn pulled(back: Vec2, camera_yaw: f32) -> Option<Shot>;         // unit-circle pull, y = towards the player
pub fn velocity(shot: Shot) -> Vec3;
// physics.rs
pub struct PuttBall { pub member: usize }                           // Component
pub const ROLL_DECELERATION: f32 = 1.5;                             // m/s²
pub const JAMMED_AFTER: f32 = 30.0;
pub struct Resting { pub still_for: f32, pub rolling_for: f32 }     // Component
impl Resting { pub fn tick(&mut self, speed: f32, dt: f32); pub fn at_rest(&self) -> bool; pub fn jammed(&self) -> bool }
#[derive(Event)] pub struct Sunk { pub member: usize }
#[derive(Event)] pub struct OffCourse { pub member: usize }
// aim.rs
#[derive(Resource)] pub struct Aim(pub Option<Shot>);               // what the arrow shows
#[derive(Event)] pub struct Shoot(pub Shot);
```

- [ ] **Step 1:** Failing math tests: pulling straight back at yaw 0 shoots along -Z; at yaw +90° along -X; pulling right shoots left; a pull past length 1 has power 1; under `CANCEL_POWER` gives `None`; speeds at power 0 and 1 are `MIN_SPEED` and `MAX_SPEED`. `Resting`: at rest after 0.5 s under 0.05 m/s; any faster tick resets it; jammed at 30 s of rolling, never while at rest.
- [ ] **Step 2:** Failing physics tests, headless as in `ball.rs`, on static cuboids and a sensor with Task 5's cup sizes (square opening is fine):
  - `a_slow_putt_drops_in`: 1.5 m/s at the cup → one `Sunk`.
  - `a_fast_putt_passes_over`: 7 m/s → no `Sunk`, and the ball ends up past the cup.
  - `a_putt_rolls_to_rest`: 7 m/s on a long floor stops within 20 m and 10 s, and stays.
  - `falling_off_is_reported_once`: one `OffCourse` for a `fall_zone` touch followed by dropping below the level.
- [ ] **Step 3:** Failing input tests, with keys, mouse, touches and gamepads set by hand:
  - a drag starting on the ball and released shoots once; starting elsewhere turns the camera and doesn't shoot.
  - dragging back onto the ball, a cancelled touch, the cursor leaving the window, or losing window focus shoots nothing.
  - gamepad: stick back plus South shoots; South alone doesn't; another player's gamepad does nothing; if the player's gamepad is unplugged, the keyboard shoots.
  - keyboard: Left/Right turn the aim (1.2 rad/s), Up/Down change power (0.5/s, starting at 0.5), Space shoots.
- [ ] **Step 4:** `cargo test --lib putt` fails.
- [ ] **Step 5:** Implement. Rolling to rest: in `FixedUpdate`, scale the ball's horizontal and angular velocity by `max(0, 1 - ROLL_DECELERATION * dt / speed)`. A drag counts as on the ball within 80 logical px of it on screen (`Camera::world_to_viewport`); full power is a drag of 0.35 × window height. Mouse and first touch go through one "pointer" type. The arrow is a flat unlit mesh from the ball, longer and redder with power, without a collider. Q/E and the right stick turn the camera by writing `PlayerCamera::yaw`.
- [ ] **Step 6:** `cargo test --lib`: all pass. Commit `feat(putt): aim, shoot, roll and sink`.

### Task 7: Turns from tee to scorecard

**Files:** Modify `src/minigames/putt/mod.rs`. Create `src/minigames/putt/hud.rs`.

**Interfaces — Consumes:** everything above. **Produces:**
```rust
#[source(MiniGame = MiniGame::Putt)]
pub enum PuttPhase { #[default] Loading, Handover, Aiming, Rolling, Scorecard }
#[derive(Resource)] pub struct PuttRound(pub Round);
#[derive(Resource)] pub struct PuttCourse;      // present: the whole course; absent: one practice hole
#[derive(Event, Clone, Copy)] pub struct StartCourse;    // needs a `Party`; plays from hole 1
#[derive(Event, Clone, Copy)] pub struct NextHole;
#[derive(Event, Clone, Copy)] pub struct TakeTurn;       // the "Ready" button
```

- [ ] **Step 1:** Failing tests, headless, sending `SceneCollidersReady`, `Shoot`, `Sunk` and `OffCourse` by hand:
  - `practice_is_solo`: `PlayLevel` on a putt hole gives a one-member party with the active profile, one hole, and goes `Loading → Aiming` with one `PuttBall { member: 0 }` at the start.
  - `a_shared_device_is_handed_over`: two on one device: after player 0 sinks, `Handover`; `TakeTurn` → `Aiming`, `Party::current == 1`, a new ball at the tee, the old one gone, still one `PlayerCamera`.
  - `ready_does_not_shoot`: Space (and gamepad South with the stick held back) pressed on the Ready button leaves `strokes == 0` a few frames later.
  - `own_devices_skip_the_handover`.
  - `falling_returns_the_ball`: `OffCourse` → the ball is where it was hit from, at rest, with 2 strokes; a jammed ball likewise, with 1.
  - `sinking_ends_the_hole_once`: `Sunk` and `OffCourse` in one frame → `Scorecard`, score 1, recorded once.
  - `records_every_player`: after a two-player course, both have hole records, bests and top-ten rows; practice adds no course row; a profile that no longer exists is skipped.
  - `leaving_clears_the_round`: Esc mid-turn → menu, with no `PuttRound`, `Party`, `PuttCourse`, ball, camera or level, and finished holes still recorded.
- [ ] **Step 2:** `cargo test --lib putt` fails.
- [ ] **Step 3:** Implement. All balls belong to the player 0 entity, so the one camera follows; putt tells them apart by `PuttBall`. Balls are placed by one function, `place_ball(commands, member, position, yaw)`, which despawns that member's old ball and triggers `BallSpawned`; a returned ball keeps the camera's yaw. Remember the hit-from position when shooting. New cameras in putt get distance 5.5, height 3.2. Holes are recorded as each player finishes; the course at the last scorecard. In one frame, handle `Sunk` first, then `OffCourse`, then rest.
- [ ] **Step 4:** UI in `hud.rs`:
  - **Top bar:** hole title and `Par 3`; `Bo   Stroke 2`; a `Menu` tap button. In `Aiming`, one hint line for the current device: `Drag back from the ball, then let go`, `Pull the left stick back, then press A`, or for `Any` the first of these.
  - **Handover:** `Pass to Bo` and a green `Ready` button with focus. With own devices, a `Bo's turn` banner for 2 s.
  - **Scorecard:** one row per player with each hole and the total, unsunk holes marked `10x`; practice shows the hole's stars. Buttons: `Next hole` (green) and `Menu`; after the last hole `Bo wins!` or `Ana and Bo tie!` (not when solo) and `Play again` / `Menu`; in practice `Retry` / `Menu`.
- [ ] **Step 5:** A flag mesh (thin pole, small pennant, no collider) on `Add<Hole>`, so the cup shows from afar.
- [ ] **Step 6:** `cargo test --lib`: all pass. Then `BEVY_BALL_DEV_LEVEL=putt/1 cargo run` with screenshots: aiming and scorecard look right.
- [ ] **Step 7:** Commit `feat(putt): turns, scorecard and records`.

### Task 8: Menus

**Files:** Create `src/menu/party.rs`. Modify `src/state.rs` (`MenuScreen::Party`), `src/menu/{mod,level_select,stats}.rs`.

**Interfaces — Consumes:** `Party`, `Device`, `pressed_device`, `StartCourse`, `PuttRecords`, `course_key`.

- [ ] **Step 1:** Failing tests:
  - Party screen: picking Bo then Ana gives members in that order; picking again removes; a fifth pick is ignored; `Tee off` does nothing with nobody picked; the active profile starts picked.
  - With no gamepads, or one player, `Tee off` starts at once (`KeyboardPointer` for a group, `Any` solo). Otherwise it asks each in turn; two may give the same device; Esc goes back a step without starting.
  - Level select: the `Putt` group starts with `Play the course`, which opens the party screen; hole tiles show `par 3  best 2` and stars, and start practice.
  - Stats: putt rows show fewest strokes (`-` if never sunk) and stars; a `Putt course` row shows the best total; choosing any putt row opens the course's top ten; the star total covers putt.
- [ ] **Step 2:** `cargo test --lib menu` fails.
- [ ] **Step 3:** Implement. The device step reads `Bo: press a button on the controller you'll use`. `BEVY_BALL_DEV_SCREEN=party` opens the screen.
- [ ] **Step 4:** `cargo test --lib`: all pass. In parallel, screenshot level select, party and stats at 1280x720 and 844x390; nothing overlaps and every button is on screen.
- [ ] **Step 5:** Commit `feat(putt): pick players, play the course, see records`.

### Task 9: Phones, docs and the final check

**Files:** Modify `src/input/sensors_web.rs`, `README.md`, `docs/superpowers/specs/2026-12-10-bevy-ball-design.md`, `docs/backlog.md`.

- [ ] **Step 1:** Add `fullscreen_on_tap` for `StartCourse`, `NextHole` and `TakeTurn`. (`wasm/index.html` already has `touch-action: none`, so the page won't steal a drag.)
- [ ] **Step 2:** README: putt's rules, controls table, sharing controllers. Main design: Android (6) comes after milestone 7's game features; putt is under way in three parts.
- [ ] **Step 3:** In parallel: `cargo test --lib`, `cargo clippy --all-targets -- -D warnings`, `cargo clippy --target wasm32-unknown-unknown -- -D warnings`. Then `nur wasm`. All clean.
- [ ] **Step 4:** In the browser at phone size: play all three holes by dragging, with two players sharing; check a cancelled drag, a fall, the scorecard, reload (records kept), then an "original" level (tilt still works). No console errors.
- [ ] **Step 5:** Tune by those rounds only: `MAX_SPEED`, `ROLL_DECELERATION`, camera distance and height. Par must be makeable on every hole.
- [ ] **Step 6:** Commit `feat(putt): phone support and docs`.

## Left for the owner to try

A real controller, two controllers at once, a real phone, and whether the putting feels good.
