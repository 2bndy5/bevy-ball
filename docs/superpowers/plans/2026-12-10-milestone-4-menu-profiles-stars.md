# Milestone 4: Menu, Profiles, Stars and Leaderboards Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Put a menu (profiles, level select, stats) in front of the original mini-game, award three stackable stars per level, keep a top ten per level, and save it all on desktop and in the browser.

**Architecture:** Pure, unit-tested game rules live in `src/progress.rs` (stars, top ten, profiles, the `SaveData` shape). `src/save/` turns `SaveData` into RON and stores it (file + lock on desktop, `localStorage` on wasm). `src/ui.rs` holds shared widgets and keyboard/gamepad navigation; `src/menu/` builds the three menu screens. `AppState` gains `Menu` with a `MenuScreen` sub-state; the original mini-game records wins and shows them on its results screen.

**Tech Stack:** Rust 2024, Bevy 0.20 (UI, `bevy_input_focus` directional navigation, `bevy::ui_widgets`), avian3d 0.8, bevy_trenchbroom 0.16, ron 0.12 + serde, `directories` 6 (desktop), `web-sys` (wasm, features `Window`, `Storage`).

**Spec:** `docs/superpowers/specs/2026-12-10-milestone-4-shell-design.md` (addendum to `docs/superpowers/specs/2026-12-10-bevy-ball-design.md`). Backlog: `docs/backlog.md`.

## Global Constraints

- Bevy 0.20 UI only: plain `Node`s, shared `button`/`label` helpers in `src/ui.rs`, `bevy::ui_widgets` text input, Bevy's automatic directional navigation. No UI crates.
- Desktop and wasm must both build (`cargo build --target wasm32-unknown-unknown`) and CI must stay green; Android (milestone 6) must only need a new storage backend.
- `SaveData.version` is `1`. Save keys per level are `"<mini-game key>/<level file>"`, e.g. `"original/03_ramp_up.map"`.
- Desktop save: `<data dir>/bevy-ball/save.ron` via `directories::ProjectDirs`, overridable with `BEVY_BALL_SAVE=<file path>`; written to `<file>.tmp` then renamed, under an exclusive `std::fs::File::lock` on `<file>.lock`. wasm save: `localStorage` key `bevy-ball/save`.
- Unreadable or newer-version saves are never overwritten: moved aside (`<file>.bad`, or `.bad.1`, `.bad.2`… if taken; wasm key `bevy-ball/save.bad`), the game starts empty and the menu shows a one-line notice.
- Running two copies of the game at once is out of scope ("last write wins"); the lock only prevents corruption.
- Stars: worldspawn keys `star_coins`, `star_time`, `star_time_hard`; awarded only on a win; stack across runs; `coins_required < star_coins ≤ total coin value`, `0 < star_time < star_time_hard < time_limit`.
- Top ten: wins only, across profiles, ranked by stars in that run, then time left, then coins (all descending); exact ties keep the earlier run ahead; max 10; a profile may hold several slots.
- Only wins update a profile's stars, best time left and most coins. Esc-abandoned and failed runs record nothing.
- Profile names: trimmed, 1–12 characters, unique ignoring case. Quick add = next free "Player N".
- Keys: during a run Esc / gamepad Start or Select abandons to the menu. Results: Esc / Start / Select = Menu, R / East = Retry, Enter / South presses the focused button (focus starts on Next after a win, Retry after a loss). Menus: arrows / D-pad / left stick move focus, Enter / South activates, Esc / East goes back.
- Code comments explain the Bevy idea for a learner.
- Every commit ends with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. **A win recorded twice** (Results re-entered, Retry/Next pressed the same frame, `OnEnter(Results)` firing after a state re-set) → exactly one top-ten entry and one stats update per win. Test in Task 5: `win_is_recorded_once`.
2. **Unreadable save when `save.ron.bad` already exists** → the older bad file survives too (`.bad.1`), nothing is lost, the menu says so. Test in Task 3: `second_bad_save_does_not_clobber_the_first`.
3. **Deleting the active profile, or winning with no active profile** (dev switch `BEVY_BALL_DEV_LEVEL` skips the menu) → active becomes `None` and the menu opens on Profiles; a win with no profile records nothing and doesn't panic. Tests in Task 2 `deleting_active_profile_clears_it` and Task 5 `win_without_profile_records_nothing`.
4. **Gamepad-only play** → every screen has a focused button on entry, focus recovers when the focused button is despawned (e.g. after deleting a profile), and Back works everywhere. Test in Task 4: `screen_entry_focuses_a_button`; manual pass in Task 8.
5. **A short window on the results screen** → top-ten rows are cut from the bottom and never overlap or push off the buttons. Manual/screenshot check in Task 5 (run at 1280×400 via `BEVY_BALL_WINDOW=1280x400`).

---

### Task 1: Star goals in levels, and level fixes

Adds the three star keys to levels and their validation; folds in the backlog's fall-zone and `measure_level` items.

**Files:**
- Modify: `src/level/entities.rs` (`Worldspawn`)
- Modify: `src/level/validate.rs`
- Modify: `src/level/mod.rs` (`measure_level`)
- Modify: `tools/levels/original/0{1,2,3,4}_*.nu`, regenerate `assets/levels/original/*.map`
- Modify: `docs/backlog.md`

**Interfaces:**
- Produces: `Worldspawn { title, time_limit, coins_required, star_coins: u32, star_time: f32, star_time_hard: f32 }` (defaults 0); `Worldspawn::star_goals(&self) -> progress::StarGoals` is added in Task 2 (Task 2 owns `StarGoals`).
- Produces: `validate::check_star_goals(coins_required: u32, coins_available: u32, time_limit: f32, star_coins: u32, star_time: f32, star_time_hard: f32) -> Result<(), String>`.

- [ ] **Step 1: Write the failing tests** in `src/level/validate.rs`:

```rust
#[test]
fn star_goals_must_be_achievable_and_ordered() {
    assert!(check_star_goals(2, 3, 60.0, 3, 20.0, 35.0).is_ok());
    assert!(check_star_goals(2, 3, 60.0, 2, 20.0, 35.0).is_err(), "coin star must exceed coins_required");
    assert!(check_star_goals(2, 3, 60.0, 4, 20.0, 35.0).is_err(), "coin star above available coins");
    assert!(check_star_goals(2, 3, 60.0, 3, 0.0, 35.0).is_err(), "time star must be positive");
    assert!(check_star_goals(2, 3, 60.0, 3, 35.0, 20.0).is_err(), "hard time star must be harder");
    assert!(check_star_goals(2, 3, 60.0, 3, 20.0, 60.0).is_err(), "hard star must be below time_limit");
}
```

- [ ] **Step 2: Run** `cargo test --lib star_goals` — Expected: FAIL, `check_star_goals` not found.
- [ ] **Step 3: Implement** `check_star_goals`, call it from `check_level` (reading the three keys; a missing key parses as 0 and therefore fails), and add the three fields to `Worldspawn` with doc comments (they appear in TrenchBroom's FGD).
- [ ] **Step 4: Run** `cargo test --lib star_goals` — Expected: PASS; `cargo test --lib every_shipped` — Expected: FAIL (shipped levels lack star keys).
- [ ] **Step 5: Update the level scripts.**
  - Add one extra coin to level 3 and level 4, off the direct path (level 3: e.g. on the upper platform behind the goal's side; level 4: in the corner's dead end).
  - Raise every `fall_zone` to just under the floors: `box [-2048 -2048 -128] [3072 2048 -64] trigger` (about −2 m to −1 m), above the fell-below line (lowest point −0.25 m minus `FALL_MARGIN` 3 m).
  - Set `star_coins` = total coins (so the coin star means "find them all"), and time thresholds from an estimate: `ideal` = path length to collect every coin and reach the goal ÷ 2.5 m/s (a brisk average at 20° max tilt); `star_time = time_limit − 3·ideal`, `star_time_hard = time_limit − 1.6·ideal`, rounded down to whole seconds. Record each level's numbers and path estimate as a `Ruling:` line in the ledger; the owner tunes them by playing.
  - Regenerate the maps with `nur levels`.
- [ ] **Step 6: `measure_level` only for level scenes.** Write test `measure_level_ignores_non_level_scenes` in `src/level/mod.rs` (trigger `SceneCollidersReady` on a root without `LevelRoot`, assert no `LevelBounds`); watch it fail; add the `LevelRoot` check; watch it pass.
- [ ] **Step 7: Run** `cargo test --lib` — Expected: all pass, including `every_shipped_level_is_valid`.
- [ ] **Step 8: Backlog.** Move the fall-zone and `measure_level` items to "Done" in `docs/backlog.md` with this task's commit.
- [ ] **Step 9: Commit** `feat: star goals in levels; raise fall zones`.

### Task 2: Progress rules (stars, top ten, profiles)

Pure Rust, no ECS: everything about what a win earns and how profiles behave.

**Files:**
- Create: `src/progress.rs` (register `pub mod progress;` in `src/lib.rs`)
- Modify: `src/level/entities.rs` (add `Worldspawn::star_goals`)

**Interfaces:**
- Produces (all `pub`, serde `Serialize`/`Deserialize` where data):
  - `const SAVE_VERSION: u32 = 1; const TOP_TEN: usize = 10; const MAX_NAME_LEN: usize = 12;`
  - `struct StarGoals { coins: u32, time: f32, time_hard: f32 }` (Copy, Default)
  - `type Stars = [bool; 3]` — order: coins, time, time_hard. `fn star_count(stars: Stars) -> u32`
  - `fn stars_for_win(goals: StarGoals, time_left: f32, coins: u32) -> Stars` (`>=` comparisons)
  - `fn level_key(kind: MiniGameKind, file: &str) -> String`
  - `struct SaveData { version: u32, active_profile: Option<String>, profiles: Vec<String>, levels: BTreeMap<String, LevelRecord> }` — `Default` gives `version: SAVE_VERSION`
  - `struct LevelRecord { per_profile: BTreeMap<String, ProfileLevel>, top_ten: Vec<TopTenEntry> }`
  - `struct ProfileLevel { stars: Stars, best_time_left: f32, most_coins: u32 }`
  - `struct TopTenEntry { profile: String, stars: u32, time_left: f32, coins: u32 }`
  - `struct WinReport { run_stars: Stars, new_stars: Stars, level_stars: Stars, rank: Option<usize> }` — `rank` is the 0-based top-ten position, `None` if it didn't make the board
  - `enum NameError { Empty, TooLong, Taken }` with `Display` giving the menu's one-line reason
  - `impl SaveData`: `record_win(&mut self, level_key: &str, profile: &str, goals: StarGoals, time_left: f32, coins: u32) -> WinReport`; `add_profile(&mut self, name: &str) -> Result<String, NameError>` (returns the trimmed name, makes it active); `quick_add_profile(&mut self) -> String` (makes it active); `delete_profile(&mut self, name: &str)` (removes stats, top-ten entries; clears `active_profile` if it was active); `profile_star_total(&self, profile: &str) -> u32`
  - `Worldspawn::star_goals(&self) -> StarGoals`

- [ ] **Step 1: Write the failing tests** in `src/progress.rs` (each one assertion group):
  - `stars_need_each_threshold_exactly` — goals (3, 20, 35): (time 20.0, coins 3) → `[true, true, false]`; (34.9, 2) → `[false, true, false]`; (35.0, 3) → all true.
  - `stars_stack_across_runs` — win 1 earns coins only, win 2 earns both time stars without coins → `level_stars == [true; 3]`, and win 2's `new_stars == [false, true, true]`.
  - `top_ten_ranks_by_stars_then_time_then_coins` — entries inserted out of order end sorted; a 3-star slow run beats a 1-star fast run; equal stars → more time first; equal time → more coins first.
  - `exact_tie_keeps_the_earlier_run_ahead` — two identical wins by A then B → A at 0, B at 1.
  - `top_ten_keeps_ten_and_reports_misses` — 11 wins; the worst gets `rank: None`; length stays 10; one profile can hold several slots.
  - `best_time_and_most_coins_are_independent` — win (30 s, 2 coins) then (10 s, 5 coins) → best 30.0, most 5.
  - `profile_names_are_trimmed_bounded_and_unique` — `"  Sam "` → `"Sam"`; `""`/`"   "` → `Empty`; 13 chars → `TooLong`; `"sam"` after `"Sam"` → `Taken`.
  - `quick_add_picks_the_next_free_player_number` — with "Player 1" and "Player 3" existing → "Player 2", then "Player 4".
  - `deleting_a_profile_removes_its_stats_and_entries` — A and B both on a top ten; delete A → only B's entries and stats remain.
  - `deleting_active_profile_clears_it` — active "A", delete A → `active_profile == None`.
- [ ] **Step 2: Run** `cargo test --lib progress` — Expected: FAIL to compile (module empty).
- [ ] **Step 3: Implement** `src/progress.rs` to the Interfaces above. Insert a new top-ten entry *after* every entry it doesn't beat (that gives "earlier run ahead" on ties), then truncate to `TOP_TEN`. Module doc explains why these rules are plain functions (testable without Bevy).
- [ ] **Step 4: Run** `cargo test --lib progress` — Expected: PASS. Mutation check: flip one tie-breaker comparison, confirm a test fails, restore.
- [ ] **Step 5: Commit** `feat: progress rules for stars, top ten and profiles`.

### Task 3: Saving and loading

**Files:**
- Create: `src/save/mod.rs`, `src/save/native.rs` (`#[cfg(not(target_family = "wasm"))]`), `src/save/web.rs` (`#[cfg(target_family = "wasm")]`)
- Modify: `Cargo.toml` (`directories = "6"` under `[target.'cfg(not(target_family = "wasm"))'.dependencies]`; `web-sys = { version = "0.3", features = ["Window", "Storage"] }` under the wasm target)
- Modify: `src/lib.rs` (`pub mod save;`, add `SavePlugin` in `run()`)

**Interfaces:**
- Consumes: `progress::{SaveData, SAVE_VERSION}`.
- Produces:
  - `#[derive(Resource, Default)] pub struct Save(pub SaveData);` — `GamePlugin` calls `init_resource::<Save>()` so headless tests start empty without touching disk.
  - `#[derive(Resource)] pub struct SaveNotice(pub String);` — present when loading had to set data aside.
  - `pub fn to_ron(data: &SaveData) -> String` (pretty) and `pub fn parse(text: &str) -> Result<SaveData, String>` (errors on bad RON or `version > SAVE_VERSION`).
  - `pub struct SavePlugin;` — `PreStartup`: load into `Save` (+ `SaveNotice` if needed); `Last`: write when `Save` changed since the last write (skip the change made by loading itself).
  - native: `pub fn save_path() -> Option<PathBuf>` (`BEVY_BALL_SAVE` or `ProjectDirs::from("", "", "bevy-ball")` data dir + `save.ron`); `pub fn load_from(path: &Path) -> (SaveData, Option<String>)`; `pub fn store_to(path: &Path, data: &SaveData) -> std::io::Result<()>`.
  - web: `pub fn load() -> (SaveData, Option<String>)`, `pub fn store(data: &SaveData)`.

- [ ] **Step 1: Write the failing tests** (native ones in `native.rs`, using a fresh directory under `std::env::temp_dir()` named per test):
  - `save_round_trips_through_ron` (mod.rs) — a `SaveData` with two profiles, stars and a top ten → `parse(&to_ron(&d)) == Ok(d)`.
  - `newer_version_is_refused` (mod.rs) — RON with `version: 2` → `Err`.
  - `missing_file_starts_empty` — `load_from(nonexistent)` → `(SaveData::default(), None)`.
  - `store_then_load_returns_the_same_data` — and no `.tmp` file is left behind.
  - `unreadable_save_is_kept_aside` — write `"not ron"`, `load_from` → empty data, `Some(notice)` mentioning `save.ron.bad`; `save.ron.bad` contains `"not ron"`; `save.ron` no longer exists.
  - `second_bad_save_does_not_clobber_the_first` — repeat with a different bad text → `save.ron.bad` unchanged, `save.ron.bad.1` holds the new text.
  - `store_holds_the_lock` — while one `store_to` holds `<file>.lock` (take it manually with `File::lock` in the test), `File::try_lock` on the lock file from the test fails; after `store_to` returns, it succeeds. (Shape is the builder's call; it must prove the lock is taken around the write.)
- [ ] **Step 2: Run** `cargo test --lib save` — Expected: FAIL to compile.
- [ ] **Step 3: Implement.** Native `store_to`: create parent dirs, open/create `<file>.lock`, `lock()`, write `<file>.tmp`, `sync_all`, `rename` over `<file>`, drop the lock. Web: `window().local_storage()`, `get_item`/`set_item`; a bad value is copied to `bevy-ball/save.bad` before starting empty. Write failures log a `warn!` and leave `Save` as-is (try again on next change). Module docs explain resources vs files, and why the write happens in `Last`.
- [ ] **Step 4: Run** `cargo test --lib save` and `cargo build --target wasm32-unknown-unknown` (background; long) — Expected: PASS, and the wasm build compiles.
- [ ] **Step 5: Commit** `feat: save progress as RON on desktop and in the browser`.

### Task 4: Menu state, flow, shared UI and navigation

Adds the `Menu` state and the plumbing every screen needs; menu screens themselves are placeholders until Tasks 6–7. Folds in backlog items: loading error, stale HUD, camera first frame.

**Files:**
- Modify: `src/state.rs`, `src/level/mod.rs` (`start_when_level_sets_load`, `spawn_current_level`), `src/minigames/original/mod.rs` (`next_level`, `results_input`), `src/hud.rs`, `src/camera.rs`, `src/lib.rs`
- Create: `src/ui.rs` (move `label`, `button`, test helper `click` out of `hud.rs`), `src/menu/mod.rs`

**Interfaces:**
- Produces:
  - `AppState { Loading, Menu, Playing }`; `#[derive(SubStates)] #[source(AppState = AppState::Menu)] pub enum MenuScreen { #[default] LevelSelect, Profiles, Stats }`.
  - Events (in `src/menu/mod.rs`): `PlayLevel(pub CurrentLevel)` (sets `CurrentLevel`, goes to `Playing`), `BackToMenu` (goes to `Menu`), `ShowScreen(pub MenuScreen)`.
  - `OnEnter(AppState::Menu)`: if `Save.0.active_profile` is `None` → `MenuScreen::Profiles`.
  - `OnExit(AppState::Playing)`: despawn level root, balls, `PlayerCamera`s; remove `Run`, `LevelTitle`, `LevelBounds`.
  - `MenuCamera` (`Camera2d`) spawned on entering `Loading` and `Menu`, with `DespawnOnExit` of that state.
  - `ui.rs`: `pub fn label(text: impl Into<String>, size: f32) -> impl Bundle`; `pub fn button(text: &str, event: impl Event<Trigger<'static>: Default> + Copy) -> impl Bundle` (now also `AutoDirectionalNavigation`, focusable, and observing `Activate`); `#[derive(EntityEvent)] pub struct Activate { #[event_target] pub entity: Entity }`; `pub struct UiPlugin` adding Bevy's `DirectionalNavigationPlugin`/input-focus pieces, a system mapping arrows/D-pad/left stick to `AutoDirectionalNavigator::navigate`, Enter/South → trigger `Activate` on the focused entity, a focus highlight, and `pub fn focus_first_button` used on screen entry (and when the focused entity is despawned).
  - Dev switch: `BEVY_BALL_DEV_LEVEL=n` still skips the menu straight to that level (desktop only).
  - Dev switch: `BEVY_BALL_WINDOW=WxH` sets the window size (desktop only; for Review Focus 5).

- [ ] **Step 1: Write the failing tests** (headless app helper with `StatesPlugin`, `GamePlugin`, a test `LevelSets` stand-in where needed):
  - `menu_opens_on_profiles_without_an_active_profile` / `menu_opens_on_level_select_with_one` (`src/menu/mod.rs`).
  - `play_level_then_back_to_menu_cleans_up` — `PlayLevel` → `AppState::Playing`; spawn a `LevelRoot`, a `Ball`, a `PlayerCamera`, insert `Run`; `BackToMenu` → `AppState::Menu` and all four are gone.
  - `next_on_the_last_level_returns_to_level_select` (`src/minigames/original/mod.rs`) — `CurrentLevel.index` = last; `NextLevel` → `AppState::Menu`, `MenuScreen::LevelSelect`.
  - `screen_entry_focuses_a_button` (`src/ui.rs`) — spawn two `button`s then run `focus_first_button` → `InputFocus` is one of them; despawn it → focus moves to the other.
  - `activating_focused_button_triggers_its_event` (`src/ui.rs`) — like the existing click test, via `Activate`.
  - `hud_clears_without_a_run` (`src/hud.rs`) — HUD fields show empty clock/coins when `Run` is absent.
  - `new_camera_starts_at_its_pose` (`src/camera.rs`) — after `BallSpawned`, the spawned camera's `Transform` equals `camera_pose(&cam, Quat::IDENTITY)`.
- [ ] **Step 2: Run** `cargo test --lib` — Expected: the new tests FAIL (missing state/events/functions).
- [ ] **Step 3: Implement.**
  - `start_when_level_sets_load` goes to `Menu` (or straight to `Playing` with the dev switch). If any level set's load state is `Failed`, show an on-screen error in `Loading` (`label` with the asset path and "see the log") instead of waiting forever.
  - `spawn_current_level` stays on `OnEnter(Playing)`.
  - Esc / gamepad Start or Select during `OriginalPhase::Running` triggers `BackToMenu`. In `results_input`, drop the Enter handler (Activate handles it), keep R/East → Retry, add Esc/Start/Select → `BackToMenu`.
  - Move `label`/`button` into `ui.rs`; HUD imports them.
  - `src/menu/mod.rs`: `MenuPlugin`, the events, `OnEnter(Menu)` screen choice, and a placeholder per screen (title + Back button) so flows are testable; Tasks 6–7 replace them.
- [ ] **Step 4: Run** `cargo test --lib` and `cargo clippy --all-targets --all-features -- -D warnings` — Expected: PASS, clean.
- [ ] **Step 5: Screenshot check:** `BEVY_BALL_SCREENSHOT=<scratch>/m4_t4_menu.png BEVY_BALL_SAVE=<scratch>/t4.ron cargo run` shows the placeholder Profiles screen with a focused button. With `BEVY_BALL_DEV_LEVEL=1`, the level still starts directly.
- [ ] **Step 6: Backlog.** Move loading error, stale HUD and camera items to "Done".
- [ ] **Step 7: Commit** `feat: menu state, shared UI and keyboard/gamepad navigation`.

### Task 5: Recording wins and the new results screen

**Files:**
- Modify: `src/minigames/original/mod.rs` (record on entering Results; `LevelGoals` resource from `start_run`), `src/hud.rs` (`spawn_results`)

**Interfaces:**
- Consumes: `Save`, `SaveData::record_win`, `Worldspawn::star_goals`, `level_key`, `CurrentLevel`, `LevelSets`/`LevelSet` (for the file name), `ui::{button, label}`.
- Produces: `#[derive(Resource)] pub struct LevelGoals(pub StarGoals);` (inserted by `start_run`); `#[derive(Resource)] pub struct LastWin(pub WinReport);` (inserted when a win is recorded, removed by `restart`/leaving `Playing`); `fn record_win_once` running `OnEnter(OriginalPhase::Results)` *before* `spawn_results`.

- [ ] **Step 1: Write the failing tests** (`src/minigames/original/mod.rs`, using the existing headless `app()` helper plus a `Save` with active profile "Sam", a `CurrentLevel`, and a stub level-set lookup):
  - `win_is_recorded_once` — touch the open goal; update several frames; `Save.0.levels[key].top_ten.len() == 1`. Then set `OriginalPhase::Results` again without a new win, and separately press R and Esc in the same frame → still 1.
  - `losing_records_nothing` — touch fall zone → no level record.
  - `win_without_profile_records_nothing` — `active_profile: None` → no record, no panic, results still shown.
  - `win_reports_new_stars` — goals reachable → `LastWin.0.new_stars` matches `stars_for_win`.
- [ ] **Step 2: Run** `cargo test --lib original` — Expected: new tests FAIL.
- [ ] **Step 3: Implement** recording, then rebuild the results panel per the spec: on a win, a stars row (★ earned / ☆ not; new ones highlighted) with the profile's level total, then the top ten in a column with `overflow: Overflow::clip_y()` and flexible height between the heading and the buttons (rows cut from the bottom, buttons always visible), this run's row highlighted; buttons Next / Retry / Menu with initial focus on Next (win) or Retry (loss).
- [ ] **Step 4: Run** `cargo test --lib` — Expected: PASS.
- [ ] **Step 5: Screenshot checks:** win results with a seeded save (several top-ten entries) at the default size and at `BEVY_BALL_WINDOW=1280x400` — rows cut off, buttons fully visible. To force a win quickly, use a temporary 0-coin copy of level 1 with star goals at 0+ thresholds (revert afterwards), as in milestone 3.
- [ ] **Step 6: Commit** `feat: record wins with stars and top ten on the results screen`.

### Task 6: Profiles screen

**Files:**
- Create: `src/menu/profiles.rs`

**Interfaces:**
- Consumes: `Save`, `SaveData::{add_profile, quick_add_profile, delete_profile}`, `NameError`, `ShowScreen`, `ui::*`, `bevy::ui_widgets` text input.
- Produces: `MenuScreen::Profiles` UI: profile list (select → active + `ShowScreen(LevelSelect)`), per-profile Delete → confirm row ("Delete Sam and all Sam's stars?" Yes / No), text input + Add (Enter submits), Quick add, a one-line error for `NameError`, and the `SaveNotice` line if present. Esc/East: back to `LevelSelect` if a profile is active, otherwise nothing.

- [ ] **Step 1: Write the failing tests** (headless, using `ui::click` / `Activate` on spawned buttons found by a marker component per action):
  - `quick_add_creates_and_selects_a_profile` — on Profiles, activate Quick add → `Save` has "Player 1", active, and `MenuScreen::LevelSelect`.
  - `delete_needs_confirmation` — Delete → profile still there; No → still there; Delete → Yes → gone, and focus is on a remaining button.
  - `invalid_name_shows_reason` — submit `"   "` → error text equals `NameError::Empty.to_string()`, no profile added.
- [ ] **Step 2: Run** `cargo test --lib profiles` — Expected: FAIL.
- [ ] **Step 3: Implement.** Rebuild the screen's content when `Save` changes (despawn/respawn the list; refocus via `focus_first_button`).
- [ ] **Step 4: Run** `cargo test --lib` — Expected: PASS.
- [ ] **Step 5: Commit** `feat: profiles screen`.

### Task 7: Level select and stats screens

**Files:**
- Create: `src/menu/level_select.rs`, `src/menu/stats.rs`

**Interfaces:**
- Consumes: `Save`, `progress::{level_key, star_count}`, `LevelSets`/`LevelSet`, `MiniGameKind::ALL`, `PlayLevel`, `ShowScreen`, `ui::*`.
- Produces: `pub fn display_name(file: &str) -> String` in `src/level/mod.rs`. Level titles live inside each `.map`, and loading every map just to label buttons is wasteful, so level-select buttons show the prettified file name (`03_ramp_up.map` → "Ramp Up"); the shipped file names already match their titles. Ledger this as a ruling (spec says "the level's title").
- Produces: Level select: per mini-game section, a grid of level buttons ("Ramp Up", ★★☆, best time) → `PlayLevel`; buttons Stats and Change profile; footer with active profile. Stats: total stars ("7 / 12 ★"), table (level, stars, best time left, most coins), a row's button opens that level's top ten in place, Prev/Next profile buttons (also left/right shoulder or Q/E), Back.

- [ ] **Step 1: Write the failing tests:**
  - `display_name_prettifies_level_files` — `"03_ramp_up.map"` → `"Ramp Up"`, `"01_first_roll.map"` → `"First Roll"`.
  - `choosing_a_level_plays_it` — activate the button for level index 2 → `CurrentLevel.index == 2`, `AppState::Playing`.
  - `stats_total_counts_every_star` — seeded save with 4 stars over two levels → total text "4 / 12".
  - `stats_cycles_through_profiles` — Next profile → shows the next profile's name; wraps around.
- [ ] **Step 2: Run** `cargo test --lib menu` — Expected: FAIL.
- [ ] **Step 3: Implement** both screens.
- [ ] **Step 4: Run** `cargo test --lib` and clippy — Expected: PASS, clean.
- [ ] **Step 5: Commit** `feat: level select and stats screens`.

### Task 8: End-to-end checks, docs and backlog

**Files:**
- Modify: `README.md`, `docs/backlog.md`, `src/minigames/mod.rs` / module docs as needed

- [ ] **Step 1: Flow test** `full_flow_records_one_win` in `src/lib.rs` tests: Loading → Menu (Profiles) → quick add → LevelSelect → `PlayLevel` → simulated win → Results → `BackToMenu` → Menu, with exactly one top-ten entry. Watch it fail first if any piece is missing; otherwise record that it passed on first run and why (all pieces landed in Tasks 4–7).
- [ ] **Step 2: Desktop manual pass** (owner can repeat): every screen by mouse, keyboard-only and gamepad-only (if no gamepad is connected, record that as not verified); delete the active profile; corrupt the save file by hand and relaunch → notice + `.bad`.
- [ ] **Step 3: Browser pass:** `nur wasm --serve`; create a profile, win level 1 (temporary 0-coin map copy, reverted), refresh the page → profile, stars and top ten survive.
- [ ] **Step 4: README:** menus and controls, where the save lives (and `BEVY_BALL_SAVE`), star keys in "Making levels", new dev switch `BEVY_BALL_WINDOW`.
- [ ] **Step 5: Backlog:** confirm the five folded items are in "Done"; check the remaining items against what this milestone touched; add the final review's deferred minors after review.
- [ ] **Step 6: Run** `cargo test`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo fmt --check` — Expected: all clean.
- [ ] **Step 7: Commit** `docs: menus, saves and stars in the README`.
