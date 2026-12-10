# bevy-ball

An original tilt-the-world ball-rolling game made with [Bevy] and the [Avian] physics engine,
hosting several mini-games in one app.

- **Original**: tilt the level to roll your ball, collect coins to open the goal, and reach it
  before time runs out.
- More mini-games (a putt-style mode, party games) are planned.

Levels are made in [TrenchBroom] with bevy-ball's own entity types, and loaded with
[bevy_trenchbroom].

This is a learning project: the code is commented to explain *why* things are done the Bevy way
(schedules, states, observers, Avian's fixed timestep, asset loading).

## Controls

| Action           | Keyboard          | Gamepad      |
|------------------|-------------------|--------------|
| Tilt             | W A S D / arrows  | Left stick   |
| Turn the camera  | Q / E             | Right stick  |
| Next level       | Enter             | South (A)    |
| Retry            | R                 | East (B)     |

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

On Linux, Bevy needs `libasound2-dev libudev-dev libwayland-dev` (or your distro's equivalents).

Development switches (desktop only):

| Environment variable           | Effect                                                     |
|--------------------------------|------------------------------------------------------------|
| `BEVY_BALL_DEV_LEVEL=3`        | Start at level 3 of "original".                             |
| `BEVY_BALL_DEV_TILT=0,1`       | Hold player 0's tilt at `x,y` (here: full forward).         |
| `BEVY_BALL_SCREENSHOT=shot.png`| Save a screenshot after 5 s (`BEVY_BALL_SCREENSHOT_AFTER`) and quit. |

## Making levels

Levels are TrenchBroom `.map` files in `assets/levels/<mini-game>/`, played in the order listed
in that folder's `set.ron`. Run `nur trenchbroom` once to install bevy-ball's game config, then
open a level in TrenchBroom (pick the **bevy-ball** game and point its game path at `assets/`).

- **Scale:** 64 map units = 1 metre. The ball's radius is 0.25 m (16 units).
- **Textures:** `floor`, `wall`, `goal`, and `trigger` (invisible in game).
- **Entities** (all with properties shown in TrenchBroom):
  - `worldspawn`: the level's geometry, `title`, `time_limit` (seconds) and `coins_required`.
  - `ball_start`: where the ball starts; its angle is the direction the camera first faces.
  - `coin`: worth `value` coins (default 1).
  - `goal`: a brush entity; rolling into it wins once enough coins are collected.
  - `fall_zone`: a brush entity (texture it `trigger`); touching it means falling off. Falling
    well below the level also counts, so a forgotten fall zone can't trap the player.

The first levels were written as nushell scripts (`tools/levels/`, using `tools/brush.nu`); edit
either the script (then `nur levels`) or the `.map` in TrenchBroom, but not both. `nur test`
checks every level in a set: one `ball_start`, a goal, enough coins, and well-formed brushes.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in
the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without
any additional terms or conditions.

[Bevy]: https://bevy.org
[Avian]: https://github.com/avianphysics/avian
[TrenchBroom]: https://trenchbroom.github.io
[bevy_trenchbroom]: https://github.com/Noxmore/bevy_trenchbroom
[nushell]: https://www.nushell.sh
[mise]: https://mise.jdx.dev
