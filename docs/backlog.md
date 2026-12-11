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

## Done

- [x] **ui**: `·` (and the planned ★) rendered as boxes: Bevy's built-in font is ASCII-only, so UI
  text now is too — fixed in 7689644 (found by M4 task 5 screenshots)
- [x] **hud**: clock, coins and title clear between attempts — fixed in 4f09c4d (M4 task 4)
- [x] **camera**: new cameras start at their computed pose — fixed in 4f09c4d (M4 task 4)
- [x] **loading**: a level set that fails to load shows an on-screen message — fixed in 4f09c4d (M4 task 4)
- [x] **levels**: shipped `fall_zone`s never fired (the fell-below check ended the run first);
  raised to just under the floors — fixed in f412cb4 (M4 task 1)
- [x] **levels**: `measure_level` now ignores non-level scenes — fixed in f412cb4 (M4 task 1)
