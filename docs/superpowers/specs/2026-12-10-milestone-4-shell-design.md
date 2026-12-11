# Milestone 4: menu, profiles, stars and leaderboards — design

Addendum to [the bevy-ball design](2026-12-10-bevy-ball-design.md) (its "Milestones" item 4,
"Shell"). Everything in the main design still holds unless this document says otherwise.

## Intent and why

bevy-ball is for playing with friends on one device, without networking. Milestones 1–3 made
the "original" mini-game playable, but the app drops you straight into level 1 and forgets
everything when it closes. Milestone 4 gives it a front end and a memory:

- everyone on the couch has a **profile** (a name),
- each level has **three stars** to earn, Tony Hawk style, so a level is worth replaying after
  you've beaten it,
- each level keeps a **top ten** table, so "who's fastest on Ramp Up" has an answer,
- and all of it survives closing the game, on desktop and in the browser.

## Goals

- A menu between loading and playing: profile picker, level select, stats screen.
- Profiles: create (type a name, or quick-add a default name), pick, delete. One active profile,
  remembered between launches.
- Three stars per level, defined in the level file, earned once per profile and kept forever.
- A top-ten table per level, shown on the results screen (as much as fits) and on the stats
  screen.
- Saving and loading all of the above: a RON file on desktop, `localStorage` in the browser.
- Menus usable by mouse/tap, and by keyboard or gamepad.

## Non-goals (for now)

- Several active profiles at once (couch co-op is milestone 7).
- Unlocking levels or anything else with stars. All levels are open (owner's decision);
  stars are for bragging and replay value. Unlocks may come later, which is one reason stars
  are kept per profile.
- History or charts of every attempt. The owner chose per-level leaderboards over history.
- Cloud sync, import/export of saves, renaming profiles.
- Running two copies of the game at once (owner's decision). Saving is "last write wins":
  the lock below stops two copies from *corrupting* the file, but a second copy's progress can
  still be overwritten. One device, one copy; couch co-op is several players in *one* copy.
- Pausing. Esc during a run abandons it and returns to the menu (below), nothing more.

## Anti-goals (failure even if it works)

- Losing someone's stars or leaderboard entries: a crash mid-save, a corrupt file, or a format
  change must never silently wipe the save.
- A menu that only works with a mouse. A friend holding a gamepad must be able to get from the
  menu into a level and back without reaching for the keyboard.
- Typing required on phones. Phones must be able to create a profile with taps only.
- Leaderboards that can be gamed by accident, e.g. a run counted twice, or a failed run listed.

## Constraints

- Bevy 0.20 UI only: plain `Node`s, the existing `button`/`label` helpers (move them out of
  `hud.rs` into a shared `ui` module), `bevy::ui_widgets::TextInput` for typing names, and
  Bevy's automatic directional navigation (`bevy_input_focus`, `AutoDirectionalNavigation`)
  for keyboard/gamepad.
- Desktop and wasm must both work and build in CI. Android comes in milestone 6 and should only
  need a new storage backend, not a redesign.
- Keep the code a good read for someone learning Bevy: comments explain the Bevy idea, not just
  the line.

## Approaches considered (storage)

1. **Our own small `save` module (chosen).** One `SaveData` value serialised as RON. Desktop
   writes `save.ron` to the platform data folder (via the `directories` crate); wasm stores the
   same RON string in `localStorage` (via `web-sys`). About 60 lines behind `load()`/`save()`,
   testable as a round trip, and the file stays readable.
2. `bevy_pkv` crate: ready-made key-value store with a browser backend, but desktop stores a
   binary database, not readable RON, and the crate must keep pace with Bevy releases (could
   pin us to an old Bevy). No less code for us.
3. One file per profile: easy profile deletion, but the top ten mixes profiles and must live in
   a shared file anyway, which then has to be kept in sync.

Owner chose 1.

## Design

### States and flow

```
AppState: Loading ──► Menu ◄──► Playing
                       │
             MenuScreen (sub-state of Menu):
               Profiles ◄──► LevelSelect ◄──► Stats
```

- `AppState` gains `Menu`. `Loading` waits for the level sets *and* the save, then goes to
  `Menu`.
- `MenuScreen` sub-state: `Profiles`, `LevelSelect`, `Stats`. On entering `Menu`, the screen is
  `LevelSelect` if there is an active profile, otherwise `Profiles`.
- From `LevelSelect`, choosing a level sets `CurrentLevel` and goes to `Playing` (which spawns
  the level as today).
- In `Playing`: Esc (keyboard) or Start/Select (gamepad) during a run abandons it (nothing is
  recorded) and returns to `Menu`. The results screen gains a **Menu** button alongside Next
  and Retry. *(Builder's-check call:)* results-screen keys are Esc or gamepad Select/Start =
  Menu, R or gamepad East = Retry, and Enter or gamepad South presses the focused button.
  Focus starts on Next after a win and on Retry after a loss, so Enter still means "next"
  without a separate shortcut (the old Enter handler goes away, so one press can't do two
  things).
- **Next** on the last level of a set returns to `LevelSelect` instead of wrapping to level 1.
- Leaving `Playing` despawns the level, balls, camera, HUD and `Run`.
- If the level set or the save cannot be loaded, `Loading` shows an error message on screen
  instead of a black window (folds in a backlog item; see "Backlog items folded in").

### Menu screens

All screens: a title, a column/grid of buttons, and a footer with the active profile's name.
Every button is reachable by directional navigation and activated by click/tap, Enter, or
gamepad South. Esc / gamepad East goes back one screen.

- **Profiles.** A list of profiles (tap to make active and go to `LevelSelect`), each with a
  delete button that asks to confirm ("Delete Sam and all Sam's stars? Yes / No"). Below:
  - a `TextInput` and **Add** button (shown on all platforms; on phones it simply isn't
    needed), and
  - **Quick add**, which creates the next free default name: "Player 1", "Player 2", …
  - Names: trimmed, 1–12 characters, unique ignoring case. Invalid names show a one-line
    reason under the input.
- **Level select.** One section per mini-game in `MiniGameKind::ALL` (only "Original" today),
  each a grid of level buttons in set order. Each button shows the level's title, the active
  profile's stars for it (★★☆), and its best time left. Buttons for **Stats** and
  **Change profile**.
- **Stats.** For the active profile: total stars ("7 / 12 ★"), then a table with a row per
  level: stars held, best time left, most coins. Choosing a row shows that level's top ten.
  Left/right (or buttons) cycle through profiles, so friends can compare.

### Stars

- Three per level, defined as new `worldspawn` keys (shown in TrenchBroom via the FGD):
  - `star_coins`: collect at least this many coins (value-weighted, like `coins_required`).
  - `star_time`: finish with at least this many seconds left (the easier time star).
  - `star_time_hard`: finish with at least this many seconds left (the harder time star).
- **Stars are only awarded on a win** (reaching the open goal). A run that collects 5 coins and
  then falls earns nothing.
- Stars **stack across runs** (owner's decision): earn the coin star one run and the time stars
  on others; the profile keeps all three. Each star is earned once and kept.
- The level validation test (`src/level/validate.rs`) additionally checks, for every shipped
  level:
  `coins_required < star_coins ≤ total coin value` and
  `0 < star_time < star_time_hard < time_limit`.
  The coin star must ask for more than `coins_required`, so levels need spare coins. Levels 3
  and 4 currently have exactly `coins_required` coins and each get at least one extra coin
  (off the direct path, so the coin star means exploring).
- Thresholds for the four shipped levels are set by playing them (builder's call, see "Left to
  the builder"); the easy time star should be reachable on a clean first win, the hard one
  should need a good line.

### Top ten

- Per level, across all profiles. One entry per winning run: profile name, stars earned *in
  that run* (0–3), time left, coins.
- Ranked by stars in that run (more first), then time left (more first), then coins (more
  first); exact ties keep the earlier run ahead.
- Kept to 10 entries. A profile can hold several slots (arcade style).
- Only wins enter. Each win is recorded exactly once, when the results screen is reached.
- Deleting a profile removes its entries from every top ten.

### Results screen (changes to the existing panel)

On a win, below "Goal!":
1. A row of three stars for this run: earned / not earned, with **newly** earned stars (not
   held by this profile before) highlighted, plus the profile's total for the level.
2. The top ten, as many rows as fit the window height (render all 10 in a clipped column;
   rows that don't fit are cut off from the bottom). This run's row is highlighted if it made
   the board.
3. Buttons: Next, Retry, Menu.

On a failure: unchanged, plus the Menu button.

### Profiles and stats data

Per profile, per level (keyed by mini-game key + level file name, e.g.
`"original/03_ramp_up.map"`, so reordering `set.ron` or adding levels never scrambles saves):
stars held (three flags), best time left, most coins. "Best time left" and "most coins" are
tracked independently (they may come from different runs). *(Builder's-check call:)* only wins
update them, like stars and the top ten, so the save is written once per win and a level never
shows coins without a time.

### Save format and storage

```rust
SaveData {
    version: u32,                  // 1 for this milestone
    active_profile: Option<String>,
    profiles: Vec<String>,         // in creation order
    levels: BTreeMap<String, LevelRecord>,   // key: "original/03_ramp_up.map"
}
LevelRecord {
    per_profile: BTreeMap<String, ProfileLevel>, // stars: [bool; 3], best_time_left, most_coins
    top_ten: Vec<TopTenEntry>,                   // profile, stars, time_left, coins
}
```

(Shapes, not exact Rust: the builder picks field types and derives.)

- RON, pretty-printed. `SaveData` lives in a Bevy `Resource`; game code changes the resource
  and a system writes it out when it has changed (at most once per frame).
- **Desktop:** `<data dir>/bevy-ball/save.ron`, data dir from `directories::ProjectDirs`.
  Written to `save.ron.tmp` then renamed over `save.ron`, so a crash mid-write can't leave a
  half-written save. Each write holds an exclusive lock on `<data dir>/bevy-ball/save.lock`
  (the standard library's `File::lock`, no extra crate) for the whole tmp-write-and-rename, so
  two copies of the game can never interleave their writes and corrupt the file.
- **wasm:** `localStorage` key `bevy-ball/save`, value is the same RON string. (A single
  `setItem` call replaces the value whole, so no lock is needed.)
- **Loading failures:** no save → start empty. A save that fails to parse, or has a `version`
  newer than the game knows → keep the bad data (desktop: rename to `save.ron.bad`; wasm: copy
  to key `bevy-ball/save.bad`), log a warning, start empty, and show a one-line notice on the
  menu ("Couldn't read the save file; started fresh. The old file was kept as save.ron.bad").
  Never overwrite unreadable data silently.
- **Versioning:** `version: 1` now. A future format change bumps it and adds a migration from
  the previous version; this milestone only needs the field and the "newer than known" check.
- A dev switch `BEVY_BALL_SAVE=<path>` (desktop only) overrides the save location, for testing
  without touching the real save, like the existing `BEVY_BALL_DEV_*` switches.

### Backlog items folded in

From `docs/backlog.md` — this milestone touches the code these live in, so fix them as part of
the relevant work and move them to "Done":

- loading: on-screen error when `set.ron` (or the save) fails to load,
- hud: clear stale clock/coins/title while there's no `Run` (the HUD is reworked for the menu
  flow anyway),
- camera: spawn the camera at its computed pose (cameras are now despawned/respawned on every
  Menu → Playing),
- levels: raise `fall_zone`s to just under each floor (levels 1–4 are edited for star keys and
  extra coins anyway),
- levels: `measure_level` only reacts to `LevelRoot` scenes.

### Tests

Unit / headless tests (no window), in the style of milestones 1–3:
- save: RON round trip; parse failure keeps the bad data and starts empty; newer `version` is
  refused the same way; desktop tmp-then-rename (test against a temp dir via the save-path
  override).
- stars: awarded only on a win; each threshold boundary (exactly `star_time` seconds left earns
  it); stacking across runs; "newly earned" detection.
- top ten: ranking order including each tie-breaker; truncation to 10; a profile in several
  slots; a losing run never enters; deleting a profile removes its entries.
- profiles: name validation (trim, length, case-insensitive uniqueness); quick-add picks the
  next free "Player N".
- flow: a headless app goes Loading → Menu → Playing → (win) Results → Menu, and the win is
  recorded exactly once.
- validation: the new star rules on every shipped level.

Manual (and screenshot) checks: every menu screen by mouse, by keyboard only, and by gamepad
only; the results screen in a short window (fewer top-ten rows) and a tall one; the browser
build saves and reloads across a page refresh.

## Left to the builder

- Star thresholds for the four shipped levels (play them; record the reasoning in the plan's
  ledger).
- Where the extra coins go in levels 3 and 4.
- Exact layout, colours and fonts of the menu screens, within the existing HUD style.
- Whether `save` is one module or `save/{mod,native,web}.rs`.
- How the text input is focused and submitted (Enter submits).
- How "as many rows as fit" is measured, as long as it degrades by dropping rows from the
  bottom, never by overlapping the buttons.
