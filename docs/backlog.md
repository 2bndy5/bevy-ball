# Backlog: deferred minors

Small issues found in reviews and set aside. At the start of each milestone's plan, check this
list: fold in any item the milestone already touches. Strike items through as they're fixed,
noting the commit, and add new ones from each milestone's final review.

Format: `- [ ] **area**: problem — where — (found in)`.

## Open

- [ ] **idea**: hold several pickups, or unlock abilities by playing — `src/abilities/pickup.rs` —
  (owner)
- [ ] putt: a hop in the very last moment before a ball counts as at rest can end the turn while the
  ball is in the air. Reset `Resting::still_for` in `count_hop` — `src/minigames/putt/hopping.rs` —
  (hops and pickups review)
- [ ] **ui**: with a keyboard or gamepad, nothing shows that your hands are empty; the design has an
  empty slot — `src/action_hud.rs` `hint` — (hops and pickups review)
- [ ] **tests**: `every_shot_with_hops` only checks that a ball can be putted a metre away from where
  it landed, not that it can reach the cup, and hops at two fixed times — `src/machines/trials/hops.rs`
  — (hops and pickups review)
- [ ] **levels**: the star times of Hop To It, Double Up and Long Jump are estimates; adjust them
  after playing — `assets/levels/original/set.ron` — (hops and pickups)
- [ ] putt, bumping: a ball pushed while its player aims, or after their putt has stopped, and then
  stuck in a machine goes back to where it was last putted from, not to where it lay — (review)
- [ ] putt, bumping: once a stroke has lasted 30 s, a ball that lay still all that time counts as
  stuck the moment something touches it — (review)
- [ ] putt, bumping: after a tee shot goes off, that player's next turn faces the cup, not the
  start's way (seen on the dogleg) — (review)
- [ ] putt: the scorecard of a lone player has an empty space where the colour dot goes — (review)
- [ ] putt, tests: `another_ball_moving_doesnt_spoil_the_aim` never checks the aim — (review)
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
- [ ] **ux**: a win with no profile (dev switch) gives no "not saved" hint — `src/hud.rs` — (M4 review)
- [ ] **input**: two synthetic arrow presses were dropped in the browser pass (right after
  returning from a run; two presses in one burst); check with a real keyboard — `src/ui.rs`
  `navigate` — (M4 task 8). Gamepad pass done by the owner via Steam (XInput): works.
- [ ] **phone**: no smoothing of sensor readings: no jitter seen on the owner's phone, so revisit
  only if reported; and Firefox Android may not count the tap Bevy handles a frame later as a
  gesture for fullscreen — (M5 review)
- [ ] **phone**: tilt feel per level: `sensor_full_tilt` could become a `set.ron` setting —
  `src/input/`, `assets/levels/*/set.ron` — (owner, M5 phone check)
- [ ] **input**: in a browser page without keyboard focus, the first tap or click after loading
  does nothing (seen in the menu, with scripted touches); check on a real phone — `src/ui.rs` or
  winit — (putt part 1)
- [ ] **levels**: on Watermill a full-power putt from the lower green back at the weir can hop the
  low outer wall (2 of 240) —
  `tools/levels/putt/04_watermill.nu` — (putt part 2a review)
- [ ] **camera**: walls between the camera and the ball hide it in a few places, both on the tee and
  while it rolls. Make them see-through while they do, like machines and tunnel lids
  (`src/machines/fade.rs`). Level walls are one mesh per texture, so they'd have to be split up
  first — (putt part 2b owner test)
- [ ] **putt**: a ball that a sail pins while its player is already aiming isn't given back (they can
  still putt it); check whether it always gets free — `src/minigames/putt/mod.rs` `notice_push` —
  (putt part 2b review)
- [ ] **tests**: `a_missing_model_is_reported` allows about a second, which a busy CI runner might
  miss: use `update_until`'s limit; and rewrap the long doc comment above
  `start_when_level_sets_load` — `src/level/mod.rs` — (putt part 2a review)
- [ ] **input**: a PS5 pad over Bluetooth (DirectInput, no Steam) has wrong button mappings via
  gilrs' SDL mapping; XInput (Steam) is fine. Check for a newer gilrs/SDL mapping or document
  Steam Input as the workaround — (M4 owner test)
- [ ] **ui**: an on-screen keyboard of our own, so gamepads can type a profile name (for now
  they have Quick add, and phones the browser's pop-up) — `src/menu/profiles.rs` — (owner)
- [ ] **ui**: a settings menu to choose the font — `src/font.rs` — (owner)

## Done

Fixed by the menu redesign:

- [x] **menu**: level select ignores Esc / gamepad East (spec: Back on every screen; it is the
  hub, so confirm the intended target) — `src/menu/mod.rs` `menu_back` — (M4 review)
- [x] **ui**: non-ASCII profile names show as boxes (built-in font is ASCII-only); filter the
  name box to ASCII or bundle a font (which would also restore ★) — `src/menu/profiles.rs` —
  (M4 review)
- [x] **dev**: `BEVY_BALL_DEV_SCREEN` re-applies on every menu entry and overrides the
  no-profile rule; apply it once or fold it into `open_menu` — `src/lib.rs` — (M4 review)
- [x] **layout**: list rows clipped off a short screen (profiles past the 7th on a phone) can
  still get keyboard/gamepad focus while invisible; scroll the focused row into view —
  `src/menu/profiles.rs`, `src/menu/party.rs` — (M5 task 5). Stats does this already: use
  `ui::scroll_column`.
- [x] **ui**: bundle an icon font (a Nerd Font, for icons at their code points) for basic icons
  such as stars, arrows and buttons. Check the licence of the patched font — `src/ui.rs` — (owner)
- [x] **menu**: when the icon font arrives, redo the menus: a mini-game menu first, then each
  mini-game's own menu — `src/menu/` — (owner)
- [x] **stats**: the table and a top ten share one list, so a top ten opened from a scrolled table
  can start scrolled down; reset it when switching — `src/menu/stats.rs` — (putt part 2a review)
- [x] **loading**: a failed model or level set blocks the whole game; the message should say to
  reload — `src/level/mod.rs` `start_when_level_sets_load` — (putt part 2a review)
- [x] **ux**: level select always focused level 1, and the name box didn't show focus (M4 review)

Earlier:

- [x] **phone**: owner check on Android: tilt directions right, starting a level goes fullscreen and
  landscape, and fullscreen keeps the screen awake (M5 task 6)
- [x] **levels**: the ball popped into the air where floor brushes meet (Narrow Bridge and Ramp Up
  bridge ends); a collision hook drops seam contacts — fixed in d8231e2 (owner, M5 phone check)
- [x] **phone**: Retry / Next re-request fullscreen and the landscape lock; a wake lock that
  arrives after the run ended is released, and none is retaken outside a run; the Motion
  button appears as soon as sensors report — fixed in e6a85b0 (M5 review, owner)
- [x] **stars**: star goals now live in `set.ron`, where every entry must give all three (a
  missing one is a load error) — fixed in 5c3b940 (M4 review)
- [x] **menu**: Esc / East cancels a pending profile delete first, and focus lands on the Delete
  button (No), the next profile (Yes) or the name box (none left) — fixed in 49d90d3 (M4 review)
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
