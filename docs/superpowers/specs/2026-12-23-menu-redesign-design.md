# Menu redesign and second polish pass — design

## Why

The menu puts every level of every mini-game on one screen. With eleven levels it no longer
works on a phone held upright: the rows run off the right edge, and the screens that do fit are
drawn at half size with most of the window empty. More mini-games will make it worse. The owner
asked for a mini-game menu first, then a menu per mini-game, with real icons, and wants this to be
the second minor polish pass too: icons also free the space taken by ASCII stand-ins like `[*]`.

## Goals

- Every menu screen fits and is comfortable to tap at 390×844 (phone, upright), 844×390 (phone,
  sideways) and 1280×720 (desktop), and re-flows when the phone is turned.
- Adding a mini-game adds a card and a page, and makes no other screen longer.
- Icons for stars, arrows and buttons, in the menu and in the game; accented letters in profile
  names.
- Mouse, touch, keyboard and gamepad all still reach everything.

## Non-goals

- New rules, records or save data. The save format doesn't change.
- Level thumbnails or other artwork.
- Rearranging the in-game HUD and results panels. They get icons and use the space that frees,
  but everything stays where it is.
- Names in scripts the font lacks (Chinese, Japanese, emoji...): still boxes.

**Would make it a failure:** a level that takes more than two taps from Home, or a screen whose
buttons can scroll out of reach.

## Approaches

1. **Home, then a page per mini-game** (picked by the owner). Home stays short however many
   mini-games there are; costs one extra tap to reach a level.
2. **Tabs on one screen.** Saves the tap, but tabs get cramped upright after three or four games.

## Screens

```
Home                       Mini-game page             Stats (of one mini-game)
+----------------------+   +----------------------+   +----------------------+
| bevy-ball     (o)Sam |   | <  Putt       (o)Sam |   | <  Putt stats        |
| +------------------+ |   | [> Play the course ] |   |    <   Sam   >       |
| | Original         | |   |    7 holes  par 21   |   |       9 / 21 *       |
| | 4 levels   5/12* | |   | Straight Putt    **. |   | Straight Putt ** . 2 |
| +------------------+ |   |   par 2  best 2      |   | Dogleg        *  . 4 |
| +------------------+ |   | Dogleg           *.. |   |     (scrolls)        |
| | Putt             | |   |   par 3  best 4      |   | Whole course      24 |
| | 7 holes    9/21* | |   |     (scrolls)        |   +----------------------+
| +------------------+ |   | [ Stats ]            |
+----------------------+   +----------------------+
```

- **Every screen** has a header that never scrolls: Back (arrow) at the left, except on Home;
  the title; and on Home and the mini-game pages the profile button at the right. Only the list
  between the header and any bottom buttons scrolls.
- **Home:** one card per mini-game: icon, name, number of levels, stars earned out of the total.
- **Mini-game page:** its levels, then a bottom row with Stats. Putt's list starts with the green
  "Play the course", which opens "Who's playing?" as now. Original's bottom row also has the
  Motion button, on devices with motion sensors only; putt doesn't use tilt.
- **Level button:** the title and the profile's stars. Original shows each goal beside its star
  (`* 3 coins  * 17 s  . 9 s`); putt shows par and best.
- **Stats:** as now, but for one mini-game. Putt's includes the whole-course row. Pressing a row
  still opens its top ten.
- **Profiles** and **Who's playing?**: same contents, in the new layout, and their lists scroll.
  Deleting becomes a bin icon beside each profile; it still asks first.

## Moving around

| From | Back (arrow, Esc, gamepad East) goes to |
|------|------------------------------------------|
| Home | nowhere: it is the top |
| Mini-game page | Home |
| Stats | an open top ten closes first; then the mini-game page |
| Who's playing? | the controller question first; then Putt's page |
| Profiles | "No" to a delete question first; then the screen it was opened from; nowhere while no profile is picked |

- The game opens on Home, or on Profiles when no profile is picked. Picking one there goes to
  Home; picking one after opening Profiles from a page goes back to that page.
- Leaving a game (Menu, Esc) opens that mini-game's page with focus on the level just played.
  After the course, focus is on "Play the course".
- Back from a mini-game page puts focus on that mini-game's card.
- After the last level, "Next" goes to the mini-game's page.

## Size and layout

- In the menu, sizes are laid out for a window whose shorter side is 480 units: scale = shorter
  side / 480, between 0.5 and 1. A 390×844 phone gets 0.81 instead of 0.5. In-game screens keep
  today's rule.
- There is no "portrait mode" in the code. Lists are wrapping rows whose buttons have a minimum
  width of 300 units and share out the rest, so an upright phone gets one column and wider
  windows get more. Content is at most 1240 units wide, and centred.
- Every button is at least 54 units tall, which is 44 px on a 390 px wide phone.
- No screen may need more than 480 units of width. Stats' rows therefore use real columns
  instead of text padded with spaces.

## Font and icons

- One font replaces Bevy's built-in one everywhere: **Ubuntu Mono from Nerd Fonts** (the owner
  suggested the Ubuntu family). Mono, because the scorecard and top tens line up their columns
  with spaces. Its letters are half as wide as they are tall, against 0.6 for today's Fira Mono,
  so text also gets about a sixth narrower.
- It is a checked-in asset, `assets/fonts/`, cut down to Latin, Greek and Cyrillic letters,
  punctuation, and only the icons used. The program embeds that same file when it is built, so
  text never waits for a download.
- All icons, and any emoji-like faces, come from Nerd Fonts' **Material Design Icons** set. They
  are one colour, tinted like text. A test keeps other icon sets out of the font, and another
  checks that it has every icon the code names.
- Why not the whole font: it is 2.4 MB, and it includes "Font Logos", icons with no licence.
- Licences: Ubuntu Mono is under the Ubuntu Font Licence 1.0. It allows bundling, and covers the
  font file only, not the game. The font must stay under that licence, ship with its text, and,
  because ours is cut down, carry a changed name ("Ubuntu Mono derivative ..."). Material Design
  Icons are Apache 2.0. Both texts and a note on where the font came from sit next to it, and the
  README's licence section names the exception.
- A `nur` task makes the file from a pinned Nerd Fonts release. It needs Python's `fonttools`,
  installed only in a git-ignored venv in the project. Building the game needs no Python.
- Button colours keep their meaning: green go, red retry/delete, blue menus and settings.
- An icon stands alone only for Back, delete and previous/next profile; elsewhere it sits beside
  a word. Earned and missed stars differ in shape, not just in colour.

## Polish in the game

| Today | Becomes |
|-------|---------|
| `Coins 2 / 3`, `Coins 3  -  Goal open!` | coin icon `2 / 3`; coin icon `3`, open-lock icon |
| `[*] coins  [ ] time` on a win | star icons, gold, white or outlined as now |
| `3*` in top tens, profiles and totals | the number and a star icon |
| `[*][*][ ]` on putt's cards | star icons |
| `10x` for a hole not sunk | the number and a cross icon |
| Menu, Calibrate, Retry, Next, Cancel | an icon beside each word |

The HUD's buttons keep their size, so they are as easy to hit as before. Also: the name box shows
when it has focus, and the message for a failed download says to reload the page (or restart).

## Backlog items this closes

The icon font; menus per mini-game; boxes for accented names; Esc on level select; lists cut off
in Profiles and "Who's playing?"; level select always focusing level 1; stats' top ten opening
scrolled down; the name box's missing focus highlight; the failed-loading message; and
`BEVY_BALL_DEV_SCREEN` applying on every menu entry. That switch now takes
`home`, `original`, `putt`, `stats`, `profiles` or `party`, and applies once.

## Checks

- Tests: every row of the Back table; where leaving a game lands and what has focus; Home's
  totals; each page showing only its own levels; the scale rule; the font's contents. A layout
  test at the three sizes checks that nothing is wider than the window and that headers and
  bottom buttons are on screen.
- No `[*]`, `[ ]` or `*` stand-ins are left in text shown to players.
- Screenshots of every menu screen, HUD and results panel at the three sizes, plus a run in the browser with touch, turning
  the phone while a page is open.
- The owner's phone: the final word on whether the buttons and text are big enough.

## Left to the builder

Exact icons, spacing and text sizes; how the current mini-game is stored; file layout.
