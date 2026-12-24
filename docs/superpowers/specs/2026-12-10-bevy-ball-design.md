# bevy-ball design

Date: 2026-12-10 · Status: reviewed, awaiting owner approval

## Intent

An **original** tilt-the-world ball-rolling game, written in Rust with Bevy, hosting several
mini-games in one binary. The first mini-game, **"original"**, is the classic mode: tilt the level
to roll a ball through obstacles, collect coins, reach the goal before time runs out. A putt-style
mini-game and party-style mini-games follow later.

Why: the owner is **learning Bevy** and wants something to **play with friends**. App-store
releases (Android first) are a possible future, so platform plumbing (wasm, Android, motion
sensors) is designed in from the start, but store polish is not a goal yet.

## Goals

- Playable "original" mini-game on desktop (keyboard, mouse, gamepad) and in the browser (wasm).
- Levels authored in **TrenchBroom** as Quake-style `.map` files with **our own** entity
  definitions, loaded at runtime.
- A mini-game registry so new modes plug in without touching the core.
- Local **profiles** (a name each) holding per-mini-game stats: best times, coins, completions.
- Motion-sensor tilt on wasm (mobile browsers) and Android.
- Code that teaches: comments explain *why* things are done the Bevy/Avian way (schedules,
  states, observers, fixed timestep, asset loading), not only what a line does.
- CI and release workflows modelled on `2bndy5/bevy-solitaire`.

## Non-goals (for now)

- Networked multiplayer or any server.
- App-store packaging, signing, store listings.
- An in-game level editor (TrenchBroom is the editor).
- User-supplied levels at runtime; on-screen touch controls for phones.
- Couch co-op and the putt mini-game are *designed for* but not built in the first milestones.

## Anti-goals (failure even if it works)

- Recreating a specific existing game: no Neverball/Super Monkey Ball levels, art, names, music
  or look, no loaders or submodules for their assets. Every level and asset in the repo is ours.
- Pulling GPL (or other copyleft) code or assets into the repo; the project is
  `Apache-2.0 OR MIT` and must stay distributable under it.
- A ball that jitters, tunnels or snags on seams: physics feel is the core of the game.
- Uncommented "clever" code the owner can't learn from.

## Constraints

- Rust 2024 edition, current stable (1.100 at time of writing).
- `bevy` 0.20, `avian3d` 0.8, `bevy_trenchbroom` 0.16 (with its `avian` feature) — all three
  agree on Bevy 0.20 and are `MIT OR Apache-2.0`.
- License files: `LICENSE-APACHE` and `LICENSE-MIT`; `Cargo.toml` `license = "Apache-2.0 OR MIT"`.
- Dev scripts are **nushell**, run through **nur** (`nurfile` at the repo root); nu may come from
  nur's embedded shell or from mise. No Python/bash dev scripts. CI may call `nu` via
  `hustcer/setup-nu` as bevy-solitaire does.
- Windows, Linux, macOS and wasm must build in CI; Android builds come in a later milestone.

## Approaches considered

Level authoring (the big choice):

1. **RON files of primitive shapes** — easiest to learn, diffable, but no real editor and blocky.
2. **TrenchBroom `.map` with our own entities** — real editor, convex brushes give clean colliders.
3. **Both** — RON first, `.map` later.

**Picked: 2** (owner's choice). Within it, build-vs-buy for the `.map` pipeline:

- **Use `bevy_trenchbroom`** (chosen): it parses `.map`, turns brushes into meshes and Avian
  colliders, and *generates the TrenchBroom game config / FGD from Rust types*, so entity
  definitions live in one place. Mature, current, license-compatible.
- Hand-roll on `quake-map`/`shalrath`: more geometry learning, much more work, and we'd have to
  maintain our own FGD by hand. Rejected; revisit only if `bevy_trenchbroom` lags Bevy releases.

Neverball asset compatibility (originally requested) was dropped: loading another game's level
set recreates that game, and its GPL assets/code conflict with the license goal.

## Design

### Crate layout (single binary crate, like bevy-solitaire)

```
src/
  main.rs            App setup, plugin list
  state.rs           AppState (Menu, Playing, Paused, Results) + MiniGame sub-state
  minigames/mod.rs   MiniGameKind registry (key, name, how_to_play, plugin)
  minigames/original.rs
  ball.rs            Ball bundle: RigidBody, sphere Collider, friction/restitution, CCD
  tilt.rs            Tilt input → gravity direction (per player)
  input/             mod.rs (TiltInput per player), keyboard_mouse.rs, gamepad.rs,
                     sensors_web.rs (cfg wasm), sensors_android.rs (cfg android)
  level/             mod.rs (load .map via bevy_trenchbroom), entities.rs (our classes)
  camera.rs          Chase camera, yaw control, visual tilt
  hud.rs, menu.rs    UI
  profiles.rs, stats.rs, storage.rs   (storage: files native, localStorage wasm, as solitaire)
assets/
  levels/original/   *.map + a set file listing play order
  textures/          our own simple textures (TrenchBroom needs them to display)
trenchbroom/         generated game config (see nur tasks); gitignored or committed — builder's call
```

### Physics and tilt

- Tilt is applied by **rotating the gravity vector**, not the level. Level colliders stay static,
  which keeps Avian stable (moving large colliders every frame causes clipping/jitter). The
  camera tilts by the same amount so it *looks* like the world tilts — except when the player's
  input source is a motion sensor: the device is already physically tilted, so camera tilt is
  off for that player (doubling it risks motion sickness). *(Builder's call, settled in review.)*
- **Gravity is per ball, not global.** Avian's global `Gravity` resource is set to zero and each
  ball has its own tilted gravity force derived from its player's `TiltInput`. This costs
  nothing now and keeps shared-world couch co-op possible later. *(Builder's call.)*
- Tilt is relative to camera yaw: "forward" on the stick rolls the ball away from the camera.
- Max tilt angle, gravity strength, ball radius/mass/friction live in one tunable config resource.
- Ball uses continuous collision (swept CCD) to avoid tunnelling at speed.
- Physics runs on Avian's fixed timestep; input is read in `Update` and applied as a resource the
  fixed step reads. Comments call out why.

### Input

- A `TiltInput` component per player entity: a `Vec2` in `[-1, 1]²` plus camera-yaw input.
- Sources fill it: keyboard (WASD/arrows, Q/E yaw), mouse (drag), gamepad (left stick tilt,
  right stick yaw), motion sensors. Each player entity is bound to one source, so couch co-op
  later is "spawn another player bound to another gamepad".
- **Phones are not touch-only (owner's decision).** On mobile web and Android, motion sensors
  tilt; menus only need to work by tapping (buttons, no free-text typing required — profile
  names may be entered on desktop or picked from defaults). With sensor input, the camera
  auto-yaws to follow the ball's direction of travel since there is no yaw control.
  *(Auto-yaw is the builder's call.)* On-screen touch controls are a non-goal for now.
- **wasm sensors:** `DeviceOrientationEvent` via `web-sys`. iOS Safari requires
  `DeviceOrientationEvent.requestPermission()` from a user gesture — the menu shows an
  "Enable motion controls" button on platforms that need it. A "calibrate" action records the
  current orientation as neutral.
- **Android sensors:** NDK sensor API (game rotation vector / accelerometer) via `ndk`/`ndk-sys`,
  polled each frame; same calibrate behaviour. Exact crate and Android packaging toolchain
  (cargo-ndk + Gradle as in Bevy's mobile example, or alternatives) is the builder's call in that
  milestone.

### Levels (TrenchBroom)

- Our entity classes, defined as Rust types registered with `bevy_trenchbroom` (names are ours):
  - `worldspawn` — static geometry; keys: `time_limit` (seconds), `coins_required`, `title`.
  - `ball_start` (point) — spawn position and initial camera yaw.
  - `goal` (solid/trigger) — reaching it wins; locked (visibly) until `coins_required` collected.
  - `coin` (point) — `value` key; pickup via collision sensor.
  - `fall_zone` (solid/trigger) — touching it fails the attempt. Falling below the level's lowest
    point by a margin also fails, so a missing zone can't soft-lock.
  - Later: `bumper`, `moving_platform`, `switch`, `teleporter`, `hole` (for putt).
- Unit scale: Quake units → metres via a single constant (builder picks; e.g. 64 units = 1 m)
  and Quake Z-up → Bevy Y-up handled by `bevy_trenchbroom`'s config.
- A `nur trenchbroom` task runs the game binary with a flag that writes the TrenchBroom game
  config + FGD, then prints where to point TrenchBroom.
- A level set file (RON or plain list) gives the play order per mini-game.
- **Levels ship with the game only (owner's decision).** No user levels folder or level upload;
  adding a level means adding it to `assets/` and rebuilding. Loading through Bevy's asset server
  (rather than embedding) is still fine for all platforms.

### Mini-games

- `MiniGameKind` enum like solitaire's `GameKind`: `key()`, `name()`, `how_to_play()`, and a
  Bevy `Plugin` whose systems run only `in_state(MiniGame::X)`.
- Shared: ball, tilt, camera, level loading, HUD primitives, stats.
- **Original:** timer counts down from `time_limit`; coins collected; goal unlocks at
  `coins_required`; win → results (time remaining, coins) → next level; fall/timeout → retry.
  Stats per profile: best time and most coins per level, levels completed.
- **Putt:** no tilt; aim and power, strokes against par, players taking turns. See
  [its own design](2026-12-22-putt-design.md).

### Profiles and stats

- A profile is a name. Pick/create on the menu. Stats keyed by profile → mini-game → level.
- Stored as RON files in the platform data dir on native; `localStorage` on wasm.
- A stats screen charts entries per profile (simple Bevy UI bars/table is enough).

### Tooling and CI

- `nurfile` tasks: `run`, `lint [--check]`, `test`, `docs [--open]`, `wasm [--serve]`,
  `trenchbroom`, later `android`.
- `.github/workflows/ci.yml` and `release.yml` adapted from bevy-solitaire (lint, fmt, test;
  wasm → GH Pages, Linux/Windows/macOS zips, release assets on `v*` tags), plus `zizmor.yml`,
  `dependabot.yml`, `.gitattributes`, `cspell.config.yml`.
- Tests: level-set test loads every shipped `.map` and asserts it has exactly one `ball_start`,
  at least one `goal`, and `coins_required` ≤ total coin value; unit tests for tilt math,
  stats storage round-trips, mini-game registry round-trips.

### Milestones

1. Scaffold: Cargo project, licenses, README, nurfile, CI/release workflows, empty app runs.
2. Roll: one hand-made `.map` level, ball + gravity tilt + chase camera, keyboard/gamepad.
3. Original playable: coins, goal, timer, fall/retry, HUD, results, a small level set (3–5).
4. Shell: menu, mini-game registry, profiles, stats screen, storage.
5. wasm motion sensors + GH Pages deploy.
6. Android build + sensors. Postponed: the browser build is enough on phones for now, so
   milestone 7 comes first.
7. Game features: putt (in three parts, see its design), then pickups with temporary effects (such as
   a hop) **(owner)**: before couch co-op, because a co-op puzzle may need one as its tool. Then
   couch co-op, party mini-games, art passes.

## Left to the builder

- Exact physics constants, ball material, camera smoothing.
- Texture set (simple, our own; may be generated by a nushell script).
- Whether the generated TrenchBroom config is committed or generated on demand.
- Android toolchain and sensor crate choice (milestone 6).
- UI styling.
