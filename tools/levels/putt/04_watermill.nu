# Putt hole 4: a river with two lanes. The near lane leads to a water wheel, which lifts the ball
# to the upper green and the cup. The other goes past it, over a weir, to the lower green and a
# long ramp up.
# Map units: 64 = 1 m, Z up. The course runs along +X.
#
#     y
#   300 +------------------------------+----------------+-------+
#       |  upper green (z 60)     cup  |  <== ramp      |       |
#   172 |                              +----------------+ lower |
#    45 +======[ balls roll out ]======+## |  green (z -56)     |
#    32 +--------+---------------------+---+                    |
#       |  tee   | wheel's lane  (O) ##    |weir                |
#   -38 |  (z 0) |---- divider ------      |                    |
#   -96 +--------+-------------------------+--------------------+
#       0       384     560               880                1308   x
use ../../brush.nu *
use ../../mill.nu *

let mill = watermill 0

map [
    (entity worldspawn { mapversion: 220 } [
        # The first green, and the low wall behind it.
        (box [0 -96 $BOTTOM] [384 32 0] green)
        (box [-16 -112 $BOTTOM] [0 45 24] wall)
        ...$mill.blocks
    ])
    (entity ball_start { origin: "64 -32 0", angle: 0 })
    ...$mill.entities
    (entity fall_zone {} [(box [-2048 -2048 -320] [3400 2048 -240] trigger)])
]
