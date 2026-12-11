# Backlog: deferred minors

Small issues found in reviews and set aside. At the start of each milestone's plan, check this
list: fold in any item the milestone already touches. Strike items through as they're fixed,
noting the commit, and add new ones from each milestone's final review.

Format: `- [ ] **area**: problem — where — (found in)`.

## Open

- [ ] **comments**: `tilt.rs` module doc says "plain math with no ECS", but the file also holds
  `TiltPlugin` and `apply_tilt_gravity` — `src/tilt.rs` — (M1–3 review)
- [ ] **comments**: `ball.rs` says colliders arrive "a few frames after" the meshes; really the
  scene loads asynchronously and a later system adds the colliders — `src/ball.rs`, above
  `spawn_balls` — (M1–3 review)
- [ ] **ci**: `release.yml` reads Cargo.lock with `open Cargo.lock | from toml`; use
  `open --raw` like the `nurfile` for consistency — `.github/workflows/release.yml` — (M1–3
  review)
- [ ] **tests**: ordering-sensitive tests cover pure functions only (`RunState`, `fell_below`),
  not the system chain; the input clamp test has no gamepad. Add an ECS test that writes a goal
  contact on the frame the clock empties — `src/minigames/original/`, `src/input.rs` — (M1–3
  review)
- [ ] **focus**: after confirming or cancelling a profile delete, focus falls to an arbitrary
  button (often another profile's Delete); give every screen and rebuild an explicit focus
  target and keep `keep_focus` as a last resort — `src/menu/profiles.rs`, `src/ui.rs` — (M4 review)
- [ ] **menu**: level select ignores Esc / gamepad East (spec: Back on every screen; it is the
  hub, so confirm the intended target) — `src/menu/mod.rs` `menu_back` — (M4 review)
- [ ] **menu**: Esc / East can't cancel a pending profile delete when no profile is active;
  Back should cancel the prompt first — `src/menu/profiles.rs` — (M4 review)
- [ ] **stars**: a level without star keys awards all three stars on any win (missing goals
  read as 0); skip or warn when goals are missing — `src/minigames/original/mod.rs`
  `record_win_once` — (M4 review)
- [ ] **ui**: non-ASCII profile names show as boxes (built-in font is ASCII-only); filter the
  name box to ASCII or bundle a font (which would also restore ★) — `src/menu/profiles.rs` —
  (M4 review)
- [ ] **dev**: `BEVY_BALL_DEV_SCREEN` re-applies on every menu entry and overrides the
  no-profile rule; apply it once or fold it into `open_menu` — `src/lib.rs` — (M4 review)
- [ ] **ux**: level select always focuses level 1 (could start on the last played/next level);
  a win with no profile (dev switch) gives no "not saved" hint; the name box has no focus
  highlight — `src/menu/level_select.rs`, `src/hud.rs`, `src/ui.rs` `show_focus` — (M4 review)
- [ ] **input**: two synthetic arrow presses were dropped in the browser pass (right after
  returning from a run; two presses in one burst); check with a real keyboard — `src/ui.rs`
  `navigate` — (M4 task 8). Gamepad pass done by the owner via Steam (XInput): works.
- [ ] **phone**: owner check on Android (Firefox and Chrome, from the Pages site): the sign of
  each tilt axis, sensitivity (`sensor_full_tilt`), camera follow (`CameraFollow`), that
  starting a level goes fullscreen and locks landscape (unverified: the dev browser never
  settled the request), and that the screen stays on — (M5 task 6)
- [ ] **phone**: wake lock: a request still pending when the menu opens can leave the screen
  held on in the menu until the next run; visibility changes outside a run cause one spare
  request — `src/input/sensors_web.rs` — (M5 review)
- [ ] **phone**: Retry / Next don't re-request fullscreen and the landscape lock after the player
  leaves fullscreen (only Play from level select does) — `src/input/sensors_web.rs` — (M5 review)
- [ ] **phone**: no smoothing of sensor readings; and Firefox Android may not count the tap Bevy
  handles a frame later as a gesture for fullscreen — decide after the owner's phone check —
  (M5 review)
- [ ] **layout**: list rows clipped off a short screen (profiles past the 7th on a phone) can
  still get keyboard/gamepad focus while invisible; scroll the focused row into view —
  `src/menu/profiles.rs` — (M5 task 5)
- [ ] **input**: a PS5 pad over Bluetooth (DirectInput, no Steam) has wrong button mappings via
  gilrs' SDL mapping; XInput (Steam) is fine. Check for a newer gilrs/SDL mapping or document
  Steam Input as the workaround — (M4 owner test)

## Done

- [x] **layout**: menu screens fit short windows and phones (`UiScale` plus clipped lists) —
  fixed in 1e9aacd (M4 review)
- [x] **input**: the right stick (camera turn) has the same deadzone as tilt — fixed in 2c60a4e
  (M4 owner test)

- [x] **ui**: `·` (and the planned ★) rendered as boxes: Bevy's built-in font is ASCII-only, so UI
  text now is too — fixed in 7689644 (found by M4 task 5 screenshots)
- [x] **hud**: clock, coins and title clear between attempts — fixed in 4f09c4d (M4 task 4)
- [x] **camera**: new cameras start at their computed pose — fixed in 4f09c4d (M4 task 4)
- [x] **loading**: a level set that fails to load shows an on-screen message — fixed in 4f09c4d (M4 task 4)
- [x] **levels**: shipped `fall_zone`s never fired (the fell-below check ended the run first);
  raised to just under the floors — fixed in f412cb4 (M4 task 1)
- [x] **levels**: `measure_level` now ignores non-level scenes — fixed in f412cb4 (M4 task 1)
