# Polish pass (before milestone 6)

A short design: a small change agreed in conversation with the owner.

## Why

The phone build works. The owner checked on Android: tilt directions are right, a level start
goes fullscreen and landscape, and the screen stays awake. Before the Android build
(milestone 6), tidy up what playing it showed:

- the menus are grey on near-black;
- level select shows a best time where the owner wants the star goals;
- the ball pops into the air where the bridge meets the platforms on Narrow Bridge and Ramp Up;
- the backlog's phone and menu items.

## Goals

1. **Button colours by role.** A button's colour says what it does. When focused, it shows a
   lighter shade of its own colour, so focus is still obvious.
   - **Green, go forward:** Next, and the profile screen's Add and Quick add.
   - **Red, start again or remove:** Retry, profile Delete, and Yes when confirming a delete.
   - **Blue, menus and settings:** Menu (HUD and results), Back, Stats, Change profile, the
     Motion toggle, Calibrate, Set level now, Close, the stats profile arrows, and No when
     cancelling a delete.
   - **Neutral (as today):** level tiles, profile rows and stats rows. These are lists of
     things, not actions, and they get proper art later.
2. **Level settings live in the level set.** Each entry in `set.ron` holds its file plus title,
   time limit, coins required and the three star goals. The map keeps only geometry and
   entities: the settings keys are removed from the `.map` files and from `Worldspawn`.
   - A run starts with the settings from the set.
   - The map checker (`src/level/validate.rs`) reads the set and checks each entry against its
     map: enough coins for `coins_required` and the coin star, and the star times below the
     limit.
   - Saves no longer store time limits. Elapsed times come from the set. Old saves that have a
     `time_limit` field still load, because the extra field is ignored.
3. **Level select shows the star goals.** Each tile reads like
   `[*] 3 coins   [*] in 17 s   [ ] in 9 s`. The times are "finish within" (limit minus the
   goal's time left), to match the elapsed times elsewhere. Stars the active profile has earned
   stay marked.
4. **No pop at the joins between floor blocks.** A ball rolling across two flush floor blocks
   at the same height keeps rolling flat.
   - The owner's preference is a physics-side fix that covers every level, current and future.
   - If none holds up, the fallback is to reshape the joins on Narrow Bridge and Ramp Up so
     the ball rolls on one block.
   - A headless physics test rolls a ball across such a join and checks it stays on the floor.
5. **Backlog items:**
   - Retry and Next re-request fullscreen and the landscape lock.
   - A wake-lock request still pending when the menu opens is released.
   - The Motion toggle appears as soon as the first sensor reading arrives, without leaving the
     screen first.
   - Esc / East cancels a pending profile delete.
   - Focus goes somewhere sensible after a delete is confirmed or cancelled.
   - A level with no star goals can't award free stars. This is now enforced by the set: each
     entry must have goals, and the checker validates them.
6. **A locked goal looks like a ghost.** While the goal is closed it is semi-transparent; once
   enough coins are collected it is solid. (Added by the owner after the design was approved.)
7. **Backlog bookkeeping:**
   - Close the owner's phone check, with the results above.
   - Add "tilt feel per level" (sensitivity could become a level setting) as an open item.
   - Move each fixed item to Done.

## Non-goals

- Star art, level thumbnails and other art. The owner will do these properly later.
- Colour beyond the buttons: backgrounds, the HUD and the text stay as they are.
- Tuning tilt sensitivity.

## Approaches

- **Level settings: in the set (chosen)** or a second loader that reads each map's settings
  block. The owner chose the set because it's simpler and level select already has it loaded.
  The cost: a level's tuning is edited in `set.ron` by hand, not in TrenchBroom.
- **Bridge pop: physics fix (preferred)** or reshaping the level joins. See goal 4.

## Left to the builder

- The exact shades. Text must stay readable (the dark text shadow stays).
- How the role reaches the button builders, e.g. a role parameter or one helper per role.
- Which physics fix for the pop, as long as the test proves it.
- The `set.ron` field names, and where focus lands after a delete.
