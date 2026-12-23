# The water wheel's river and everything after it: the two lanes, the wheel, the greens and the
# cup, for the holes that use them. Use with `use tools/mill.nu *` from a level script.
#
# The river starts at x 384 with its water at z -19. The wheel's lane is from y -34 to 32, and the
# open one from y -96 to -42.
use brush.nu *

const BED = -64
const PIT = -92
const WATER = -19
const UPPER = 60
const LOWER = -56
export const BOTTOM = -112 # of everything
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

# The brushes (`blocks`) and the other entities (`entities`) of all this. The walls along the river
# start at x `from`.
export def watermill [from: number] {
    {
        blocks: [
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
            (box [$from -112 $BOTTOM] [894 -96 24] wall)
            (box [894 -112 $BOTTOM] [1324 -96 -24] wall)
            # The bank between the river and the upper green. On the wheel's falling side it's high, so
            # a ball can only roll out once it's at the top.
            (box [$from 32 $BOTTOM] [384 45 24] wall)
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
        ]
        entities: [
            (cup-hole [752 232] $UPPER)
            (entity river { angle: 0, speed: 1.6 } [
                (box [384 -96 $PIT] [880 32 $WATER] water)
            ])
            # The water falling into the gutter.
            (entity river { angle: 0, speed: 1.6 } [
                (box [880 -96 -92] [894 32 -48] water)
            ])
            (entity water_wheel { origin: $"($AXLE_X) 0 ($AXLE_Z)", angle: 0 })
        ]
    }
}
