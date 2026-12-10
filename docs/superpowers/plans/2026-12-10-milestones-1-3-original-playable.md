# bevy-ball milestones 1–3 (scaffold → roll → "original" playable) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A playable "original" mini-game: tilt to roll a ball through 3+ TrenchBroom-authored levels, collect coins to open the goal, beat the timer, retry on falls — on desktop and wasm.

**Architecture:** Single Bevy binary crate. Levels are `.map` files loaded by `bevy_trenchbroom` (brushes → meshes + Avian convex colliders). Tilt rotates a *per-ball* gravity acceleration (global gravity off); the camera tilts to match. Mini-games are registered in a `MiniGameKind` enum and run as state-gated plugins.

**Tech Stack:** Rust 2024 (stable 1.100), `bevy` 0.20, `avian3d` 0.8, `bevy_trenchbroom` 0.16 (feature `avian_f32`), `quake-map` 0.6 (dev-dependency, level validation tests), nushell via `nur`.

**Spec:** `docs/superpowers/specs/2026-12-10-bevy-ball-design.md` (milestones 1–3). Menu, profiles, stats, sensors, Android are later plans.

## Global Constraints

- `Cargo.toml`: `edition = "2024"`, `license = "Apache-2.0 OR MIT"`, package/binary name `bevy-ball`.
- Licence files `LICENSE-APACHE` and `LICENSE-MIT` (standard texts, copyright "2026 Brendan Doherty", matching bevy-solitaire's LICENSE).
- No Neverball / Super Monkey Ball assets, names, levels or code. All maps and textures are made in this repo.
- No GPL/copyleft dependencies (check new deps' licences when adding).
- Dev scripts are nushell in `nurfile` (and `tools/*.nu`); no Python/bash dev scripts. CI may use `hustcer/setup-nu` pinned by SHA as in bevy-solitaire.
- Every module and every non-obvious system gets comments explaining *why* (Bevy schedules, states, observers, Avian fixed step, asset loading). The owner is learning Bevy from this code.
- Units: TrenchBroom `scale = 64.0` (64 map units = 1 m). Ball radius 0.25 m (16 units).
- `cargo clippy --all-targets --all-features -- -D warnings`, `cargo fmt --check`, `cargo test` must pass at every commit.
- Commit messages end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. **Ball spawns before level colliders exist** → it must not fall through: spawn the ball only on `SceneCollidersReady` (Task 5 test `ball_waits_for_colliders`).
2. **Fast ball vs thin floor** → no tunnelling: `SweptCcd` on the ball (Task 5 test `fast_ball_does_not_tunnel`).
3. **Keyboard + gamepad pressed together, or diagonals** → tilt magnitude never exceeds 1 (Task 3 test `combined_input_is_clamped_to_unit_circle`).
4. **Goal reached on the same frame the timer hits zero** → counts as a win (Task 6 test `goal_on_last_frame_wins`).
5. **A coin overlapped by the ball in two contact events / a level with no `fall_zone`** → coin counts once; falling below the level's lowest point fails the run (Task 6 tests `coin_counts_once`, `falling_below_level_fails`).

---

## File Structure

```
Cargo.toml, LICENSE-APACHE, LICENSE-MIT, README.md, nurfile
.gitignore, .gitattributes, cspell.config.yml
.github/{dependabot.yml, zizmor.yml, workflows/ci.yml, workflows/release.yml}
wasm/index.html                     canvas host page (copied pattern from bevy-solitaire)
tools/brush.nu                      nushell helpers that emit axis-aligned box brushes as .map text
src/main.rs                         App setup, CLI flag, plugin list
src/state.rs                        AppState, MiniGame (sub-state)
src/minigames/mod.rs                MiniGameKind registry
src/minigames/original/mod.rs       OriginalPlugin: systems wiring
src/minigames/original/run.rs       RunState pure logic (timer, coins, outcome)
src/tilt.rs                         TiltConfig, tilt math, per-ball gravity system
src/input.rs                        Player, InputSource, TiltInput, keyboard/gamepad systems
src/level/mod.rs                    LevelPlugin: TrenchBroom config, loading, LevelSet, current level
src/level/entities.rs               Our Quake classes (Worldspawn, BallStart, Goal, Coin, FallZone)
src/level/validate.rs               (cfg(test)) parse shipped maps with quake-map and validate
src/ball.rs                         Ball bundle + spawn on SceneCollidersReady
src/camera.rs                       Chase camera, yaw, visual tilt
src/hud.rs                          Timer/coins HUD, results overlay
assets/levels/original/set.ron      ordered list of map file names
assets/levels/original/*.map        levels
assets/textures/*.png               our own flat textures (floor, wall, goal, trigger)
```

---

### Task 1: Scaffold the repo, tooling and CI

**Files:**
- Create: everything in the first four lines of the File Structure, plus `src/main.rs`, `wasm/index.html`.

**Interfaces:**
- Produces: `nur run`, `nur lint [--check]`, `nur test`, `nur docs [--open]`, `nur wasm [--serve]` (later tasks add `nur trenchbroom`). The `run-cmd` helper from bevy-solitaire's nurfile.

- [ ] **Step 1:** `git init -b main`; write `.gitignore` (`/target`, `/wasm/*.js`, `/wasm/*.wasm`, `/wasm/assets`), `.gitattributes` (copy bevy-solitaire's, add `*.map text eol=lf`, `*.ron text eol=lf`), `cspell.config.yml` (bevy-solitaire's words + `avian`, `trenchbroom`, `worldspawn`, `nushell`, `brushes`).
- [ ] **Step 2:** `Cargo.toml` with deps `bevy = "0.20"`, `avian3d = "0.8"`, `bevy_trenchbroom = { version = "0.16", features = ["avian_f32"] }`; dev-dep `quake-map = "0.6"`. Add `[profile.dev] opt-level = 1` and `[profile.dev.package."*"] opt-level = 3` (Bevy's recommended dev profile — comment why). Wasm target deps: `getrandom` with `wasm_js` only if the build requires it.
- [ ] **Step 3:** `src/main.rs`: `DefaultPlugins` with window title `"bevy-ball"`, `fit_canvas_to_parent: true`; a camera + light; nothing else yet. Include a `#[cfg(test)] fn app_builds()` test that constructs the plugin list with `MinimalPlugins` and calls `app.update()` once.
- [ ] **Step 4:** `nurfile`: port bevy-solitaire's `run-cmd`, `nur lint`, `nur docs`; add `nur run` (`cargo run`, `--release` flag), `nur test` (`cargo test`), `nur wasm` (`rustup target add wasm32-unknown-unknown`, `cargo build --release --target wasm32-unknown-unknown`, `wasm-bindgen` matching the `Cargo.lock` version — reuse the nu snippet from release.yml — output to `wasm/`, copy `assets/` into `wasm/`; `--serve` serves `wasm/` with `nu`'s `http` or `miniserve`/`basic-http-server` if installed, else prints the command).
- [ ] **Step 5:** `.github/`: copy bevy-solitaire's `ci.yml`, `release.yml` (BINARY=`bevy-ball`, deploy-gh-pages guard `github.repository == '2bndy5/bevy-ball'`), `zizmor.yml`, `dependabot.yml`. `wasm/index.html` with a canvas and the `bevy_game.js` import (same names as release.yml's wasm-bindgen `--out-name bevy_game`).
- [ ] **Step 6:** `README.md`: what the game is, licence line ("Licensed under either of Apache-2.0 or MIT at your option"), dev setup (rust, nur, optional mise for nu, TrenchBroom 2026.2), the nur tasks.
- [ ] **Step 7: Verify:** `nur lint --check` and `nur test` pass; `nur run` opens an empty window (manual). `cargo build --target wasm32-unknown-unknown` succeeds.
- [ ] **Step 8: Commit** `chore: scaffold bevy-ball with tooling and CI` (include the spec and this plan).

### Task 2: Tilt math

**Files:**
- Create: `src/tilt.rs`

**Interfaces:**
- Produces:
  - `#[derive(Resource, Clone)] pub struct TiltConfig { pub max_tilt: f32 /* radians, default 20° */, pub gravity: f32 /* m/s², default 9.81 */, pub deadzone: f32 /* default 0.1 */ }` with `Default`.
  - `pub fn clamp_tilt(raw: Vec2, deadzone: f32) -> Vec2` — clamps to the unit circle, zeroes magnitude < deadzone, rescales the rest to `0..=1` so there is no jump at the deadzone edge.
  - `pub fn tilt_rotation(tilt: Vec2, yaw: f32, max_tilt: f32) -> Quat` — `tilt.y` = forward (away from camera), `tilt.x` = right; rotation the *board would have*, expressed in world space, given camera yaw (radians about +Y; yaw 0 looks along −Z).
  - `pub fn tilted_gravity(tilt: Vec2, yaw: f32, cfg: &TiltConfig) -> Vec3` — `tilt_rotation(...).inverse() * (Vec3::NEG_Y * cfg.gravity)`; i.e. tilting forward makes gravity gain a component *away from the camera*.

- [ ] **Step 1: Write failing tests** in `tilt.rs`:
  - `no_tilt_is_straight_down`: `tilted_gravity(Vec2::ZERO, 0.0, &d)` ≈ `(0, -9.81, 0)`.
  - `forward_tilt_pulls_away_from_camera`: yaw 0, tilt `(0, 1)` → gravity `.z < 0` and `.y < 0`, `|g| ≈ 9.81`.
  - `right_tilt_pulls_right`: yaw 0, tilt `(1, 0)` → `.x > 0`.
  - `yaw_rotates_tilt`: yaw `FRAC_PI_2`, tilt `(0,1)` → horizontal part points along the camera's forward at that yaw (assert direction with tolerance 1e-4).
  - `max_tilt_bounds_angle`: full tilt → angle between g and −Y ≈ `max_tilt`.
  - `deadzone_zeroes_small_input` and `deadzone_rescales_without_jump` (`clamp_tilt(Vec2::new(0.1001,0),0.1).x` ≈ 0, `clamp_tilt(Vec2::X,0.1)` = `Vec2::X`).
- [ ] **Step 2:** `cargo test tilt` → FAIL (not defined).
- [ ] **Step 3:** Implement the three functions and `TiltConfig` with doc comments explaining the gravity-not-level choice (link to spec rationale).
- [ ] **Step 4:** `cargo test tilt` → PASS.
- [ ] **Step 5: Commit** `feat: tilt math for per-ball gravity`.

### Task 3: App states, mini-game registry and player input

**Files:**
- Create: `src/state.rs`, `src/minigames/mod.rs`, `src/input.rs`
- Modify: `src/main.rs` (add `StatePlugin`/`InputPlugin`, `init_state`)

**Interfaces:**
- Produces:
  - `#[derive(States, Default, ..)] pub enum AppState { #[default] Loading, Playing }` (Menu/Results states come with the menu plan; results are an overlay sub-state of the mini-game for now).
  - `#[derive(SubStates, ..)] #[source(AppState = AppState::Playing)] pub enum MiniGame { #[default] Original }`.
  - `pub enum MiniGameKind { Original }` with `ALL`, `key() -> &'static str` (`"original"`), `from_key(&str) -> Option<Self>`, `name()` (`"Original"`), `how_to_play() -> &'static [&'static str]`, `state() -> MiniGame`.
  - `#[derive(Component)] pub struct Player { pub index: u8 }`; `#[derive(Component)] pub enum InputSource { KeyboardMouse, Gamepad(Entity), MotionSensor }`; `#[derive(Component, Default)] pub struct TiltInput { pub tilt: Vec2, pub yaw_rate: f32 }`.
  - `pub struct InputPlugin` — `PreUpdate` system `read_keyboard` (WASD/arrows tilt, Q/E yaw) and `read_gamepad` (left stick tilt, right stick x yaw; bind first connected gamepad to player 0 if it has `InputSource::KeyboardMouse` — *both* keyboard and that gamepad then feed player 0) writing `TiltInput` after `clamp_tilt`. Spawns player 0 at `Startup` with `InputSource::KeyboardMouse`.

- [ ] **Step 1: Failing tests:** `minigames::keys_round_trip` (every `ALL` round-trips, `from_key("chess") == None`); `input::keyboard_forward_sets_positive_y` (App with `MinimalPlugins`, `InputPlugin`, insert `ButtonInput<KeyCode>` with `KeyW` pressed, update → player 0 `TiltInput.tilt.y == 1.0`); `input::combined_input_is_clamped_to_unit_circle` (W + D pressed → `tilt.length() <= 1.0 + 1e-6`).
- [ ] **Step 2:** `cargo test` → FAIL.
- [ ] **Step 3:** Implement. Comment why input is read in `PreUpdate` (fresh before gameplay `Update`) and why `TiltInput` is a component per player (couch co-op later = spawn another `Player`).
- [ ] **Step 4:** `cargo test` → PASS.
- [ ] **Step 5: Commit** `feat: app states, mini-game registry, player input`.

### Task 4: Level entities, TrenchBroom config and the first map

**Files:**
- Create: `src/level/mod.rs`, `src/level/entities.rs`, `src/level/validate.rs`, `tools/brush.nu`, `assets/levels/original/set.ron`, `assets/levels/original/01_first_roll.map`, `assets/textures/{floor,wall,goal,trigger}.png`
- Modify: `src/main.rs` (CLI flag, `LevelPlugin`), `nurfile` (`nur trenchbroom`, `nur textures`)

**Interfaces:**
- Produces:
  - Classes in `entities.rs` (names exactly as in the spec):
    - `#[solid_class(hooks(SceneHooks::new().convex_collider()))] pub struct Worldspawn { pub title: String, pub time_limit: f32 /* default 60 */, pub coins_required: u32 /* default 0 */ }` registered via `app.override_class::<Worldspawn>()`.
    - `#[point_class] pub struct BallStart { pub angle: f32 /* degrees, initial camera yaw */ }`.
    - `#[solid_class(hooks(SceneHooks::new().convex_collider().with(Sensor)))] pub struct Goal;`
    - `#[point_class] pub struct Coin { pub value: u32 /* default 1 */ }` — an `On<Add, Coin>` observer in the main world adds a coin mesh, `Collider::sphere(0.2)`, `Sensor`, `CollisionEventsEnabled`.
    - `#[solid_class(hooks(SceneHooks::new().convex_collider().with(Sensor)))] pub struct FallZone;` — its faces use texture `trigger`, which is in `auto_remove_textures` so it is invisible in game.
  - `pub struct LevelPlugin` adding `TrenchBroomPlugins(config).build().disable::<WriteTrenchBroomConfigOnStartPlugin>()` with `TrenchBroomConfig::new("bevy-ball").scale(64.0)` plus `trigger` in `auto_remove_textures`.
  - `#[derive(Asset/Deserialize)] pub struct LevelSet { pub levels: Vec<String> }` loaded from `levels/<mini_game_key>/set.ron` (use a tiny RON `AssetLoader`; add `ron` + `serde` deps).
  - `#[derive(Resource)] pub struct CurrentLevel { pub mini_game: MiniGameKind, pub index: usize }`; `pub fn spawn_level(commands, asset_server, set, current) -> Entity` spawning `WorldAssetRoot(asset_server.load(format!("levels/{key}/{file}#Scene")))` tagged `LevelRoot`; `pub fn despawn_level(...)`.
  - `#[derive(Resource)] pub struct LevelBounds { pub min_y: f32 }` computed from collider AABBs when `SceneCollidersReady` fires.
  - CLI (native only): `bevy-ball --write-trenchbroom-config` builds the app plugins, calls `config.write_game_config_to_default_directory(&registry)` + `add_game_to_preferences_in_default_directory()`, prints the result, exits. `nur trenchbroom` runs it.
  - `tools/brush.nu`: `export def box [min: list<int>, max: list<int>, texture: string] -> string` returning one Quake2Valve brush block (six faces, valve UV axes); `export def entity [classname: string, props: record, brushes: list<string>] -> string`. Maps in this plan are generated by small `nu` scripts that call these, then committed as `.map` (owner edits them in TrenchBroom afterwards).
  - `nur textures` (nushell) writes 64×64 flat-colour PNGs if missing — or commit hand-made ones; builder's call, but all must be original.

- [ ] **Step 1: Failing test** in `validate.rs` (dev-dep `quake-map`): `every_shipped_level_is_valid` — for each mini-game key, read `assets/levels/<key>/set.ron`, parse each listed `.map`, assert: exactly one `worldspawn`; exactly one `ball_start`; ≥1 `goal` with ≥1 brush; `coins_required` ≤ sum of `coin.value` (default 1); every brush has 6+ faces. Also `brush_nu_box_parses` is covered implicitly by the shipped map.
- [ ] **Step 2:** `cargo test every_shipped_level_is_valid` → FAIL (no set/map).
- [ ] **Step 3:** Write `tools/brush.nu`, generate `01_first_roll.map`: a 10 m × 4 m floor (`floor`) with low side walls (`wall`), `ball_start` at one end (angle so camera looks down the floor), a `goal` pad at the other end, 3 coins, `coins_required 2`, `time_limit 60`, a big `fall_zone` 5 m below. `set.ron`: `(levels: ["01_first_roll.map"])`.
- [ ] **Step 4:** Implement `entities.rs`, `level/mod.rs`, the CLI flag; comments explain Quake classes ↔ Bevy components, scene hooks running in the *scene world*, and why we wait for `SceneCollidersReady`.
- [ ] **Step 5:** `cargo test` → PASS. Manual: `nur run` shows the level geometry (camera placed at a fixed overview for now); `nur trenchbroom` writes the config (if TrenchBroom installed) and the map opens in TrenchBroom with our entity classes listed.
- [ ] **Step 6: Commit** `feat: TrenchBroom level loading with bevy-ball entity classes`.

### Task 5: Ball, per-ball gravity and chase camera

**Files:**
- Create: `src/ball.rs`, `src/camera.rs`
- Modify: `src/tilt.rs` (systems + `TiltPlugin`), `src/main.rs`

**Interfaces:**
- Consumes: `TiltConfig`, `tilted_gravity`, `tilt_rotation` (Task 2); `Player`, `TiltInput`, `InputSource` (Task 3); `BallStart`, `SceneCollidersReady`, `LevelRoot` (Task 4).
- Produces:
  - `#[derive(Component)] pub struct Ball { pub player: Entity }`; `pub fn ball_bundle(radius: f32) -> impl Bundle` = `RigidBody::Dynamic`, `Collider::sphere(radius)`, `GravityScale(0.0)`, `ConstantLinearAcceleration::default()`, `SweptCcd::default()`, `Friction::new(0.8)`, `Restitution::new(0.2)`, `AngularDamping(0.3)`, `CollisionEventsEnabled`, mesh + material.
  - Observer on `SceneCollidersReady` for the `LevelRoot`: spawn one `Ball` per `Player` at `BallStart` (+radius up), set `PlayerCamera.yaw` from `BallStart.angle`.
  - `#[derive(Component)] pub struct PlayerCamera { pub player: Entity, pub yaw: f32, pub distance: f32 /* 4 m */, pub height: f32 /* 1.5 m */ }`.
  - `TiltPlugin`: `FixedUpdate` system `apply_tilt_gravity` writes each ball's `ConstantLinearAcceleration` from its player's `TiltInput` and camera yaw. Comment: why `FixedUpdate` (Avian steps on the fixed clock; input read in `PreUpdate` is a held value).
  - `camera.rs`: `Update` system integrates `yaw += yaw_rate * 2.0 rad/s * dt`, smooth-follows the ball (exponential smoothing, builder picks rate), applies visual tilt `tilt_rotation(...)` around the ball **unless** the player's `InputSource` is `MotionSensor`.
- [ ] **Step 1: Failing tests** (headless App: `MinimalPlugins`, `TransformPlugin`, `PhysicsPlugins::default()`, `TimeUpdateStrategy::ManualDuration(1/60 s)`; spawn a static `Collider::cuboid(20, 0.1, 20)` floor directly — no map needed):
  - `tilt_right_rolls_ball_right`: ball on floor, player tilt `(1,0)`, yaw 0, 120 updates → ball `x > 0.5`.
  - `fast_ball_does_not_tunnel`: ball 2 m above a 0.05 m-thick floor with `LinearVelocity(0,-60,0)`, 30 updates → ball `y > floor_top`.
  - `ball_waits_for_colliders`: spawn a `LevelRoot` with a `BallStart` child, update 5× → no `Ball`; trigger `SceneCollidersReady` for it, update → exactly one `Ball` at the start position.
- [ ] **Step 2:** `cargo test` → FAIL.
- [ ] **Step 3:** Implement `ball.rs`, `camera.rs`, tilt systems. Global `Gravity(Vec3::ZERO)` is *not* needed since balls use `GravityScale(0.0)`; comment that future non-ball dynamic props still get normal gravity.
- [ ] **Step 4:** `cargo test` → PASS. Manual `nur run`: ball rolls on `01_first_roll`, keyboard and gamepad tilt and yaw work, camera tilts.
- [ ] **Step 5: Commit** `feat: rolling ball with per-ball tilted gravity and chase camera`.

### Task 6: "Original" rules — coins, goal, timer, falling, retry

**Files:**
- Create: `src/minigames/original/mod.rs`, `src/minigames/original/run.rs`
- Modify: `src/minigames/mod.rs` (register plugin), `src/main.rs`

**Interfaces:**
- Consumes: `Ball`, `Coin`, `Goal`, `FallZone`, `Worldspawn`, `LevelBounds`, `CurrentLevel`, `spawn_level`/`despawn_level`, `MiniGame::Original`.
- Produces:
  - `run.rs` (pure, no ECS): `pub struct RunState { pub time_left: f32, pub coins: u32, pub coins_required: u32, outcome: Option<Outcome> }`; `pub enum Outcome { Won { time_left: f32, coins: u32 }, Failed(FailReason) }`; `pub enum FailReason { TimeUp, Fell }`; methods `new(time_limit, coins_required)`, `collect(value: u32)`, `goal_unlocked() -> bool`, `reach_goal()`, `fall()`, `tick(dt: f32)`, `outcome() -> Option<&Outcome>`. Once an outcome is set, all methods are no-ops. Order inside one frame: events (collect/goal/fall) are applied **before** `tick`, so a goal on the last frame wins.
  - `pub fn fell_below(ball_y: f32, bounds: &LevelBounds, margin: f32 /* 3 m */) -> bool`.
  - `#[derive(SubStates)] #[source(MiniGame = MiniGame::Original)] pub enum OriginalPhase { #[default] Running, Results }`.
  - `OriginalPlugin`: on `SceneCollidersReady` insert `Run(RunState)` resource from `Worldspawn`; observers on `CollisionStart` for ball↔coin (despawn coin, `collect`; guard with a `Collected` marker so double events count once), ball↔goal (`reach_goal` only if unlocked), ball↔fall_zone (`fall`); `Update` system checks `fell_below`, ticks time (only in `Running`), and moves to `Results` on outcome. In `Results`: Enter / gamepad South = next level (if won, else retry), R / gamepad East = retry; retry/next = `despawn_level` + `spawn_level`. After the last level, "next" restarts at level 1 (menu comes later).
  - Goal visual: goal mesh material switches from dim to bright when `goal_unlocked()` flips (builder picks colours).
- [ ] **Step 1: Failing tests** in `run.rs`: `collect_unlocks_goal_at_required`, `locked_goal_is_ignored`, `goal_on_last_frame_wins` (time 0.01, `reach_goal()` then `tick(0.02)` → `Won`), `time_up_fails`, `outcome_is_final` (after `Won`, `fall()` keeps `Won`), `falling_below_level_fails` (`fell_below(-10, min_y -5, margin 3)` true; `-7.9` false). In `mod.rs`: `coin_counts_once` (headless App: send two `CollisionStart` for the same ball/coin pair in one update → `coins == 1`).
- [ ] **Step 2:** `cargo test` → FAIL.
- [ ] **Step 3:** Implement. Comment the sub-state pattern (`OriginalPhase` only exists while `MiniGame::Original` exists) and observers vs systems for collision events.
- [ ] **Step 4:** `cargo test` → PASS. Manual: collect coins, goal lights, win; fall off → fail; let timer expire → fail; retry/next work.
- [ ] **Step 5: Commit** `feat: original mini-game rules`.

### Task 7: HUD and results overlay

**Files:**
- Create: `src/hud.rs`
- Modify: `src/main.rs`

**Interfaces:**
- Consumes: `Run(RunState)`, `OriginalPhase`, `Worldspawn.title`.
- Produces: `HudPlugin` — Bevy UI top bar: level title, time left (`ss.t`, turns red under 10 s), coins `x / required` and a "Goal open" indicator; on `OriginalPhase::Results` an overlay: "Goal!" with time left and coins, or "Time up" / "Fell off", plus button-styled hints "Enter: next / R: retry" (clickable buttons doing the same as the keys). Overlay despawns on leaving `Results` (`DespawnOnExit`).
- [ ] **Step 1: Failing test** `hud::time_format` — `format_time(9.94) == "9.9"`, `format_time(65.0) == "65.0"`, `format_time(-0.2) == "0.0"` (never negative).
- [ ] **Step 2:** `cargo test hud` → FAIL. **Step 3:** Implement. **Step 4:** PASS + manual check of HUD and overlay.
- [ ] **Step 5: Commit** `feat: HUD and results overlay`.

### Task 8: Level set and wasm check

**Files:**
- Create: `assets/levels/original/02_*.map` … `05_*.map` (at least 02–03), generator scripts under `tools/levels/*.nu`
- Modify: `assets/levels/original/set.ron`, `README.md` (how to make levels: `nur trenchbroom`, open TrenchBroom, entity list, scale 64 units = 1 m, textures)

**Interfaces:** none new.

- [ ] **Step 1:** Design and generate ≥2 more original levels that teach one idea each (e.g. a narrow bridge; a ramp up to a raised goal; a coin detour). Ramps: a non-axis-aligned brush — add `export def wedge [...]` to `tools/brush.nu`.
- [ ] **Step 2:** `cargo test every_shipped_level_is_valid` → PASS.
- [ ] **Step 3:** Manual: play all levels start to finish on desktop; `nur wasm --serve`, play level 1 in a browser.
- [ ] **Step 4:** `nur lint --check`, `nur test` pass.
- [ ] **Step 5: Commit** `feat: first original level set`.
