# Milestone 5: Tilt to Play in a Phone Browser — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Play bevy-ball in an Android phone browser by tilting the phone, with tap-only menus,
a screen that stays landscape and awake, and a camera that slowly follows the ball.

**Architecture:** Pure tilt maths in a platform-neutral `src/motion.rs` (tested natively).
`src/input/` turns a `MotionReading` resource into `TiltInput` for `MotionSensor` players;
only `src/input/sensors_web.rs` (wasm) talks to the browser and fills `MotionReading`.
The camera auto-yaws for motion players; the HUD gains tap buttons; a `UiScale` fits phones.

**Tech Stack:** Rust 2024, Bevy 0.20.1, avian3d 0.8, `web-sys` / `wasm-bindgen` / `js-sys`
(wasm only).

**Spec:** `docs/superpowers/specs/2026-12-11-milestone-5-phone-tilt-design.md`

## Global Constraints

- Branch `feat/phone-tilt`, stacked on `feat/menu-profiles-stars` (PR 1); rebase onto main with
  `git rebase --onto main feat/menu-profiles-stars` once PR 1 is squash-merged.
- Commits: conventional (`feat:`, `fix:`, `docs:`, `test:`), ending with
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Never commit `.claude/`.
- This is a learning project: comment *why* and explain Bevy/web concepts the first time they
  appear, as existing modules do.
- Every task ends green on: `cargo fmt --check`, `cargo test --lib`,
  `cargo clippy --all-targets --all-features -- -D warnings`,
  `cargo clippy --target wasm32-unknown-unknown -- -D warnings`.
- `sensor_full_tilt` default = `max_tilt` = 20°. `UiScale` = `min(1, h/720, w/1280)`, floor 0.5.
- Motion auto-switch needs a real reading (non-null `beta` and `gamma`) **and**
  `(pointer: coarse)`. A switch due mid-run waits for the next attempt.
- Wake lock: on during a motion run and its results screen; released on returning to the menu
  or when the page is hidden; re-requested on becoming visible during a run.
- UI text stays ASCII (the built-in font has no other glyphs).
- No new served files; `wasm/index.html` may change.

## Review Focus

1. **Gamepad South / Enter during a run must not press the HUD's Menu or Calibrate button** —
   `keep_focus` focuses any `Focusable`; HUD buttons must never be focusable. (Task 4 test.)
2. **Phone flipped upside down relative to neutral** (gravity opposite neutral) must give a
   finite, full tilt, never NaN. (Task 1 test.)
3. **Desktop browsers fire one `deviceorientation` with null angles** — that must not count as
   a sensor, show the Motion toggle, or switch input. (Task 1 test on `reading_from_event`.)
4. **No reading yet when an attempt starts** — tilt is zero, and the first reading that arrives
   becomes the neutral rather than leaving the player uncalibrated. (Task 2 test.)
5. **Motion becomes available mid-run** — the player's source doesn't change until the run
   ends (results or menu). (Task 2 test.)

---

### Task 1: Tilt maths

**Files:**
- Create: `src/motion.rs` (add `pub mod motion;` in `src/lib.rs`)
- Modify: `src/tilt.rs` (`TiltConfig` gains `sensor_full_tilt`)

**Interfaces:**
- Produces:
  - `pub fn gravity_from_orientation(beta_deg: f32, gamma_deg: f32) -> Vec3` — device frame
    (x right, y up the screen, z out of the screen); unit length.
    Formula: `(cos β · sin γ, −sin β, −cos β · cos γ)`.
  - `pub fn to_screen_frame(gravity: Vec3, screen_angle_deg: f32) -> Vec3` — rotates x/y by
    the screen angle: `x' = x cos a − y sin a`, `y' = x sin a + y cos a`, `z` unchanged.
  - `pub fn reading_from_event(beta: Option<f64>, gamma: Option<f64>, screen_angle_deg: f32) -> Option<Vec3>`
    — `None` unless both angles are present; else screen-frame gravity.
  - `pub fn tilt_from_gravity(gravity: Vec3, neutral: Vec3, full_tilt: f32, deadzone: f32) -> Vec2`
    — rotate `gravity` by the shortest arc taking `neutral` to `-Z`; tilt direction = the
    result's `xy` normalised; amount = its angle from `-Z` ÷ `full_tilt`; then `clamp_tilt`.
  - `TiltConfig.sensor_full_tilt: f32` (radians, default `20f32.to_radians()`).

- [ ] **Step 1: Write the failing tests** in `src/motion.rs`:
  - `flat_phone_points_gravity_into_the_screen`: `gravity_from_orientation(0., 0.)` ≈ `(0, 0, -1)`.
  - `upright_phone_points_gravity_down_the_screen`: `(90., 0.)` ≈ `(0, -1, 0)`.
  - `right_edge_down_points_gravity_right`: `(0., 30.)` has `x > 0`, `|v| ≈ 1`.
  - `gravity_is_continuous_near_upright`: `(89.5, 30.)` and `(90.5, 30.)` give gravity
    vectors within 0.05 of each other (raw angles misbehave here; the vector must not).
  - `screen_rotation_remaps_axes`: for `g = (1, 0, 0)`: angle 0 → `(1,0,0)`; 90 → `(0,1,0)`;
    180 → `(-1,0,0)`; 270 → `(0,-1,0)`.
  - `null_angles_are_not_a_reading`: `reading_from_event(None, Some(1.), 0.)`,
    `(Some(1.), None, 0.)`, `(None, None, 0.)` are all `None`; `(Some(0.), Some(0.), 0.)` is `Some`.
  - `level_phone_gives_no_tilt`: `tilt_from_gravity(-Z, -Z, 20°, 0.1)` = `Vec2::ZERO`.
  - `top_edge_away_rolls_forward`: gravity for `beta = -10` against flat neutral, deadzone 0,
    full 20° → `y ≈ 0.5`, `|x| < 1e-4`.
  - `right_edge_down_rolls_right`: `gamma = 10` → `x ≈ 0.5`, `|y| < 1e-4`.
  - `tilt_is_measured_from_the_neutral`: neutral = gravity at `beta = 40`; current = `beta = 40`
    → zero; current = `beta = 30` (top edge 10° further away) → `y ≈ 0.5`.
  - `tilt_past_full_clamps_to_one`: `beta = -45`, full 20° → length ≈ 1.
  - `upside_down_gives_full_finite_tilt`: gravity `+Z` against neutral `-Z` → finite, length 1.

- [ ] **Step 2: Run** `cargo test --lib motion` — Expected: FAIL (functions not defined).

- [ ] **Step 3: Implement** the four functions and the `TiltConfig` field. Use
  `Quat::from_rotation_arc(neutral, Vec3::NEG_Z)`; when the rotated `xy` is (near) zero but the
  angle is large (upside down), pick `Vec2::Y` as the direction. Module docs explain the device
  frame, why gravity instead of raw angles (the wrap near upright), and the screen-angle remap.

- [ ] **Step 4: Run** `cargo test --lib` — Expected: PASS, all tests.

- [ ] **Step 5: Commit** `feat: tilt maths for phone motion sensors`

---

### Task 2: Motion input for players

**Files:**
- Move: `src/input.rs` → `src/input/mod.rs` (`git mv`; no behaviour change in that commit step)
- Modify: `src/input/mod.rs`

**Interfaces:**
- Consumes: Task 1's `tilt_from_gravity`, `TiltConfig.sensor_full_tilt`; `BallSpawned`
  (`player`, `ball`, `yaw`) from `src/ball.rs`; `OriginalPhase` from
  `crate::minigames::original`.
- Produces (all in `crate::input`):
  - `#[derive(Resource, Default)] pub struct MotionReading { pub gravity: Option<Vec3>, pub available: bool, pub touch_screen: bool }`
    — `gravity` in screen frame; `available` = a real reading has ever arrived.
  - `#[derive(Component, Default)] pub struct MotionNeutral(pub Option<Vec3>)` on every player.
  - `#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)] pub enum MotionChoice { #[default] Auto, On, Off }`
  - `pub fn motion_wanted(choice: MotionChoice, reading: &MotionReading) -> bool` —
    `On` → `reading.available`; `Off` → false; `Auto` → `available && touch_screen`.
  - `#[derive(Event, Clone, Copy, Debug)] pub struct Calibrate;` — global; sets every
    `MotionSensor` player's neutral to the current gravity.

- [ ] **Step 1: `git mv src/input.rs src/input/mod.rs`**, run `cargo test --lib` — Expected: PASS
  (unchanged count).

- [ ] **Step 2: Write the failing tests** in `src/input/mod.rs`:
  - `small_right_stick_offset_does_not_turn_the_camera` — gamepad right stick x = 0.05 →
    `yaw_rate == 0`; x = 1.0 → `yaw_rate == -1`. (Backlog: yaw deadzone. Use the same
    gamepad-in-test setup the existing tests use; if none exists, spawn an entity with a
    `Gamepad` and set its axes via `Gamepad::analog_mut`.)
  - `motion_player_tilts_from_the_reading` — player 0 with `InputSource::MotionSensor`,
    `MotionNeutral(Some(-Z))`, `MotionReading.gravity` = gravity for `beta = -10` → `tilt.y > 0`.
  - `first_reading_becomes_the_neutral` — neutral `None`, reading arrives → after one update
    the neutral equals that reading and tilt is zero.
  - `no_reading_means_no_tilt` — neutral `None`, reading `None` → tilt zero.
  - `ball_spawn_recalibrates` — neutral `Some(-Z)`, reading = `beta = 30` gravity, trigger
    `BallSpawned { player, .. }` → neutral = that reading.
  - `calibrate_resets_the_neutral` — same, triggering `Calibrate`.
  - `motion_wanted_follows_the_choice` — table over the three choices × available/touch.
  - `auto_motion_switches_player_zero_outside_a_run` — `available` + `touch_screen` in the
    menu → player 0 becomes `MotionSensor`; set `MotionChoice::Off` → back to `KeyboardMouse`.
  - `motion_switch_waits_while_running` — enter `OriginalPhase::Running` with player 0 on
    keyboard, make motion available → still `KeyboardMouse`; move to `Results` → `MotionSensor`.

- [ ] **Step 3: Run** `cargo test --lib input` — Expected: FAIL (types not defined; yaw test
  fails on the value).

- [ ] **Step 4: Implement.**
  - Right stick: `yaw_rate -= deadzone_axis(right_stick.x, config.deadzone)` where
    `deadzone_axis` rescales like `clamp_tilt` (1-D).
  - `read_player_input` motion branch: if neutral is `None` and gravity is `Some`, store it;
    tilt = `tilt_from_gravity(g, neutral, config.sensor_full_tilt, config.deadzone)`, else zero;
    `yaw_rate` stays 0 for motion players.
  - Observers for `BallSpawned` (that player) and `Calibrate` (all motion players) set the
    neutral to the current gravity (or `None` if there's no reading).
  - `apply_motion_choice` in `PreUpdate` before `read_player_input`,
    `.run_if(not(in_state(OriginalPhase::Running)))`: sets player 0's source to
    `MotionSensor` / `KeyboardMouse` per `motion_wanted` (only player 0; other sources are
    left alone). Use `set_if_neq`.
  - `PlayerInputPlugin` inits `MotionReading`, `MotionChoice`; `spawn_first_player` adds
    `MotionNeutral::default()`.

- [ ] **Step 5: Run** `cargo test --lib` — Expected: PASS.

- [ ] **Step 6: Commit** `feat: motion-sensor tilt input, calibration and auto-switch`

---

### Task 3: Camera slowly follows motion players' balls

**Files:**
- Modify: `src/camera.rs`

**Interfaces:**
- Consumes: `InputSource::MotionSensor`; avian's `LinearVelocity` on the ball.
- Produces:
  - `#[derive(Resource, Debug, Clone)] pub struct CameraFollow { pub min_speed: f32, pub rate: f32 }`
    — defaults `min_speed: 1.0` (m/s), `rate: 0.8` (1/s, exponential); doc says the owner tunes
    these by feel.
  - `pub fn auto_yaw(yaw: f32, velocity: Vec3, dt: f32, follow: &CameraFollow) -> f32`
    — heading yaw = `atan2(-v.x, -v.z)` (camera at yaw 0 looks along −Z); if horizontal speed
    < `min_speed` return `yaw`; else move by the shortest angular difference × `1 − e^(−rate·dt)`.

- [ ] **Step 1: Write the failing tests:**
  - `still_ball_keeps_the_yaw` — speed 0.5 → unchanged.
  - `camera_turns_towards_travel` — yaw 0, velocity `+X` (heading −π/2) → result in
    `(−π/2, 0)` and closer to −π/2 than 0 is.
  - `camera_turns_the_short_way_round` — yaw 3.0, heading −3.0 → result > 3.0 (wraps through π),
    not below 3.0.
  - `faster_rate_turns_further` — same input, rate 2.0 vs 0.8.
  - `motion_camera_follows_but_keyboard_camera_does_not` — app with a ball moving `+X`: the
    `MotionSensor` player's camera yaw changes after a few updates; a `KeyboardMouse` player's
    doesn't.

- [ ] **Step 2: Run** `cargo test --lib camera` — Expected: FAIL.

- [ ] **Step 3: Implement** `CameraFollow`, `auto_yaw`; in `chase`, for `MotionSensor` players
  apply `auto_yaw` using the ball's `LinearVelocity` (add it to the balls query). Init the
  resource in `CameraPlugin`.

- [ ] **Step 4: Run** `cargo test --lib` — Expected: PASS.

- [ ] **Step 5: Commit** `feat: camera slowly follows the ball for motion players`

---

### Task 4: Tap controls — HUD Menu/Calibrate, Motion toggle

**Files:**
- Modify: `src/ui.rs`, `src/hud.rs`, `src/menu/level_select.rs`

**Interfaces:**
- Consumes: `BackToMenu` (`crate::menu`), `Calibrate`, `MotionChoice`, `MotionReading`,
  `motion_wanted` (Task 2).
- Produces:
  - `pub fn tap_button(text: impl Into<String>, event: impl Event + Clone) -> impl Bundle` in
    `ui.rs` — like `button` but **without** `Focusable`, `TabIndex` and
    `AutoDirectionalNavigation`, so keyboard/gamepad focus never lands on it.
  - HUD markers `HudMenuButton`, `HudCalibrateButton` (components).
  - `#[derive(Event, Clone, Copy)] pub struct ToggleMotion;` in `level_select.rs` plus a
    `MotionToggle` marker on its label.

- [ ] **Step 1: Write the failing tests:**
  - `ui.rs` `tap_buttons_never_take_focus` — spawn a `button` and a `tap_button`, run
    `keep_focus`; focus is the `button`; despawn it → focus is not the `tap_button`.
  - `hud.rs` `hud_menu_button_returns_to_the_menu_without_recording` — reuse
    `app_recording`-style setup from `src/minigames/original/mod.rs` tests (or the full-flow
    helper in `src/menu/mod.rs`): during `Running`, trigger `Activate` on the `HudMenuButton`
    → `AppState::Menu`, no top-ten entry.
  - `hud.rs` `gamepad_south_in_a_run_does_not_quit` — during `Running`, press gamepad South
    → still `Running`.
  - `hud.rs` `calibrate_button_shows_only_for_motion_players` — `Display::None` for
    `KeyboardMouse`, visible for `MotionSensor` (updated when the source changes).
  - `level_select.rs` `motion_toggle_appears_only_with_a_sensor` — not spawned when
    `!available`; spawned when `available`.
  - `level_select.rs` `motion_toggle_flips_the_choice` — `available`, `touch_screen` (Auto ⇒
    on): activate → `MotionChoice::Off`, label "Motion: Off"; again → `On`, "Motion: On".

- [ ] **Step 2: Run** `cargo test --lib` — Expected: the new tests FAIL.

- [ ] **Step 3: Implement.** HUD: a top-right column under the coin count (or a separate
  absolutely-positioned node) with `tap_button("Menu", BackToMenu)` and
  `tap_button("Calibrate", Calibrate)`, sized for a thumb (min ~64 px tall at scale 1).
  Level select footer: `button(label, ToggleMotion)` when `reading.available`; the observer
  sets `MotionChoice` to the opposite of `motion_wanted(current, reading)` and updates the
  label text.

- [ ] **Step 4: Run** `cargo test --lib` — Expected: PASS.

- [ ] **Step 5: Commit** `feat: tap buttons to quit and calibrate, and a motion toggle`

---

### Task 5: Fit phone screens

**Files:**
- Modify: `src/ui.rs`, `src/menu/profiles.rs`, `src/menu/stats.rs`

**Interfaces:**
- Produces: `pub fn ui_scale_for(width: f32, height: f32) -> f32` in `ui.rs` and a system that
  sets `UiScale` from the primary window's logical size when it changes.

- [ ] **Step 1: Write the failing tests:** `ui_scale_fits_the_window` — `(1280, 720)` → 1.0;
  `(1920, 1080)` → 1.0; `(1280, 400)` → `400/720`; `(800, 360)` → 0.5; `(640, 300)` → 0.5
  (floor).
- [ ] **Step 2: Run** `cargo test --lib ui_scale` — Expected: FAIL.
- [ ] **Step 3: Implement** `ui_scale_for` and the system (in `UiPlugin`, `Update`, reading
  `Query<&Window, With<PrimaryWindow>>`; skip when no window, so headless tests are fine).
  Profiles list and stats content get `min_height: px(0)` + `Overflow::clip_y()` (as the
  results top ten), with their parents allowed to shrink, so buttons stay on screen.
- [ ] **Step 4: Run** `cargo test --lib` — Expected: PASS.
- [ ] **Step 5: Visual check:** `BEVY_BALL_WINDOW=800x360` with `BEVY_BALL_DEV_SCREEN` =
  `levels`, `profiles` (create 8 profiles in a scratch `BEVY_BALL_SAVE`), `stats`, plus a
  results screen (dev level win). Expected: every button fully visible; lists clip at the
  bottom. Screenshot each.
- [ ] **Step 6: Commit** `feat: scale the UI down to fit short and phone screens`

---

### Task 6: Browser sensors, fullscreen landscape and wake lock

**Files:**
- Create: `src/input/sensors_web.rs` (`#[cfg(target_family = "wasm")] mod sensors_web;` in
  `src/input/mod.rs`, plugin added by `PlayerInputPlugin` on wasm only)
- Modify: `Cargo.toml` (wasm target deps: `wasm-bindgen = "0.2"`, `js-sys = "0.3"`, web-sys
  features `DeviceOrientationEvent`, `Screen`, `ScreenOrientation`, `OrientationLockType`,
  `Document`, `Element`, `MediaQueryList`, `Navigator`, `EventTarget`, `Event`)

**Interfaces:**
- Consumes: `reading_from_event`, `MotionReading`, `motion_wanted`, `MotionChoice`,
  `PlayLevel` (`crate::menu`), `BallSpawned`, `AppState`.
- Produces: `pub struct WebSensorsPlugin;`

- [ ] **Step 1: Implement** (no native tests possible; the logic it calls is tested in Tasks
  1–2):
  - On startup, `window.add_event_listener("deviceorientation", Closure)` storing
    `reading_from_event(beta, gamma, screen.orientation.angle)` into a
    `thread_local!`/`Rc<RefCell<_>>` slot; the closure is leaked with `Closure::forget` (comment
    why: it must live as long as the page). Also store `match_media("(pointer: coarse)")`.
  - `PreUpdate` system (before `read_player_input`) copies the slot into `MotionReading`
    (`available` latches true on the first `Some`).
  - Observer on `PlayLevel`: if `motion_wanted`, call
    `document.document_element().request_fullscreen()` then
    `screen.orientation().lock(OrientationLockType::Landscape)`; ignore errors and rejected
    promises, logging once with `warn!`.
  - Wake lock via `js_sys::Reflect` (web-sys's `WakeLock` is behind unstable cfg): request
    `navigator.wakeLock.request("screen")` on `BallSpawned` for a motion player; keep the
    sentinel; release `OnEnter(AppState::Menu)`; a `visibilitychange` listener sets a flag
    that a system uses to re-request while `AppState::Playing` and motion is on.
- [ ] **Step 2: Run** `cargo clippy --target wasm32-unknown-unknown -- -D warnings` and the
  native checks — Expected: clean.
- [ ] **Step 3: Browser check** (`nur wasm --serve`, built-in browser on
  `http://localhost:8080`): dispatch
  `window.dispatchEvent(new DeviceOrientationEvent('deviceorientation', {alpha: 0, beta: 0, gamma: 0}))`
  → the level select shows "Motion: Off" (desktop pointer is fine, so Auto stays off);
  dispatching `{beta: null, gamma: null}` on a fresh load shows no toggle. Tap Motion → "On",
  start First Roll, dispatch `beta: -15` repeatedly (a 100 ms `setInterval`) → the ball rolls
  away from the camera; Calibrate → it stops accelerating; HUD Menu → level select. Screenshot.
  Console: no errors besides the expected fullscreen/lock refusals.
- [ ] **Step 4: Commit** `feat: read phone tilt in the browser, lock landscape, keep the screen on`

---

### Task 7: Docs and backlog

**Files:**
- Modify: `README.md`, `docs/backlog.md`

- [ ] **Step 1:** README: "Play in the browser" link `https://2bndy5.github.io/bevy-ball/`;
  phone controls (auto motion on touch devices, Motion toggle, Calibrate, Menu, landscape,
  needs HTTPS); dev section: testing motion with synthetic `DeviceOrientationEvent`s in the
  console (the Task 6 snippet), and `CameraFollow` as the place to tune auto-yaw.
- [ ] **Step 2:** Backlog: move the yaw-deadzone and menu-clipping items to Done with their
  commits; add an "owner check on Android Firefox and Chrome" item (feel, sign of each axis,
  lock, wake lock) and anything deferred during execution.
- [ ] **Step 3: Run** the Global Constraints checks — Expected: clean.
- [ ] **Step 4: Commit** `docs: phone play in the README; backlog for milestone 5`
