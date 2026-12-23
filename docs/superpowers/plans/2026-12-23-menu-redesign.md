# Menu Redesign and Second Polish Pass Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Home screen with a page per mini-game that fits phones both ways up, with real icons in the menu and in the game.

**Architecture:** One trimmed font file replaces Bevy's default font, so every existing `Text` can show icons. `MenuScreen` gains `Home` and `Game`; a `MenuGame` resource says which mini-game the `Game` and `Stats` screens show. All menu screens share one frame (fixed header, scrolling list, fixed footer) and a menu-only UI scale.

**Tech Stack:** Rust, Bevy 0.20.1, nushell (`nur`), Python `fonttools` (font task only), `skrifa` (dev-dependency, already in the lock file).

**Spec:** `docs/superpowers/specs/2026-12-23-menu-redesign-design.md`

## Global Constraints

- Sizes to check everywhere: 390×844, 844×390, 1280×720.
- Menu scale: shorter side / 480, clamped to 0.5..=1. In-game scale stays `ui_scale_for`.
- Level buttons: minimum width 300 units. Buttons: at least 54 units tall. Content: at most 1240 units wide. No menu screen needs more than 480 units of width.
- Font: Meslo LG S, Nerd Fonts v3.4.0, `MesloLGSNerdFontPropo-Regular.ttf`; icons only from Material Design Icons.
- `fonttools` goes only in a git-ignored venv in the project, never the global Python.
- Licence Apache-2.0 for font and icons; no other icon sets in the file.
- Button colours: green go, red retry/delete, blue menus and settings.
- An icon stands alone only for Back, delete, and previous/next profile.
- The save format doesn't change.
- Comments teach Bevy concepts, as in the rest of the code. Commits are conventional and end with the co-author line. Never commit `.claude/`.

## Review Focus

- Turning the phone with a page open: the list re-flows, focus stays, Back and Stats stay on screen. (Task 4)
- A profile name of twelve wide letters: the header still fits 480 units. (Task 4)
- A mini-game with no levels: its card says 0 levels, and its page opens and goes back. (Task 3)
- Deleting the active profile after opening Profiles from a page: Back does nothing until one is picked, then it returns to that page. (Task 3)
- Switching profile from a page: the page comes back with the new profile's stars. (Task 3)

## Files

| File | Responsibility |
|------|----------------|
| `src/icons.rs` (new) | The icon characters, and `ALL` |
| `src/font.rs` (new) | Embeds the font and makes it the default |
| `tools/fonts/subset.nu` (new), `nurfile` | Make the font file (`nur font`) |
| `assets/fonts/` (new) | The font, `LICENSE.txt`, `README.md` |
| `src/ui.rs` | Star and icon helpers, icon buttons, menu scale |
| `src/menu/frame.rs` (new) | The shared header / list / footer |
| `src/menu/home.rs` (new) | Home |
| `src/menu/game_page.rs` (renamed from `level_select.rs`) | A mini-game's page |
| `src/menu/mod.rs`, `src/state.rs` | Screens, Back, where to return |
| `src/menu/{stats,profiles,party}.rs` | Moved into the frame |
| `src/hud.rs`, `src/minigames/putt/hud.rs`, `src/level/mod.rs`, `src/lib.rs` | In-game icons, loading message, dev switch |

---

### Task 1: The font and its icons

**Files:** Create `src/icons.rs`, `src/font.rs`, `tools/fonts/subset.nu`, `assets/fonts/{MesloLGS-bevy-ball.ttf,LICENSE.txt,README.md}`. Modify `nurfile`, `.gitignore`, `Cargo.toml`, `cspell.config.yml`, `src/lib.rs`.

**Interfaces — Produces:**
- `icons::{BACK, PREV, NEXT, STAR, STAR_OUTLINE, COIN, OPEN, PROFILE, ADD, DELETE, PLAY, RETRY, SKIP, MENU, CANCEL, CALIBRATE, MOTION, STATS, TILT_GAME, PUTT_GAME, CLOSE}: char`, and `icons::ALL: &[char]`.
  Codes: arrow_left f004d, chevron_left f0141, chevron_right f0142, star f04ce, star_outline f04d2, circle_multiple f0b38, lock_open_variant f0fc6, account f0004, account_plus f0014, trash_can f0a79, play f040a, restart f0709, skip_next f04ad, menu f035c, close f0156 (CANCEL and CLOSE), spirit_level f14f1, screen_rotation f0475, podium f0d25, rotate_3d_variant f0464, golf f0823.
- `font::FontPlugin`; `font::FONT: &[u8]`.

- [ ] **Step 1:** Write `src/icons.rs`, and these failing tests in `src/font.rs` (read the font's character map with `skrifa`):
  - `the_font_has_every_icon`: each of `icons::ALL` maps to a glyph.
  - `the_font_has_no_other_icons`: the set of private-use characters (`U+E000..=U+F8FF`, `U+F0000..`) in the font equals the set of `icons::ALL`.
  - `the_font_has_letters_for_names`: every character of `"AZaz09 éÅñßŁőΩλЖя×–…"` maps to a glyph.
  - `letters_are_all_as_wide`: the advance widths of `i`, `W`, `0`, `×` and space are equal.
- [ ] **Step 2:** Run `cargo test --lib font`. Expected: doesn't compile, as the font file is missing.
- [ ] **Step 3:** Write `tools/fonts/subset.nu` and the `nur font` task that runs it. It: makes `tools/fonts/.venv` if missing and installs a pinned `fonttools` there; downloads the font from the `v3.4.0` tag and stops if its SHA-256 isn't the pinned one; reads the icon codes from `src/icons.rs`; runs `pyftsubset` with those plus `U+0020-007E,U+00A0-024F,U+0370-03FF,U+0400-04FF,U+2010-2026`; renames the font to "MesloLGS bevy-ball". Add the venv to `.gitignore`.
- [ ] **Step 4:** Run `nur font`. Expected: a file under 300 kB. Write `LICENSE.txt` (Meslo's copyright line and the full Apache 2.0 text) and `README.md` (source, version, what was changed, icon set and its licence).
- [ ] **Step 5:** `FontPlugin` puts `FONT` into `Assets<Font>` at `AssetId::default()`, which every `TextFont` uses unless told otherwise. Do nothing if there is no `Assets<Font>` (headless tests). Add it after `DefaultPlugins` in `run()`.
- [ ] **Step 6:** Run `cargo test --lib font`. Expected: 4 pass. Run `nur font` again; expected: `git status` shows no change to the font.
- [ ] **Step 7:** Screenshot today's menu at 1280×720. Expected: Meslo letters, nothing overflowing.
- [ ] **Step 8:** Commit `feat(ui): Meslo with Material Design icons as the game's font`.

### Task 2: Icons in the game

**Files:** Modify `src/ui.rs`, `src/hud.rs`, `src/minigames/putt/hud.rs`, `src/level/mod.rs`, and star text in `src/menu/*.rs`.

**Interfaces — Consumes:** `icons::*`. **Produces (in `ui.rs`):**
- `stars_text(stars: [bool; 3]) -> String`: `STAR` or `STAR_OUTLINE`, three characters, no spaces.
- `star_mark(earned: bool) -> char`; `star_total(count: u32) -> String`: the number, then `STAR`.
- `with_icon(icon: char, text: &str) -> String`: `"{icon} {text}"`.
- `icon_button(icon: char, event) -> impl Bundle`: a focusable square button at least 54 units each way.

- [ ] **Step 1:** Change the existing expectations and add tests; watch them fail:
  - `stars_text([true, false, true])` is `STAR, STAR_OUTLINE, STAR`.
  - `coins_text(coins, required, unlocked)` (new function in `hud.rs`): `"{COIN} 2 / 3"` when locked, `"{COIN} 3  {OPEN}"` when open.
  - Putt: an unsunk hole scores `"10×"`, and `the_card_lines_up` holds, counting characters rather than bytes.
  - `no_ascii_stars_are_shown`: after a win, and on every menu screen, no `Text` contains `[*]`, `[ ]`, or a digit followed by `*`.
- [ ] **Step 2:** Run `cargo test --lib`. Expected: those tests fail.
- [ ] **Step 3:** Implement the spec's "Polish in the game" table. Buttons: MENU Menu, CALIBRATE Calibrate, RETRY Retry, SKIP Next / Next hole, CANCEL Cancel, PLAY Play again / Ready / Tee off. Win-screen stars keep today's colours. The HUD buttons' padding stays as it is.
- [ ] **Step 4:** The failed-loading message becomes: `Couldn't load {files}. Reload the page to try again.` on the web, `... Restart the game to try again.` elsewhere, followed by a second line, `The log says why.`
- [ ] **Step 5:** Run `cargo test --lib`. Expected: all pass.
- [ ] **Step 6:** Screenshot both HUDs, a win and a scorecard at the three sizes. Expected: columns line up, nothing overlaps.
- [ ] **Step 7:** Commit `feat(ui): icons in the HUD, results and scorecards`.

### Task 3: Home, a page per mini-game, and Back

**Files:** Create `src/menu/home.rs`. Rename `src/menu/level_select.rs` to `game_page.rs`. Modify `src/state.rs`, `src/menu/*.rs`, `src/level/mod.rs`, `src/progress.rs`, `src/lib.rs`.

**Interfaces — Produces:**
- `MenuScreen { #[default] Home, Game, Stats, Profiles, Party }`.
- `MenuGame(pub MiniGameKind)` (resource): what `Game` and `Stats` show.
- Events: `OpenGame(pub MiniGameKind)`, `Back`. `ShowScreen` stays.
- `ReturnFocus { Default, Card(MiniGameKind), Level(CurrentLevel), Course }` (resource): the next `Home` or `Game` screen gives that button `DefaultFocus`, then resets it to `Default`.
- `ProfilesReturn(MenuScreen)` (resource): set when Profiles opens from another screen; `Home` when the game opens on it.
- `GameCard(MiniGameKind)` (component on Home's cards); `CourseButton` (component).
- `SaveData::star_total_in(&self, profile: &str, kind: MiniGameKind, files: &[&str]) -> u32`.
- `MiniGameKind::icon(self) -> char`.

- [ ] **Step 1:** Write failing tests in `src/menu/mod.rs`:
  - `back_goes_up_one_level`: Home stays; Game → Home; Stats → Game; Party → Game; Profiles opened from Home and from Game → each of those.
  - `back_closes_the_innermost_thing_first`: an open top ten, a delete question and the controller question each close before their screen does. Gamepad East still answers the controller question rather than going back.
  - `back_waits_for_a_profile`: from Game, open Profiles, delete the active profile; Back stays; picking another returns to Game.
  - `the_game_opens_on_home`, and on Profiles without a profile; picking one there goes to Home.
  - `leaving_a_level_focuses_it`: play level index 1 of each mini-game, `BackToMenu`; the screen is `Game`, `MenuGame` is that mini-game, and focus is on its button. After `StartCourse`, focus is on `CourseButton`.
  - `next_after_the_last_level_opens_its_page`.
  - `back_to_home_focuses_the_card`.
  - `a_page_shows_only_its_own_levels`; `cards_total_their_own_stars`; `switching_profile_updates_the_page`.
  - `a_mini_game_without_levels_still_opens`: the card reads `0 levels`; its page opens; Back works.
  - Motion tests: the button is on Original's page only.
- [ ] **Step 2:** Run `cargo test --lib menu`. Expected: fails to compile, then fails on behaviour.
- [ ] **Step 3:** Implement. One observer handles `Back` for keys and buttons alike; each nested step (top ten, delete, controllers) is checked there before the parent screen. `BackToMenu` reads `CurrentLevel` and `PuttCourse` before the game's own exit systems remove them. Keep the plain layout for now.
- [ ] **Step 4:** `BEVY_BALL_DEV_SCREEN` takes `home`, `original`, `putt`, `stats`, `profiles`, `party` (`stats` shows Original's), and applies only to the first menu entry. Test `parse_screen` for all six and an unknown word.
- [ ] **Step 5:** Run `cargo test --lib`. Expected: all pass.
- [ ] **Step 6:** Commit `feat(menu): Home, and a page per mini-game`.

### Task 4: The frame and the sizes

**Files:** Create `src/menu/frame.rs`. Modify `src/ui.rs`, `src/menu/{mod,home,game_page}.rs`.

**Interfaces — Produces:**
- `menu_scale_for(width: f32, height: f32) -> f32`.
- `frame::spawn_frame(commands, screen: MenuScreen, header: Header) -> Frame`, with `Header { title: String, back: bool, profile: Option<String> }` and `Frame { list: Entity, footer: Entity }`.
- `frame::tile_row() -> impl Bundle`: the wrapping row; `frame::TILE_MIN: f32 = 300.0`.
- Test helper `laid_out(width, height, screen) -> App`: a full headless app (`DefaultPlugins` without a window backend or GPU) whose UI layout has run with the real font.

- [ ] **Step 1:** Write failing tests:
  - `menu_scale_fits_the_shorter_side`: 390×844 and 844×390 → 0.8125; 1280×720 → 1.0; 200×400 → 0.5.
  - `the_scale_follows_the_state`: menu scale in `Loading` and `Menu`, `ui_scale_for` in `Playing`, switching with the state and not only when the window changes.
  - `home_and_pages_fit`: at the three sizes, for Home and both pages, with eleven levels and the profile `WWWWWWWWWWWW`: no node is wider than the window or past its edges; header and footer are inside it; every button is at least 43 px tall at 390×844.
  - `turning_the_phone_reflows`: a page at 390×844 has one tile per line; resized to 844×390 it has more than one, focus is on the same button, and the header and footer are inside the window.
- [ ] **Step 2:** Run `cargo test --lib menu`. Expected: the new tests fail.
- [ ] **Step 3:** Implement the frame: a full-window column with 16 units of padding; the header (Back, title at 32, profile button with its name at 20); one `scroll_column` that takes the space left; the footer. Tiles use `flex_basis: TILE_MIN`, `flex_grow: 1`.
- [ ] **Step 4:** Lay out Home's cards (icon, name, `4 levels`, `5 / 12` and a star) and the page's tiles (title and stars on the first line; goals, or par and best, on the second) as in the spec's sketch.
- [ ] **Step 5:** Run `cargo test --lib`. Expected: all pass.
- [ ] **Step 6:** Screenshot Home and both pages at the three sizes and look at each.
- [ ] **Step 7:** Commit `feat(menu): one layout for phones both ways up and desktops`.

### Task 5: Stats, Profiles and Who's playing?

**Files:** Modify `src/menu/{stats,profiles,party}.rs`, `src/ui.rs`.

**Interfaces — Consumes:** `MenuGame`, `Back`, `spawn_frame`, `icon_button`, `laid_out`.

- [ ] **Step 1:** Write failing tests:
  - `stats_show_one_mini_game`: with `MenuGame(Putt)`, only holes and the whole-course row, and a total out of the holes' stars; with `Original`, only its levels.
  - `a_top_ten_opens_at_the_top`: scroll the table, open a top ten; the list's scroll position is 0. Closing it focuses the row again.
  - `every_screen_fits`: `home_and_pages_fit` extended to Stats (table and a full top ten with a twelve-letter name), Profiles (eight profiles, and the delete question) and Party (eight profiles).
  - `long_lists_scroll_to_the_focus`: with eight profiles at 844×390, moving focus down to the last brings it into view, on Profiles and Party.
  - `the_name_box_shows_focus`: its border colour differs when focused.
- [ ] **Step 2:** Run `cargo test --lib menu`. Expected: the new tests fail.
- [ ] **Step 3:** Implement. Stats rows are real columns (title grows; stars, best and coins have fixed widths); previous/next profile are `icon_button`s, and Q/E and the shoulder buttons still work. Profiles: DELETE icon buttons, ADD on Add. Party: the frame's Back replaces its Back button.
- [ ] **Step 4:** Run `cargo test --lib`. Expected: all pass.
- [ ] **Step 5:** Screenshot the three screens at the three sizes and look at each.
- [ ] **Step 6:** Commit `feat(menu): stats, profiles and party in the new layout`.

### Task 6: Docs and the whole thing in a browser

**Files:** Modify `README.md`, `docs/backlog.md`.

- [ ] **Step 1:** README: the menu's description and Back, the Motion button's new place, `nur font`, the `BEVY_BALL_DEV_SCREEN` values, and the font under License. Backlog: tick the items the spec closes; add "a settings menu to choose the font (owner)".
- [ ] **Step 2:** Run in parallel: `cargo test --lib`, then `nur lint --check` and `nur wasm` once it has compiled. Expected: all pass, no warnings.
- [ ] **Step 3:** In a headless browser with touch, at 390×844: Home → Putt → a hole → Menu → Back → Original → Stats → a top ten → Back; drag each list; turn to 844×390 with a page open. Expected: every tap lands, no console errors beyond the harmless `.meta` lookups, and the frame rate is as before.
- [ ] **Step 4:** Commit `docs: the new menu and font`.
- [ ] **Step 5:** Whole-branch review by a fresh reviewer, one fix pass, then ask the owner before pushing.
