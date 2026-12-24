# Hops and pickups

Every ball can hop, and balls in Original can pick up a short-lived ability and spend it when they
like.

Marks: **(owner)** is the owner's decision; everything else is the builder's proposal.

## Why

Hopping is fun in the games that inspired this one. Abilities you find and spend also come before the
co-op puzzle game on purpose: they may be the tools its puzzles need **(owner)**.

## Hopping

- **Every ball can hop**, in Original **(owner)** and in putt **(owner)**.
- A hop lifts the ball about 0.5 m. It keeps its sideways speed.
- **From the ground only:** the ball must be resting on something solid. Floating in a river or
  touching only a wall doesn't count.
- **Forgiving timing:** a press up to 0.1 s before landing, or up to 0.1 s after rolling off an edge,
  still counts. One press is never two hops.
- A hop *sets* the upward speed (unless it's already higher) rather than adding to it, so pressing
  quickly in the air can't stack height.

### In putt

- **Two hops per player, per hole (owner).** They're free (no stroke), can be used on the same putt or
  on different ones, and aren't given back, even if the ball leaves the course.
- Only the player whose putt it is can hop, and only their own ball, while it's still rolling from that
  putt. Nobody can hop while aiming, or while a machine has hold of the ball.
- Everything else follows from today's rules: a hop over a wall is a shortcut or a ball off the course
  (one stroke, as now), and a ball can fly over the cup.
- The same in both turn orders, and when practising. A hole played again starts with two.

## Pickups (Original only)

- **One at a time (owner).** A player holds at most one pickup. They don't stack or queue. (Unlocking
  that later is an idea for the backlog.)
- Rolling into one picks it up. With your hands full, it stays where it is.
- **Spent with a button (owner).** While an effect is running you can pick up the next one, but not
  spend it until the first has ended.
- **It comes back** 10 seconds after it's taken, so wasting one never leaves you stuck.
- A new attempt starts with nothing held and nothing running.

| Pickup | What it does |
|---|---|
| **Double hop (owner)** | For 10 seconds, one more hop in mid-air each time you leave the ground. |
| **Boost (owner)** | For 1 second, a strong push the way you're tilting, or the way you're rolling if you aren't (or the way the camera faces, if you're still). You can steer it, also in mid-air. It adds roughly 5 m/s. |

**The streak (owner):** while it's boosted, a ball leaves a glowing **ribbon** along its path: white-hot
at the ball, orange behind, fading to nothing after about 0.4 seconds. It's flat to the camera, casts no
shadow, and lets go of the ball when the boost ends instead of vanishing.

Numbers here are starting points, kept in one place to be tuned by playing.

## Buttons

| | Hop | Spend pickup |
|---|---|---|
| Keyboard | Space | F |
| Gamepad | South (A) | West (X) |
| Touch | bottom right | bottom left |

- **On-screen buttons** are there when nobody is on a keyboard or gamepad **(owner)**: on touch screens.
  Pressing any key or gamepad button hides them, and touching the screen brings them back.
- They act the moment a finger lands, not when it lifts, and work while other fingers are down. In putt a
  touch on Hop never turns the camera.
- They're big enough for thumbs, and clear of the edges where phones have their own gestures.
- **Everybody** sees what they hold: its icon, or an empty slot, and the time left while an effect runs.
  In putt, everybody sees how many hops are left. Without on-screen buttons, those show which key to press.
- Hop is also the button that presses "Next" on the results screen. Mashing it as you win must not skip
  the results, so they ignore it for the first half second.
- While a phone is being calibrated, hop and spend do nothing.

## Levels

- **Three new levels in Original**, after the four there are: one teaches the hop (a gap to clear), one
  double hop (a ledge 0.8 m up), one boost (a gap too wide without it).
- In each, the obstacle must need its trick, and everyone must be able to do it with room to spare.
- **In TrenchBroom** a pickup is one entity, `pickup`, with a `kind` property: `double_hop` or `boost`.
- The current levels stay as they are. Hopping over their low walls (0.25 m) is allowed: the goal still
  needs its coins, and there's no big shortcut. Their star times and top tens stay.
- Putt's holes stay as they are too. Their walls are 0.25 to 0.6 m above the green, so some can be hopped.

## Approaches

How the abilities are built:

1. **Parts that sit on a ball** (can hop, holds this, is boosted), shared by every mini-game, which each
   decide when they're allowed. One pickup entity with a kind. A new effect is one more part.
2. **Inside each mini-game.** Quicker for Original, but putt and the co-op puzzle would copy it.

**Picked: 1.** The owner left this to the builder.

How the streak is drawn:

1. **A ribbon:** one shape, rebuilt each frame along the ball's last positions. Smooth at any speed, cheap
   on a phone.
2. **Puffs:** small fading blobs. More like fire, but lumpy at speed and more to draw.
3. **A particle library:** ruled out, as the usual one for Bevy needs graphics features our browser build
   is believed not to have.

**Picked: 1 (owner).**

## Not in this part

- Pickups in putt; more kinds; holding more than one; levels or unlocks for players.
- Hopping while someone else is putting (say, to dodge in Bumping).
- Changing which buttons do what. Sounds.

## It has failed if

- A hop is swallowed, or happens twice, when the player pressed it once at a fair moment.
- A ball hops off walls or climbs by hopping in the air without double hop.
- A putt turn never ends because of a hop.
- A phone player can't hop while tilting, or hops by accident when they turn the camera.

## Checks

- Unit tests: height, ground only, the two grace times, double hop once per flight, one held, no spending
  during an effect, coming back, the two-hop limit per player and hole, and the boost's direction.
- Trials on the three new levels: the obstacle can be passed with its trick and can't without it.
- Trials on every putt hole: putts with two hops always come to an end.
- Both games by touch in a phone-sized browser, upright and sideways, before the pull request.
- For the owner, on a real phone and gamepad: how the hop and boost feel.

## Notes for the builder

- New icons (hop, double hop, boost) go in `src/icons.rs`, then `nur font`. That needs the
  development-only Python environment for `fonttools`, already approved.
- `Activate` fires when a press is released, so the on-screen buttons need their own way in; putt's Cancel
  button (`CancelZone`) already works like that.
