# The game's font

`MesloLGS-bevy-ball.ttf` is cut down from `MesloLGSNerdFontPropo-Regular.ttf` in
[Nerd Fonts v3.4.0](https://github.com/ryanoasis/nerd-fonts/tree/v3.4.0/patched-fonts/Meslo):
the [Meslo LG](https://github.com/andreberg/Meslo-Font) typeface with icons added.

Changes: only Latin, Greek and Cyrillic letters, punctuation, and the
[Material Design Icons](https://pictogrammers.com/library/mdi/) in `src/icons.rs` are kept; font
features (such as ligatures) are gone; and it's renamed, so nobody takes it for the original.

Meslo LG and Material Design Icons are both under the Apache License 2.0: see `LICENSE.txt`.

To add an icon, add it to `src/icons.rs` and run `nur font`. Don't add icons from Nerd Fonts'
other sets without checking their licences ("Font Logos" has none).
