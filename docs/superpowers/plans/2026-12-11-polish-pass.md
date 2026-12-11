# Polish Pass Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Colour the buttons by role, make a locked goal see-through, move level settings into the level set (so level select can show star goals), stop the ball popping at floor joins, and clear the phone and menu backlog items.

**Architecture:**
- A `ButtonRole` component colours buttons through the existing focus-highlight system.
- `LevelSet` entries become structs carrying each level's settings. Everything that read `Worldspawn` settings, or the saved time limit, reads the set entry instead.
- The pop fix is chosen by a headless physics test that reproduces it.

**Tech Stack:** Bevy 0.20.1, avian3d 0.8, bevy_trenchbroom, RON, wasm-bindgen/web-sys (browser glue).

**Spec:** `docs/superpowers/specs/2026-12-11-polish-pass-design.md`

## Global Constraints

- Desktop and wasm both build. Every task ends with all of the following clean:
  - `cargo test --lib`
  - `cargo fmt --check`
  - `cargo clippy --all-targets --all-features -- -D warnings`
  - `cargo clippy --target wasm32-unknown-unknown -- -D warnings`
- Comments explain Bevy concepts. This is a learning project.
- UI text stays ASCII: the built-in font has no other glyphs.
- Commit messages end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Never commit `.claude/`.
- Old saves must still load (`SAVE_VERSION` stays 1).

## Review Focus

1. A save written by the previous build (with `time_limit: Some(..)` in level records) loads, keeping its stars and top tens.
2. A `set.ron` entry missing a star goal fails to parse or validate. It must never award free stars.
3. Focus after a profile delete: confirming the delete of the last profile, the only profile, or the active profile never leaves focus on nothing or on a hidden button.
4. Rolling slowly across a join must still roll smoothly, and fast across a ramp crest may still leave the floor (that is real physics). Only the flush-join pop is the bug.
5. Retry / Next while *already* fullscreen must not ask again (only re-lock), so it never throws a browser error mid-run.

---

### Task 1: Button roles and colours

**Files:**
- Modify: `src/ui.rs` (colours, `ButtonRole`, `show_focus`)
- Modify: call sites in `src/hud.rs`, `src/menu/level_select.rs`, `src/menu/profiles.rs`, `src/menu/stats.rs`

**Interfaces:**
- Produces: `pub enum ButtonRole { Go, Redo, Menu }`, a `Component`. A button without one stays neutral (today's grey). It is added next to a button bundle, e.g. `(button("Next  (Enter)", NextLevel), ButtonRole::Go)`.
- Produces: `fn button_colour(role: Option<ButtonRole>, focused: bool) -> Color` (private, tested).

- [ ] **Step 1: Write the failing tests** in `src/ui.rs` tests:
  - `button_colours_follow_the_role`: `button_colour(Some(Go), false)` is greenish (`g` > `r` and `g` > `b`); `Redo` is reddish; `Menu` is bluish; `None` equals today's `BUTTON_IDLE`. For each role, the focused colour differs from the idle one and is lighter (higher luminance via `Color::luminance()`).
  - `show_focus_colours_a_role_button`: a world with a `Focusable` button entity having `ButtonRole::Redo` and `BackgroundColor`. Run `show_focus` unfocused and assert its colour equals `button_colour(Some(Redo), false)`. Focus it and assert `button_colour(Some(Redo), true)`.
- [ ] **Step 2: Run** `cargo test --lib ui::` → FAIL (`ButtonRole` not found).
- [ ] **Step 3: Implement**:
  - Add `ButtonRole` and `button_colour`. Make `show_focus` read `Option<&ButtonRole>`. Tap buttons (the HUD ones) also need colouring, so the colour system must cover entities with `Button` + `ButtonRole` even without `Focusable`; those are never focused.
  - Shades:

    | Role | Idle | Focused |
    |------|------|---------|
    | Go | `srgb(0.16, 0.55, 0.28)` | `srgb(0.30, 0.78, 0.42)` |
    | Redo | `srgb(0.62, 0.20, 0.18)` | `srgb(0.86, 0.34, 0.30)` |
    | Menu | `srgb(0.18, 0.34, 0.66)` | `srgb(0.32, 0.52, 0.90)` |

  - Tag the call sites with roles:
    - **Go:** Next, profile Add, Quick add.
    - **Redo:** Retry (both), profile Delete, delete Yes.
    - **Menu:** HUD Menu, results Menu, Calibrate, Set level now, Stats, Change profile, Motion toggle, stats Back, Close, `< (Q)`, `(E) >`, delete No.
    - **Neutral:** level tiles, profile rows (`Select`) and stats rows.
- [ ] **Step 4: Run** `cargo test --lib` → PASS.
- [ ] **Step 5: Commit** `feat: colour buttons by what they do`.

### Task 2: Level settings live in the level set

**Files:**
- Modify: `src/level/mod.rs` (`LevelSet`, new `LevelEntry`), `src/level/entities.rs` (`Worldspawn` keeps no settings), `src/level/validate.rs`
- Modify: `assets/levels/original/set.ron`, `assets/levels/original/0{1..4}_*.map` (remove the settings keys from `worldspawn`)
- Modify: `src/minigames/original/mod.rs` (`start_run` reads the entry; remove `note_time_limit`), `src/progress.rs` (remove `LevelRecord::time_limit`, `elapsed`, `note_time_limit`), `src/hud.rs`, `src/menu/stats.rs`, `src/menu/level_select.rs`, `src/save/mod.rs` tests, and every test building a `LevelSet`

**Interfaces:**
- Produces, in `src/level/mod.rs`:
  ```rust
  #[derive(Deserialize, Debug, Clone, PartialEq)]
  pub struct LevelEntry {
      pub file: String,
      pub title: String,
      pub time_limit: f32,
      pub coins_required: u32,
      pub stars: StarGoals, // no #[serde(default)] anywhere: every field is required
  }
  pub struct LevelSet { pub levels: Vec<LevelEntry> }
  ```
  Also `#[cfg(test)] pub fn LevelEntry::test(file: &str) -> LevelEntry`, with title = `display_name(file)`, `time_limit: 60.0`, `coins_required: 0`, and `stars: StarGoals { coins: 0, time: 10.0, time_hard: 50.0 }`.
- Produces: `pub fn format_elapsed(time_limit: f32, time_left: f32) -> String` in `src/hud.rs`. It is now non-optional and keeps the `" s"` unit.
- Consumes: `StarGoals` (`src/progress.rs`), which needs `Deserialize` (it already derives it).
- The new `set.ron`, with values copied from today's maps:
  ```ron
  (levels: [
      (file: "01_first_roll.map", title: "First Roll", time_limit: 60.0, coins_required: 2,
       stars: (coins: 3, time: 48.0, time_hard: 53.0)),
      (file: "02_narrow_bridge.map", title: "Narrow Bridge", time_limit: 45.0, coins_required: 2,
       stars: (coins: 3, time: 28.0, time_hard: 36.0)),
      (file: "03_ramp_up.map", title: "Ramp Up", time_limit: 60.0, coins_required: 3,
       stars: (coins: 4, time: 35.0, time_hard: 46.0)),
      (file: "04_corner.map", title: "Corner", time_limit: 60.0, coins_required: 3,
       stars: (coins: 4, time: 29.0, time_hard: 43.0)),
  ])
  ```

- [ ] **Step 1: Write the failing tests:**
  - `src/level/mod.rs`, `set_entries_need_every_star_goal`:
    - The entry above for Narrow Bridge parses (`ron::from_str::<LevelSet>`) to the expected `LevelEntry`.
    - The same text with `time_hard: 36.0` removed fails to parse.
  - `src/save/mod.rs`, replacing `saves_from_before_time_limits_still_load`, `saves_with_a_time_limit_still_load`: take a save's RON with a level record, insert `time_limit: Some(60.0),` after its `top_ten` list, and check `parse` gives the same `SaveData`.
  - `src/minigames/original/mod.rs`, `a_run_starts_with_the_sets_settings`: with `app_with_set(1)` and the set's entry 1 having `time_limit: 45.0, coins_required: 2` and custom stars, triggering the run start gives:
    - `Run` with `time_limit == 45.0` and `coins_required == 2`;
    - `LevelGoals` equal to the entry's stars;
    - `LevelTitle` equal to the entry's title.

    Run start is factored as `fn start_attempt(commands: &mut Commands, entry: &LevelEntry)`, called from `start_run` and tested directly with `World::commands` plus `flush`.
  - `src/menu/stats.rs`, `stats_show_time_taken`: keep it, but the limit now comes from the set entry (`time_limit: 60.0`) instead of `note_time_limit`.
- [ ] **Step 2: Run** `cargo test --lib` → FAIL to compile (`LevelEntry` missing).
- [ ] **Step 3: Implement**:
  - Change `LevelSet` and rewrite `set.ron`.
  - Remove the six settings keys from each map's worldspawn. Remove `title`, `time_limit`, `coins_required`, the star fields and `star_goals()` from `Worldspawn`. Keep it as a fieldless solid class with the `convex_collider` hook, and update its doc comment and the removed test.
  - `start_run` looks up `CurrentLevel` in the set, logs `error!` and returns if it's missing, then calls `start_attempt`.
  - Remove the saved time limit (field, `elapsed`, `note_time_limit`, the `note_time_limit` system and its tests).
  - Stats, level select and the results screen take the limit from the set entry. The results screen uses `Run`'s `time_limit`.
  - Stats and level select show `entry.title` where they showed `display_name(file)`.
- [ ] **Step 4: Update the validator:** `every_shipped_level_is_valid` iterates `set.levels`. For each entry it opens `entry.file` and checks:
  - `coins_required <= coins_available`;
  - `time_limit > 0`;
  - `check_star_goals(entry.coins_required, coins_available, entry.time_limit, entry.stars.coins, entry.stars.time, entry.stars.time_hard)`;
  - every brush.

  It no longer reads worldspawn properties.
- [ ] **Step 5: Run** `cargo test --lib` → PASS. Check that `cargo run` loads a level and plays it, with the title shown.
- [ ] **Step 6: Commit** `refactor: level settings live in the level set`.

### Task 3: Level select shows the star goals

**Files:**
- Modify: `src/menu/level_select.rs`

**Interfaces:**
- Consumes: `LevelEntry` (Task 2), `stars_text`'s marks (`[*]`/`[ ]`) from `src/ui.rs`.
- Produces: `fn goals_text(entry: &LevelEntry, earned: [bool; 3]) -> String`.

- [ ] **Step 1: Write the failing test** `goals_show_coins_and_finish_within_times`, for an entry with `time_limit: 45.0` and `stars: (coins: 3, time: 28.0, time_hard: 36.0)`:
  - `goals_text(&entry, [true, true, false]) == "[*] 3 coins  [*] in 17 s  [ ] in 9 s"`;
  - `goals_text(&entry, [false; 3])` starts with `"[ ] 3 coins"`.

  The times are `time_limit - time` and `time_limit - time_hard`, formatted with `format_time` and trimmed of a trailing `.0`, so `17.5` stays `17.5`.
- [ ] **Step 2: Run** `cargo test --lib level_select` → FAIL.
- [ ] **Step 3: Implement** `goals_text`. The tile's detail line becomes `goals_text(entry, earned)`, where `earned` is the active profile's stars, or all `false`. It replaces the `best ... / not won yet` line.
- [ ] **Step 4: Run** `cargo test --lib` → PASS. Take a screenshot at 800×360 with the preview, to check that tiles fit two per row.
- [ ] **Step 5: Commit** `feat: level select shows each star's goal`.

### Task 4: No pop at floor joins

**Files:**
- Modify: `src/ball.rs` (tests, and possibly the ball bundle) or a new `src/level/joins.rs` (if a collision hook)
- Fallback: `assets/levels/original/02_narrow_bridge.map`, `03_ramp_up.map`

**Interfaces:**
- Consumes: `physics_app`, `ball_bundle`, `BALL_RADIUS` in `src/ball.rs` tests.

- [ ] **Step 1: Write the failing test** `rolling_across_a_flush_join_stays_on_the_floor` in `src/ball.rs`:
  - **Setup:** one static body with a `Collider::compound` of two `Collider::cuboid(4.0, 0.25, 4.0)` boxes. The first is centred at `(-2, -0.125, 0)` and the second at `(2, -0.125, 0)`, so their tops are both at y = 0 and they meet at x = 0. This mirrors how a level's brushes become one convex compound.
  - **Run:** for start speeds of 3, 6 and 9 m/s, spawn the ball at `(-1.5, BALL_RADIUS, 0)` with `LinearVelocity(Vec3::X * speed)` and no tilt, then step 90 frames.
  - **Assert:** the ball's highest `y` stays below `BALL_RADIUS + 0.02`.
  - **If it doesn't fail:** try two separate static bodies instead of a compound. If it still doesn't fail, load the real map, using the scene-collider path the ball tests already use for `SceneCollidersReady`. Rule on whichever reproduces the pop, and ledger it.
- [ ] **Step 2: Run** `cargo test --lib flush_join` → FAIL, with the highest `y` printed.
- [ ] **Step 3: Implement the first fix that makes it pass without breaking any other ball test.** Try them in this order:
  1. The ball's `SpeculativeMargin` (avian3d), set to zero or a small value. Speculative contacts against the next box's edge are a known source of ghost bumps.
  2. A `CollisionHooks::modify_contacts` for ball contacts with static level colliders. When a contact's point lies within 0.01 m of the plane the ball is resting on (the ball's lowest point) and its normal tilts away from up by less than 60°, set the normal to up. Document it as a fix for "internal edges".
  3. **Fallback (geometry):** reshape the joins on Narrow Bridge and Ramp Up so the walkable top along the main path is a single brush, then check the shipped maps with the validator.

  Ledger which fix was used and why the earlier ones failed.
- [ ] **Step 4: Add a guard test** `a_ball_rolling_off_a_crest_still_flies`: a box whose top ends at a 1 m drop, with the ball at 9 m/s. Its `y` must fall at least 0.3 m below the top within 60 frames *after* it passes the edge, by flying, not by snapping down. This ensures the fix didn't glue the ball to the floor.
- [ ] **Step 5: Run** `cargo test --lib` → PASS. Run `cargo run`, play Narrow Bridge and Ramp Up, and roll fast over the joins.
- [ ] **Step 6: Commit** `fix: the ball no longer pops up where floor blocks meet`.

### Task 5: Phone fixes (fullscreen on Retry/Next, wake lock, Motion toggle)

**Files:**
- Modify: `src/input/sensors_web.rs`, `src/menu/level_select.rs`

**Interfaces:**
- Consumes: `RetryLevel` and `NextLevel` (`src/minigames/original`), `PlayLevel`, `MotionToggleButton`.

- [ ] **Step 1: Write the failing test** `motion_toggle_appears_when_sensors_do`, in `src/menu/mod.rs` tests. Use the helpers from `motion_toggle_appears_only_with_a_sensor`:
  - Open level select with no reading, and assert there's no `MotionToggleButton`.
  - Set `MotionReading { available: true, .. }`, run two updates, and assert there's exactly one.
- [ ] **Step 2: Run** → FAIL (the toggle only appears on rebuild).
- [ ] **Step 3: Implement**:
  - **Toggle:** a level-select system with `run_if(resource_changed::<MotionReading>)` that spawns the toggle into the button row when `available` and none exists. Mark the row with a `LevelSelectActions` marker so the system can find it.
  - **Fullscreen on Retry and Next:** in `sensors_web.rs`, observe `RetryLevel` and `NextLevel` with the same handler as `PlayLevel`. Factor the body into `fn ask_fullscreen_landscape(choice, reading)`. These are taps on the results screen, so they count as user gestures. When already fullscreen, it only re-locks; that's existing behaviour.
  - **Wake lock:** a `thread_local!` `IN_RUN: Cell<bool>`, set true on `wake_lock_on_ball_spawn` and false in `release_wake_lock`'s system on `OnEnter(AppState::Menu)`. In the request's resolve callback, if `!IN_RUN`, release the new sentinel at once instead of keeping it. `relock_when_visible` also returns early unless `IN_RUN`.
- [ ] **Step 4: Run:**
  - `cargo test --lib` → PASS;
  - `cargo clippy --target wasm32-unknown-unknown -- -D warnings` → clean;
  - `nur wasm` builds.
  - **Browser pass:** start a level with synthetic events (README snippet), win or fail, press Retry, and check the console logs "Motion play: asking for fullscreen and landscape" again.
- [ ] **Step 5: Commit** `fix: phone fullscreen on Retry/Next, no stray wake lock, Motion toggle shows at once`.

### Task 6: Menu fixes (Back cancels a delete; focus after a delete)

**Files:**
- Modify: `src/menu/mod.rs` (`menu_back`), `src/menu/profiles.rs`

**Interfaces:**
- Consumes: `PendingDelete`, `ProfileAction`, `DefaultFocus`, `InputFocus`.

- [ ] **Step 1: Write the failing tests** in `src/menu/mod.rs` tests (the profile tests live there, with `press`):
  - `back_cancels_a_pending_delete`: on Profiles, with no active profile and one profile, press `Delete(0)` and then Esc, and update. `PendingDelete` is `None`, the screen is still Profiles, and the profile still exists. Do it again with an active profile: the first Esc only cancels and stays on Profiles.
  - `focus_after_delete_is_sensible`. With profiles `["A", "B", "C"]`:
    - **Cancel:** `Delete(1)` then `ConfirmDelete(false)`. After two updates, focus is on profile B's `Delete` button.
    - **Confirm:** `Delete(1)` then `ConfirmDelete(true)`. Focus is on C's `Select` button, which is now row 1.
    - **Confirm the last profile:** focus is on the new last profile's `Select`.
    - **Confirm the only profile:** focus is on the name box.
- [ ] **Step 2: Run** → FAIL.
- [ ] **Step 3: Implement**:
  - **Back:** `menu_back` first clears a pending delete (`PendingDelete(Some(_))` → `None`) and stops. Otherwise it behaves as today.
  - **Focus:** profiles keeps a `FocusAfterRebuild` resource, holding `Option<FocusTarget>` with variants `Select(usize)`, `Delete(usize)` and `NameBox`. `on_action` sets it on confirm or cancel. The list rebuild sets `InputFocus` to the matching new entity and clears it. Clamp the index to the list length, and use `NameBox` when the list is empty.
  - Move the two backlog items to Done.
- [ ] **Step 4: Run** `cargo test --lib` → PASS.
- [ ] **Step 5: Commit** `fix: Back cancels a profile delete, and focus lands sensibly after one`.

### Task 7: A locked goal looks like a ghost

The owner asked for this after the design: while the goal is closed, it is semi-transparent.
When it opens it is solid, as today. The beacon keeps its red/green light.

**Files:**
- Modify: `src/minigames/original/mod.rs` (`show_goal_lock`, plus the level-ready step that sets up the ghost material)

**Interfaces:**
- Consumes: `Goal`, the goal brush meshes (children of the `Goal` entity, each with a `MeshMaterial3d<StandardMaterial>` from bevy_trenchbroom), `Run::goal_unlocked`.
- Produces: `#[derive(Component)] struct GoalLook { solid: Handle<StandardMaterial>, ghost: Handle<StandardMaterial> }` on each goal mesh entity.

- [ ] **Step 1: Write the failing test** `locked_goal_is_a_ghost`:
  - **Setup:** a headless app with `AssetPlugin` and `init_asset::<StandardMaterial>()`, a `Goal` entity with a child holding `MeshMaterial3d(solid)` (an opaque `StandardMaterial`), and a `Run` needing 1 coin.
  - **Locked:** after the set-up step and an update, the child's material is not `solid`. Its asset has `alpha_mode == AlphaMode::Blend` and `base_color.alpha()` at or below 0.5.
  - **Open:** after `run.0.collect(1)` and an update, the child's material is `solid` again.
  - **Shared texture:** the `solid` asset itself is unchanged (it's opaque, with alpha 1).
- [ ] **Step 2: Run** → FAIL.
- [ ] **Step 3: Implement**:
  - When the level is ready (in `start_run`'s goal loop, or an observer on `SceneCollidersReady` after it), give each goal mesh descendant a `GoalLook`. Its `ghost` is a clone of the solid material with `alpha_mode: AlphaMode::Blend` and the base colour's alpha at `0.35`, added as a new asset. Never mutate the shared one: other brushes with the same texture would turn see-through too.
  - `show_goal_lock` also swaps each `GoalLook` entity's `MeshMaterial3d` to `ghost` or `solid`.
  - A comment explains Bevy's alpha modes (`Opaque`, `Blend`) and why blended meshes are sorted and drawn after opaque ones.
- [ ] **Step 4: Run** `cargo test --lib` → PASS. In `cargo run`, check the goal is see-through until enough coins are collected, then solid.
- [ ] **Step 5: Commit** `feat: a locked goal is see-through`.

### Task 8: Backlog bookkeeping and the final check

**Files:**
- Modify: `docs/backlog.md`, `README.md` (the dev section mentions tuning in maps, if so)

- [ ] **Step 1:** In `docs/backlog.md`:
  - **Done, with commit hashes:**
    - the owner's phone check (directions right; fullscreen and landscape work; screen stays awake);
    - Retry/Next fullscreen;
    - wake lock pending;
    - star goals missing;
    - delete focus;
    - Back cancels a delete;
    - the Motion toggle appearing (new);
    - the bridge pop (new).
  - **Open (new item):** `tilt feel per level: sensor_full_tilt could become a set.ron setting (owner, M5 phone check)`.
  - **Open, unchanged:** smoothing ("no jitter seen on the owner's phone; revisit only if reported").
- [ ] **Step 2:** If the README or `docs/` describe putting `time_limit` / star keys in TrenchBroom, point them at `set.ron` instead (`grep -rn "star_time\|time_limit" README.md docs/`). Leave the old milestone specs and plans as they are, since they're history.
- [ ] **Step 3:** Run all four Global Constraint commands → clean.
- [ ] **Step 4: Commit** `docs: backlog after the polish pass`.
