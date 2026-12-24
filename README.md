# bevy-ball

An original tilt-the-world ball-rolling game made with [Bevy] and the [Avian] physics engine,
hosting several mini-games in one app.

- **Original**: tilt the level to roll your ball, collect coins to open the goal, and reach it
  before time runs out. Hop over gaps, and pick up a double hop or a boost for the bigger ones.
- **Putt**: aim, putt, and sink the ball in as few strokes as you can. One to four players take
  turns on a seven-hole course, with a water wheel driven by its river, a windmill whose sails
  push the ball, and tunnels.
- More mini-games are planned.

Levels are made in [TrenchBroom] with bevy-ball's own entity types, and loaded with
[bevy_trenchbroom].

This is a learning project: the code is commented to explain *why* things are done the Bevy way
(schedules, states, observers, Avian's fixed timestep, asset loading).

## Playing

Play in the browser at <https://2bndy5.github.io/bevy-ball/>, or build it yourself (see
Development).

The game opens on a menu. Pick or create a **profile** first (type a name, or use Quick add;
on a phone, tapping the name box brings up the browser's own text box);
each profile keeps its own stars and best times. **Home** has a card per mini-game. A card opens
that mini-game's page: its levels (all are open) with your stars and bests, and **Stats**, with
each profile's stars and bests and every level's top ten. Your name in the corner opens the
profiles. The arrow at the top left goes back up.

Each level has three **stars**: one for finishing with enough coins (the level's coin goal),
one for finishing with enough time left, and one for a harder time goal. Stars stack across
runs: earn the coin star one run and the time stars another. A level keeps a **top ten** of
wins across all profiles, ranked by stars, then time left, then coins. Only wins are recorded;
quitting a run (Esc) records nothing.

### Pickups

In **Original**, some levels have pickups. Your ball holds one at a time, and you choose when to
use it:

- **Double hop** (blue): for 10 seconds, the ball can hop once more in mid-air.
- **Boost** (orange): a second of strong push the way you tilt, trailing a glowing ribbon.

A pickup comes back 10 seconds after it's taken. The next one has to wait until your hands are empty.

### Putt

**Play the course** asks who's playing (up to four profiles) and, if gamepads are connected, who
uses which: press a button on yours. Players without their own share one, and the game says when
to pass it on. Whoever took the fewest strokes over the course wins. You can also practise the
holes alone, one after another.

The **Turns** button chooses how you take turns:

- **Bumping:** everyone's ball is on the course at once, and you take one stroke each. After the tee
  shots, whoever is farthest from the cup goes next. Knock a ball into the cup and it's sunk, with
  the strokes its player had taken. Knock one off the course, or into a machine that keeps it, and it
  goes back where it lay, at no cost.
- **One at a time:** a player finishes the hole, then the next one plays it.

It starts on Bumping with two or more gamepads connected, and on One at a time otherwise: sharing a
phone, Bumping means passing it on after nearly every stroke.

- Each hole has a **par**. Stars: one for sinking it, one for par, one for beating par.
- Each player can **hop** twice on each hole, while their own putt rolls. Hops cost no strokes.
- Leaving the course costs an extra stroke, and the ball goes back to where it was hit from.
- Some holes have machines. If one jams your ball, or knocks it away while you aim, it costs
  nothing.
- A hole ends after ten strokes, sunk or not.
- The course keeps a top ten of totals, shown in putt's **Stats**.

## Controls

Tilting (**Original**):

| Action           | Keyboard          | Gamepad          |
|------------------|-------------------|------------------|
| Tilt             | W A S D / arrows  | Left stick       |
| Turn the camera  | Q / E             | Right stick      |
| Hop              | Space             | South (A)        |
| Use a pickup     | F                 | West (X)         |
| Quit to the menu | Esc               | Start / Select   |

On a touch screen, there are buttons for hopping (right) and for the pickup you hold (left).

On the results screen, Enter (gamepad South) presses the highlighted button: Next after a win,
Retry after a fall or time-up. R (East) retries and Esc (Start / Select) opens the menu.

Putting (**Putt**):

| Action          | Mouse / touch                          | Keyboard             | Gamepad                      |
|-----------------|----------------------------------------|----------------------|------------------------------|
| Aim             | Drag back from the ball, like a slingshot | Left / right arrows   | Pull the left stick back  |
| Power           | Drag further                           | Up / down arrows     | Pull further                 |
| Putt            | Let go                                 | Space                | South (A)                    |
| Turn the camera | Drag anywhere else                     | Q / E                | Right stick                  |
| Hop, while it rolls | The **Hop** button (touch)          | Space                | South (A)                    |

To call a shot off, let go on the **Cancel** button (or tap it), or bring the drag back to the
ball. The camera also turns while the ball rolls. Esc (Start / Select) quits.

In menus:

| Action                   | Keyboard            | Gamepad                    |
|--------------------------|---------------------|----------------------------|
| Move between buttons     | Arrows              | D-pad / left stick         |
| Press a button           | Enter / Space       | South (A)                  |
| Back                     | Esc                 | East (B)                   |
| Previous / next profile (Stats) | Q / E        | Left / right shoulder      |

The mouse (or a tap) works on every button too.

On a phone or tablet (in the browser), **tilt the device** to roll the ball:

- Motion control switches on by itself on touch-screen devices with motion sensors.
  Original's page has a **Motion: On / Off** button to switch between motion and keyboard/gamepad
  (laptops with sensors start on keyboard).
- However you hold the device when a level starts counts as level. The **Calibrate** button
  (top right) resets that mid-run; **Menu** next to it quits the run.
- Starting a level goes fullscreen and locks the screen in landscape, and the screen stays on
  while you play. The camera turns by itself to follow the ball.
- Browsers only give pages motion sensors over HTTPS, so on a phone use the site above, not a
  local `nur wasm --serve`.

## Saves

Profiles, stars and top tens are saved as [RON] text:

- **Desktop:** `save.ron` in the app's data folder (for example
  `%APPDATA%\bevy-ball\data\save.ron` on Windows, `~/.local/share/bevy-ball/save.ron` on
  Linux). Set `BEVY_BALL_SAVE=<file>` to use another file.
- **Web:** the browser's local storage for the page (key `bevy-ball/save`).

If the save can't be read, the game starts fresh, keeps the old data as `save.ron.bad` (or
`.bad.1`, …) and says so on the profiles screen. A save written by a newer version of the game counts as unreadable too: it is set aside
the same way (not deleted), so going back to the newer version means restoring that `.bad` copy.

## Development

You need:

- [Rust](https://rustup.rs) (stable)
- [nur](https://nur-taskrunner.github.io), a task runner using [nushell] scripts
  (`cargo install nur`). nur embeds nushell; a standalone `nu` (for example from [mise]) is
  handy too.
- [TrenchBroom] 2026.2, to make or edit levels.
- Optional: [mise], then `mise install` in this folder for the prebuilt dev tools pinned in
  `mise.toml` (currently miniserve, used by `nur wasm --serve`).

Tasks (see `nurfile`):

| Command                    | What it does                                            |
|----------------------------|---------------------------------------------------------|
| `nur run [--release]`      | Build and run the game.                                 |
| `nur test`                 | Run the tests (including checks on every shipped level). |
| `nur lint [--check]`       | Clippy and rustfmt (`--check` only reports).            |
| `nur docs [--open]`        | Build the API docs.                                     |
| `nur wasm [--serve]`       | Build the web version into `wasm/` (and serve it).       |
| `nur trenchbroom`          | Install bevy-ball's game config into TrenchBroom.        |
| `nur levels`               | Regenerate the `.map` files made by `tools/levels/` scripts. |
| `nur textures`             | Regenerate the level textures.                          |
| `nur font`                 | Make the font again after adding an icon (needs Python). |
| `nur trials`               | Putt hundreds of balls at machines and at each other: none may get stuck. |
| `nur models`               | Export `models/*.blend` to `assets/models/` (needs [Blender]). |

On Linux, Bevy needs `libasound2-dev libudev-dev libwayland-dev` (or your distro's equivalents).

Development switches (desktop only):

| Environment variable           | Effect                                                     |
|--------------------------------|------------------------------------------------------------|
| `BEVY_BALL_DEV_LEVEL=3`        | Skip the menu: level 3 of "original" (`putt/1`: putt hole 1) |
| `BEVY_BALL_DEV_SCREEN=stats`   | Open the menu on a screen: `home`, `original`, `putt`, `stats`, `profiles` or `party`. |
| `BEVY_BALL_WINDOW=1280x400`    | Set the window size (e.g. to check a short window).          |
| `BEVY_BALL_SAVE=test.ron`      | Use this save file instead of the usual one.                 |
| `BEVY_BALL_DEV_TILT=0,1`       | Hold player 0's tilt at `x,y` (here: full forward).         |
| `BEVY_BALL_SCREENSHOT=shot.png`| Save a screenshot after 5 s (`BEVY_BALL_SCREENSHOT_AFTER`) and quit. |

Motion control without a phone: in the web build (`nur wasm --serve`), fake sensor readings
from the browser console. One event makes Original's page offer Motion (tap it on, since a mouse
isn't a touch screen); then hold a pose, e.g. the top edge 15 degrees away from you:

```js
window.dispatchEvent(new DeviceOrientationEvent('deviceorientation', {alpha: 0, beta: 0, gamma: 0}))
const tilt = setInterval(() => window.dispatchEvent(
  new DeviceOrientationEvent('deviceorientation', {alpha: 0, beta: -15, gamma: 0})), 100)
// clearInterval(tilt) to stop
```

`beta` lifts the top edge (negative tips it away), `gamma` lowers the right edge. How
sensitive tilting is lives in `TiltConfig::sensor_full_tilt` (`src/tilt.rs`); how the camera
follows the ball lives in `CameraFollow` (`src/camera.rs`).

## Making levels

Levels are TrenchBroom `.map` files in `assets/levels/<mini-game>/`, played in the order listed
in that folder's `set.ron`. Run `nur trenchbroom` once to install bevy-ball's game config, then
open a level in TrenchBroom (pick the **bevy-ball** game and point its game path at `assets/`).

- **Scale:** 64 map units = 1 metre. The ball's radius is 0.25 m (16 units).
- **Textures:** `floor`, `wall`, `goal`, `green` and `cup` (putt), `water`, and `trigger` (invisible in game).
- **Entities** (all with properties shown in TrenchBroom):
  - `worldspawn`: the level's geometry.
  - `ball_start`: where the ball starts; its angle is the direction the camera first faces.
  - `coin`: worth `value` coins (default 1).
  - `pickup`: an ability to hold and use; its `kind` is `double_hop` or `boost`.
  - `goal`: a brush entity; rolling into it wins once enough coins are collected.
  - `hole`: a brush entity filling a putt hole's cup; a ball inside it is sunk.
  - `river`: a box-shaped brush entity (texture it `water`) that floats balls along, `speed` metres
    per second the way its `angle` points, and turns water wheels.
  - `water_wheel`: placed by the middle of its axle, over a river flowing the same way.
  - `cover`: solid blocks above where balls roll, such as a tunnel's lid. It turns see-through while
    it hides the ball, but not while the ball is under it.
  - `windmill`: placed by its sails' axle, 128 units above the green. Balls go through its gateway
    the way its angle points. `speed` is how fast the sails turn, in radians per second. Make the
    gateway's floor fall towards the way out.
  - `fall_zone`: a brush entity (texture it `trigger`); touching it means falling off. Falling
    well below the level also counts, so a forgotten fall zone can't trap the player.

A level's rules live in its set's `set.ron` entry, not in the map: `file`, `title`,
`time_limit` (seconds), `coins_required`, and `stars`: `coins` (coins for the coin star),
`time` (seconds left for the time star) and `time_hard` (seconds left for the harder one).
The menus read them from there without loading the map. A putt hole's entry has just `file`,
`title` and `par`.

The first levels were written as nushell scripts (`tools/levels/`, using `tools/brush.nu`); edit
either the script (then `nur levels`) or the `.map` in TrenchBroom, but not both. `nur test`
checks every level in a set: one `ball_start`, a goal, enough coins, well-formed brushes, and
star goals in `set.ron` that can be met (`coins_required` < `stars.coins` ≤ the coins in the
level, and 0 < `stars.time` < `stars.time_hard` < `time_limit`).

### Machines

Machines such as the water wheel and the windmill are modelled in [Blender]: `models/*.blend` is the original, and
`nur models` exports it to `assets/models/*.glb`. Commit both; building the game doesn't need
Blender. In a model, objects named `col_*` are the physics shapes: solid, convex and never drawn.
Everything else is only for show.

### Icons

Icons are characters of the game's font, listed in `src/icons.rs`. To add one, find it on the
[Nerd Fonts cheat sheet] (only `md-` names), add it there, and run `nur font`. That needs Python,
and keeps its tools in `tools/fonts/.venv`; building the game doesn't. Commit the new font file.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

The font in `assets/fonts/` (Meslo LG with Material Design Icons) is under the Apache License 2.0
only; see its [README](assets/fonts/README.md).

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in
the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without
any additional terms or conditions.

[Bevy]: https://bevy.org
[Avian]: https://github.com/avianphysics/avian
[TrenchBroom]: https://trenchbroom.github.io
[Blender]: https://www.blender.org
[Nerd Fonts cheat sheet]: https://www.nerdfonts.com/cheat-sheet
[bevy_trenchbroom]: https://github.com/Noxmore/bevy_trenchbroom
[nushell]: https://www.nushell.sh
[mise]: https://mise.jdx.dev
[RON]: https://github.com/ron-rs/ron
