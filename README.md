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

Tasks (see `nurfile`):

| Command                    | What it does                                            |
|----------------------------|---------------------------------------------------------|
| `nur run [--release]`      | Build and run the game.                                 |
| `nur test`                 | Run the tests (including checks on every shipped level). |
| `nur lint [--check]`       | Clippy and rustfmt (`--check` only reports).            |
| `nur docs [--open]`        | Build the API docs.                                     |
| `nur wasm [--serve]`       | Build the web version into `wasm/` (and serve it).       |

On Linux, Bevy needs `libasound2-dev libudev-dev libwayland-dev` (or your distro's equivalents).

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
