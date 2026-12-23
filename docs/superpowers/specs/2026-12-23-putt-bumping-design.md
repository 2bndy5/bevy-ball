# Putt part 3: bumping

The last of the three parts in [the putt design](2026-12-22-putt-design.md). Everyone's ball is on
the course at once, players take one stroke each, and you can knock each other about.

Marks: **(owner)** is the owner's decision; everything else is the builder's proposal.

## Why

The owner wants something to play with friends, and called this the end goal of putt. Today friends
mostly watch: one player finishes the hole before the next one starts.

## Two turn orders

- **Bumping:** one stroke each; whoever is farthest from the cup goes next **(owner)**.
- **One at a time:** today's order. A player finishes the hole, then the next one plays it. Only one
  ball is ever on the course.

The group chooses on the "Who's playing?" screen, once two or more players are picked:

    Who's playing?
      1. Ana
      2. Bo
         Cy
    [ Turns: Bumping ]  [ Tee off ]

- **Default (owner):** Bumping if at least two gamepads are connected, otherwise One at a time.
  Sharing one phone means passing it round, and with Bumping that's after almost every stroke.
- The default follows gamepads being connected or unplugged while the screen is open. (Browsers only
  show a gamepad once a button on it is pressed.) Once somebody presses the Turns button, their
  choice stays until they leave the screen.
- Any group can choose either order. Sharing a device with Bumping works: "Pass to Bo" appears
  whenever the device may have to change hands.
- The keyboard doesn't count as a gamepad: one gamepad and a keyboard starts as One at a time.
- Playing alone, and practising one hole, don't change, and don't show the button.

## Rules of Bumping

- **Teeing off:** everyone tees off first, in the hole's playing order (the starter moves along by
  one each hole, as now). A ball appears on its player's first turn.
- **After that:** the farthest unfinished ball from the cup goes next, in a straight line. The same
  player may go twice in a row. A tie goes by playing order.
- **The next turn** starts when every ball has stopped, including balls that were bumped.
- **Bumped into the cup:** it's sunk, with the strokes its player has taken so far.
- **Bumped off the course:** it goes back to where it lay before the stroke, with no extra stroke.
  A ball you putt off yourself still costs one stroke.
- **Bumped into a machine and stuck:** the same; back to where it lay, for free.
- **Taken spots:** if a ball has to go where another one lies (on the tee, or when it's put back), it
  goes right beside it, on the course.
- **Finished balls** leave the course: sunk, or out of strokes (still 10).
- **While somebody aims,** a machine may still knock another player's ball. They can go on aiming.
  The ball lies wherever it stops, or goes back for free if that's off the course.
- **Stars, records and the top ten** are shared by both orders. A lucky bump counts.

## Seeing whose ball is whose

- Balls keep their checker pattern, each player in their own colour, by place in the party: red
  (today's ball), blue, yellow, purple. None is close to the green of the grass.
- The same colour is next to the player's name in the turn line and on the scorecard.
- At the start of a turn the camera goes to that player's ball. It faces the start's way on the tee,
  and the cup after that. While balls roll it follows the ball that was putted.
- A short message says what happened to a bumped ball: "Bo's ball was knocked in!", "Bo's ball went
  off: back where it lay".

## How bumping feels

- Balls hitting each other should click apart, not thud: a straight hit passes most of the speed on.
  Balls bounce little off anything but walls now, so this needs its own setting, tuned by playing.
- A bump mustn't send balls hopping over walls.

## Approaches

1. **One round, with a turn order as a setting.** Scores, limits, saves, the scorecard and the screens
   stay shared; only "who's next?" and "has everything stopped?" differ. The cost: code that now
   assumes one moving ball has to look at all of them.
2. **Bumping as its own mini-game.** Leaves today's game untouched, but copies most of it, and every
   later fix is made twice.
3. **Only Bumping.** Least code, but tiresome on a shared phone. Ruled out by the owner's answer.

**Picked: 1.**

## Not in this part

- Hopping, pickups and temporary effects: a feature of their own, next on the list.
- Everyone putting at once, teams, extra points for bumping.
- Walls that fade while they hide a ball (in the backlog).

## It has failed if

- Players wait on a ball that never counts as stopped.
- Somebody pays a stroke for what another player or a machine did.
- One at a time plays any differently from today.

## Checks

- Turn order, ties, bumped-in, bumped-off, the stroke limit and totals: plain functions with unit tests.
- Physics tests: a straight hit passes most of the speed on; a full-power hit keeps both balls low.
- Trials on every shipped hole with several balls on it: at most 1 stroke in 100 may knock a ball off
  the course, and every turn must end.
- Player screen tests: the default for no, one and two gamepads, a choice that sticks, and the button
  fitting on a phone held upright.
- Two players in a phone-sized browser, both orders, before the pull request.
