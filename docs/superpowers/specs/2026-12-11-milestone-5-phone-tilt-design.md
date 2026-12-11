# Milestone 5: tilt to play in a phone browser

## Intent

Play bevy-ball in a phone's web browser by physically tilting the phone, with friends who open
the GitHub Pages link. The owner tests on an Android phone with Firefox (Chrome as fallback).
Everything a phone player needs is a tap: menus, Quick add, Play, Retry, back to the menu.

Success: on the owner's Android phone, in Firefox and Chrome, from the Pages site, a player can
open the game, Quick-add a profile, start any level, roll the ball by tilting, recalibrate,
quit to the menu, and win with stars, without the screen rotating out from under them or going
dark.

## Goals

- Motion-sensor tilt in the browser build, feeding the existing `InputSource::MotionSensor`.
- The screen stays put: landscape lock while playing, and correct controls even if it rotates.
- Phone-sized screens: every menu and the results screen fit a landscape phone.
- Touch-only play: an on-screen way to quit a run and to recalibrate.
- The screen doesn't sleep during a sensor-driven run.
- README links to the live site.
- Backlog items folded in: camera-turn deadzone (`src/input.rs` yaw_rate), menu clipping in
  short windows.

## Non-goals

- iPhone/iPad. The design keeps room for iOS's permission tap (see the main design), but it
  isn't built or tested here.
- Android app build (milestone 6). The tilt maths is written so milestone 6 can reuse it.
- On-screen joysticks or touch tilt; typing profile names on a phone (Quick add covers it).
- Portrait layout.
- Changing where PR builds deploy.

## Anti-goals

- Controls that flip or swap axes when the phone is held near upright or rotated.
- Camera tilt on top of physical tilt (motion sickness; the main design already rules this out,
  and `src/camera.rs` already skips it for `MotionSensor`).
- Breaking desktop or gamepad play, or the desktop/wasm builds in CI.

## Constraints

- Phone browsers only deliver motion events over HTTPS, so phone testing happens on the Pages
  site (`https://2bndy5.github.io/bevy-ball/`), which deploys on pushes to main and on PRs.
- `screen.orientation.lock()` only works in fullscreen, and fullscreen needs a user gesture.
  Bevy handles a tap a frame or two after the browser's event, so the request relies on the
  browser's transient activation (about 5 s in Chrome and Firefox) still being active.
- Sensor values can't be produced on the build machine: logic is tested natively with plain
  numbers; the browser path is checked by dispatching synthetic `deviceorientation` events; the
  feel is the owner's call on a real phone.
- Bevy 0.20, `web-sys` (add features as needed), wasm-bindgen closures; no new JS files beyond
  what `wasm/index.html` already loads.

## Approaches considered

- **A. Orientation angles turned into a gravity direction (chosen).** Read `deviceorientation`
  (`beta`, `gamma`), convert to the gravity direction in the phone's frame, and compare it with
  a calibrated "level" direction. The angles themselves jump when the phone is near upright
  (landscape hold); the gravity direction doesn't. Smooth, and works in Firefox and Chrome.
- **B. Raw accelerometer** (`devicemotion` `accelerationIncludingGravity`). Gives gravity
  directly but includes every jolt; needs filtering and still feels twitchy. Rejected.
- **C. Chrome's Generic Sensor `GravitySensor`.** Cleanest data, but Firefox lacks it. Rejected.

Picked by the owner: A, plus both rotation safeguards below.

## Design

### Tilt from the phone

- A platform-neutral module (`src/motion.rs`) holds the maths, tested natively:
  - `gravity_from_orientation(beta, gamma)` (degrees) → unit `Vec3` in the device frame
    (x right, y up the screen, z out of the screen; phone flat and face up gives `(0, 0, -1)`).
  - Screen remap: rotate the device-frame x/y by the screen orientation angle (0, 90, 180,
    270, from `screen.orientation.angle`) so "up the screen" is always up the screen as the
    player sees it.
  - `tilt_from_gravity(gravity, neutral, full_tilt)` → `Vec2` in `[-1, 1]²`: the angle between
    the neutral and current gravity, split into screen-right (x) and away-from-player (y)
    components, divided by `full_tilt` and then run through the existing `clamp_tilt` with the
    usual deadzone. Tilting the top edge of the screen away from the player rolls the ball
    away from the camera (positive y).
  - `full_tilt` defaults to `max_tilt` (20°): tilting the phone 20° tilts the board fully.
    Lives in `TiltConfig` as `sensor_full_tilt`.
- `src/input/` split (as the main design sketches): `mod.rs` (today's `input.rs`),
  `sensors_web.rs` (`cfg(target_family = "wasm")`).
- `sensors_web.rs` registers `deviceorientation` and `orientationchange` (or
  `screen.orientation` `change`) listeners with wasm-bindgen closures that store the latest
  reading in shared state; a `PreUpdate` system copies it into a `MotionReading` resource
  (`Option<Vec3>` gravity in screen frame, plus whether any real reading has ever arrived).
  Events with null `beta`/`gamma` (desktop browsers fire one) don't count as a sensor.
- `read_player_input` fills `TiltInput.tilt` for `MotionSensor` players from
  `MotionReading` and the player's neutral.

### Choosing motion control

- When a real reading has arrived *and* the main pointer is a touch screen (CSS
  `(pointer: coarse)`), player 0 switches to `InputSource::MotionSensor` automatically; desktop
  2-in-1s and DevTools sensor emulation stay on keyboard until the player taps Motion On. A
  switch that becomes due mid-run waits for the next attempt (builder's call). Then and the level select footer shows a "Motion: On" / "Motion: Off" button to
  switch back to keyboard/gamepad (and on again). Not saved between visits.
- Keyboard and gamepad still work in the menus with motion on; in a run, a motion player tilts
  only with the phone.

### Calibration

- Neutral is recorded at the start of every attempt (level start and retry), so however the
  player is holding the phone when they press Play counts as level.
- The HUD shows a "Calibrate" button for motion players; tapping it records the current
  reading as the new neutral.
- With no reading yet, tilt is zero.

### Screen rotation and sleep

- Starting a run with motion on requests fullscreen and `screen.orientation.lock("landscape")`
  (from the `PlayLevel` handling, inside the tap's activation window). Failures are ignored and
  logged once: the screen-angle remap keeps controls correct even if the page rotates.
- During a motion run, a Screen Wake Lock is requested; it stays on through the results screen
  and is released on returning to the menu or when the page is hidden (builder's call); re-requested when the page becomes visible again during a run. Failures are
  ignored.
- Fullscreen is not exited automatically; the browser's back gesture or Esc does that.

### Touch play

- The HUD gets a tappable "Menu" button (same as Esc/Start: abandon the run, record nothing),
  for every player, in a top corner clear of the timer and coin counts.
- Results and menu buttons already work by tap (Bevy picking includes touch); verify.

### Phone-sized screens

- A `UiScale` that shrinks the whole UI when the window is shorter than the layout's design
  height (720 logical px): `scale = min(1, height / 720)` (and the same for width against
  1280), updated on resize. This fixes the menu-clipping backlog item on desktop too.
  Fitting wins over size: no floor above 0.5 (an 800×360 phone gets 0.5); lists that can grow
  (profiles, top ten) clip from the bottom like the results top ten, so buttons stay on screen
  (builder's call).

### Camera with motion

- Motion players have no camera-turn control, so the camera **slowly follows** the ball's
  direction of travel (owner's decision, in the style of tilt games that play easier this
  way): when the ball's horizontal speed is above a threshold, the yaw eases towards its
  heading at a lazy rate.
- Tilt stays relative to camera yaw, so "away from the player" stays "away from the camera".
  That means holding a sideways tilt makes the ball curve as the camera follows; a slow
  enough turn rate keeps that gentle. The owner tunes the rate by feel on the phone, so the
  threshold and rate live in one place (a config resource with defaults), not scattered
  constants. Approaches considered: a fixed heading per attempt (no curving, but the ball
  often rolls towards or across the screen on winding levels) was rejected by the owner.

### Backlog folded in

- Camera-turn deadzone: the right-stick yaw gets the same deadzone as tilt.
- Menu clipping in short windows: covered by `UiScale`.

### Deploy and docs

- Pages deploy is unchanged (main and PRs).
- README: a "Play in the browser" link to the Pages site, how motion control works
  (auto-on, Calibrate, landscape), and that it needs HTTPS.
- A dev way to test without a phone: dispatching synthetic events in the browser console,
  documented in the README's dev section.

## Testing

- Native unit tests for the maths: flat phone → zero tilt; known tilts in each direction give
  the expected signs; landscape-upright hold near `beta` = 90° stays continuous across the
  angle wrap; each screen angle remaps correctly; calibration subtracts a non-flat neutral;
  values past `full_tilt` clamp.
- App tests: a `MotionSensor` player's `TiltInput` follows `MotionReading`; neutral is taken at
  attempt start; Calibrate resets it; the HUD Menu button returns to the menu without recording;
  auto-yaw turns towards travel and not when still; yaw deadzone ignores a small right-stick
  offset; `UiScale` for 1280×720, 1280×400 and a phone-like 800×360.
- Browser check (wasm, built-in browser): synthetic `deviceorientation` events switch to
  motion, move the ball, and Calibrate re-zeroes; Motion Off returns to keyboard.
- Owner check on Android Firefox and Chrome from the Pages site: tilt feel, landscape lock,
  screen stays on, tap-only flow.

## Left to the builder

- Exact sign conventions once checked against real browser values (the tests pin the intended
  behaviour).
- Auto-yaw speed threshold and turn rate; smoothing of sensor readings if needed.
- HUD button placement and size (big enough for a thumb).
- Whether listeners live in Rust closures only or a small inline script; no new files served.
