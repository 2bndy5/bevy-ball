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
- [ ] **levels**: shipped `fall_zone`s (about -8 m) never fire, because the fell-below check
  (lowest point minus `FALL_MARGIN` = 3 m) ends the run first. Raise them to just under the
  floors, or document them as examples — `assets/levels/original/*`, `tools/levels/original/*`
  — (M1–3 review)
- [ ] **ci**: `release.yml` reads Cargo.lock with `open Cargo.lock | from toml`; use
  `open --raw` like the `nurfile` for consistency — `.github/workflows/release.yml` — (M1–3
  review)
- [ ] **hud**: after Retry/Next, the previous attempt's clock, coins and title stay on screen
  until the new level is ready; clear them while there is no `Run` — `src/hud.rs`
  `update_hud` — (M1–3 review)
- [ ] **camera**: a newly spawned camera renders one frame from the origin; spawn it with
  `camera_pose(&cam, Quat::IDENTITY)` — `src/camera.rs` `follow_new_ball` — (M1–3 review)
- [ ] **tests**: ordering-sensitive tests cover pure functions only (`RunState`, `fell_below`),
  not the system chain; the input clamp test has no gamepad. Add an ECS test that writes a goal
  contact on the frame the clock empties — `src/minigames/original/`, `src/input.rs` — (M1–3
  review)
- [ ] **loading**: if `set.ron` fails to load, the app sits in `AppState::Loading` on a black
  screen with no message — `src/level/mod.rs` — (M1–3 review)
- [ ] **levels**: `measure_level` doesn't check for `LevelRoot`, so a future non-level scene with
  colliders would overwrite `LevelBounds` — `src/level/mod.rs` — (M1–3 review)

## Done
