# Putt hole 7: every machine at once. Past the windmill's sails, a tunnel drops the ball into the
# water wheel's lane, and the wheel lifts it to the cup's green. The tunnel round the side drops it
# into the river's open lane, for the long way round.
# Map units: 64 = 1 m, Z up. The course runs along +X. From the river on it's hole 4's.
#
#      y
#     95 +----------------+---------+
#        |              s | tower   |
#     28 |  tee         a +---------+-------------------+=== river: wheel's lane
#    -30 |  (z 112)     i   gateway      tunnel          >
#        |              l +---------+-------------------+
#    -97 |              s | tower   |  +----------------+=== river: open lane
#        |                +---------+  |  tunnel         >
#   -141 |                ==============+ ---------------+
#   -200 +----------------+
#      -512              -64        64  120            384        x
use ../../brush.nu *
use ../../mill.nu *
use ../../tunnels.nu *

const UPPER = 112
const MIDDLE = 88 # where the gateway comes out

let mill = watermill 360
let fast = tunnel [64 -1 $MIDDLE] 58 "+x" [320] 0 $BOTTOM
let slow = tunnel [-64 -165 $UPPER] 48 "+x" [136 left 48 right 264] 0 $BOTTOM

map [
    (entity worldspawn { mapversion: 220 } [
        # The first green, open at the gateway and at the side tunnel's mouth.
        (box [-512 -200 $BOTTOM] [-64 95 $UPPER] green)
        (box [-528 -216 $BOTTOM] [-512 111 136] wall)
        (box [-512 95 $BOTTOM] [64 111 136] wall)
        (box [-512 -216 $BOTTOM] [-52 -200 136] wall)
        (box [-64 -200 $BOTTOM] [-52 -189 136] wall)
        (box [-64 -141 $BOTTOM] [-52 -97 136] wall)
        # The tower's foundations, with the gateway's floor falling 1 in 5 between them, right to
        # the tunnel.
        (box [-64 28 $BOTTOM] [64 95 $UPPER] wall)
        (box [-64 -97 $BOTTOM] [64 -30 $UPPER] wall)
        (box [-64 -30 $BOTTOM] [64 28 $MIDDLE] green)
        (wedge [-64 -30 $MIDDLE] [64 28 $UPPER] "-x" green)

        ...$fast.blocks
        ...$slow.blocks
        ...$mill.blocks
    ])
    (entity ball_start { origin: $"-448 -1 ($UPPER)", angle: 0 })
    # The tower stands from x -64 to 64.
    (entity windmill { origin: $"-68 -1 ($UPPER + 128)", angle: 0, speed: 1.2 })
    (entity cover {} $fast.cover)
    (entity cover {} $slow.cover)
    ...$mill.entities
    (entity fall_zone {} [(box [-2560 -2048 -320] [3400 2048 -240] trigger)])
]
