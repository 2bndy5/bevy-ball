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

const BED = -64
const PIT = -92
const WATER = -19
const UPPER = 60
const LOWER = -56
const BOTTOM = -112 # of everything
# The wheel's axle, and how far from it the apron's face is.
const AXLE_X = 560
const AXLE_Z = 48
const APRON = 110

# The curved stones hugging the wheel's rising side: without them the river, which is faster than
# the buckets, washes the ball out before one lifts it.
def apron [] {
    let from = -66
    let step = 6
    let at = {|angle, r|
        let a = $angle * 3.14159265 / 180
        [
            ($AXLE_X + $r * ($a | math cos) | math round --precision 2)
            ($AXLE_Z + $r * ($a | math sin) | math round --precision 2)
        ]
    }
    0..8 | each {|i|
        let a = $from + $step * $i
        let b = $a + $step
        prism-y [
            (do $at $a $APRON) (do $at $b $APRON) (do $at $b ($APRON + 13)) (do $at $a ($APRON + 13))
        ] -32 32 wall
    }
}

map [
    (entity worldspawn { mapversion: 220 } [
        # The first green, and the low wall behind it.
        (box [0 -96 $BOTTOM] [384 32 0] green)
        (box [-16 -112 $BOTTOM] [0 45 24] wall)
        # The river: its bed, the weir at its end, and the gutter it falls into.
        (box [384 -96 $BOTTOM] [864 -34 $BED] wall)
        (box [384 -34 $BOTTOM] [440 32 $BED] wall)
        (box [590 -34 $BOTTOM] [864 32 $BED] wall)
        # Under the wheel's falling side the bed is deeper: a bucket that comes down on a ball
        # can push it under instead of pinning it to the bed.
        (prism-y [[440 $BOTTOM] [470 $BOTTOM] [470 $PIT] [440 $BED]] -34 32 wall)
        (box [470 -34 $BOTTOM] [530 32 $PIT] wall)
        (prism-y [[530 $BOTTOM] [590 $BOTTOM] [590 $BED] [530 $PIT]] -34 32 wall)
        (box [864 -96 $BOTTOM] [880 32 -44] wall)
        (box [880 -96 $BOTTOM] [894 32 -92] wall)
        # Between the lanes, with a pointed nose. It stays clear of the wheel's side disc.
        (prism [[388 -38] [416 -34] [416 -42]] $BOTTOM 40 wall)
        (box [416 -42 $BOTTOM] [694 -34 40] wall)
        ...(apron)
        # The wheel's lane ends behind the apron.
        (box [672 -34 $BOTTOM] [694 32 0] wall)

        # The outer wall along the tee and river, then along the lower green.
        (box [0 -112 $BOTTOM] [894 -96 24] wall)
        (box [894 -112 $BOTTOM] [1324 -96 -24] wall)
        # The bank between the river and the upper green. On the wheel's falling side it's high, so
        # a ball can only roll out once it's at the top.
        (box [0 32 $BOTTOM] [384 45 24] wall)
        (box [384 32 $BOTTOM] [832 45 $UPPER] wall)
        (box [445 32 $UPPER] [560 45 162] wall)
        (box [669 32 $UPPER] [832 45 84] wall)

        # The upper green, and its walls.
        (box [512 45 $BOTTOM] [832 300 12] wall)
        ...(cup-floor [512 45 12] [832 300 $UPPER] [752 232])
        (box [496 45 $BOTTOM] [512 316 84] wall)
        (box [512 300 $BOTTOM] [832 316 84] wall)
        (box [832 32 $BOTTOM] [894 160 -24] wall)
        (box [832 45 -24] [848 160 84] wall)

        # The way up from the lower green.
        (box [832 172 $BOTTOM] [1180 300 $LOWER] wall)
        (wedge [832 172 $LOWER] [1180 300 $UPPER] "-x" green)
        (prism-y [[832 $BOTTOM] [1180 $BOTTOM] [1180 -32] [832 84]] 160 172 wall)
        (prism-y [[832 $BOTTOM] [1180 $BOTTOM] [1180 -32] [832 84]] 300 316 wall)

        # The lower green.
        (box [894 -96 $BOTTOM] [1308 160 $LOWER] green)
        (box [1180 160 $BOTTOM] [1308 300 $LOWER] green)
        (box [1308 -96 $BOTTOM] [1324 316 -24] wall)
        (box [1180 300 $BOTTOM] [1308 316 -24] wall)
    ])
    (entity ball_start { origin: "64 -32 0", angle: 0 })
    (cup-hole [752 232] $UPPER)
    (entity river { angle: 0, speed: 1.6 } [
        (box [384 -96 $PIT] [880 32 $WATER] water)
    ])
    # The water falling into the gutter.
    (entity river { angle: 0, speed: 1.6 } [
        (box [880 -96 -92] [894 32 -48] water)
    ])
    (entity water_wheel { origin: $"($AXLE_X) 0 ($AXLE_Z)", angle: 0 })
    (entity fall_zone {} [(box [-2048 -2048 -320] [3400 2048 -240] trigger)])
]
