# Tunnels for `.map` files: channels with see-through lids that run downhill and turn corners.
# Use with `use tools/tunnels.nu *` from a level script.
#
# Balls stop on flat ground, and nobody can putt from inside a tunnel. So every part falls towards
# the way out. In trials straights needed at least 1 in 6, and corners 1 in 5: a flat corner
# catches balls however steep the straights are.
use brush.nu *

const WALL = 8 # thickness of the side walls
const SOLID = 24 # how high they're solid; above that they're glass, to see the ball from the side
const HEIGHT = 48 # from the floor to the lid
const LID = 12 # thickness of the lid: more than the step down into a corner, so no gap opens
const CORNER = 1.25 # how much steeper corners are than straights

# A block whose bottom and top may slope along `u`. `at` is a point [x y]; `a` and `b` are ranges
# along the directions `u` and `v` from there; `low` and `high` are the heights of its bottom and
# top at each end of `a`.
def slanted [at: list, u: list, v: list, a: list, b: list, low: list, high: list, texture: string] {
    let corner = {|i, j, z|
        [
            ($at.0 + $u.0 * ($a | get $i) + $v.0 * ($b | get $j) | math round --precision 2)
            ($at.1 + $u.1 * ($a | get $i) + $v.1 * ($b | get $j) | math round --precision 2)
            ($z | get $i | math round --precision 2)
        ]
    }
    let p = [
        (do $corner 0 0 $low) (do $corner 1 0 $low) (do $corner 0 1 $low) (do $corner 1 1 $low)
        (do $corner 0 0 $high) (do $corner 1 0 $high) (do $corner 0 1 $high) (do $corner 1 1 $high)
    ]
    brush-from $p [
        [$p.0 $p.1 $p.2] [$p.4 $p.5 $p.6] # bottom, top
        [$p.0 $p.2 $p.4] [$p.1 $p.3 $p.5] # the ends
        [$p.0 $p.1 $p.4] [$p.2 $p.3 $p.6] # the sides
    ] $texture
}

def lift [z: list, by: number] { $z | each {|h| $h + $by } }

# A side wall: solid at the bottom, glass above.
def side [at: list, u: list, v: list, a: list, b: list, z: list, bottom: number] {
    {
        blocks: [(slanted $at $u $v $a $b [$bottom $bottom] (lift $z $SOLID) wall)]
        glass: [(slanted $at $u $v $a $b (lift $z $SOLID) (lift $z $HEIGHT) glass)]
    }
}

def merge-parts [parts: list] {
    { blocks: ($parts | each {|p| $p.blocks } | flatten), glass: ($parts | each {|p| $p.glass } | flatten) }
}

# A straight piece from `at`, `length` long, whose floor falls from z.0 to z.1.
def straight [at: list, way: list, width: number, length: number, z: list, bottom: number] {
    let across = [(0 - $way.1) $way.0]
    let half = $width / 2
    let a = [0 $length]
    merge-parts [
        {
            blocks: [(slanted $at $way $across $a [(0 - $half) $half] [$bottom $bottom] $z green)]
            glass: [
                (slanted $at $way $across $a [(0 - $half - $WALL) ($half + $WALL)]
                    (lift $z $HEIGHT) (lift $z ($HEIGHT + $LID)) glass)
            ]
        }
        (side $at $way $across $a [(0 - $half - $WALL) (0 - $half)] $z $bottom)
        (side $at $way $across $a [$half ($half + $WALL)] $z $bottom)
    ]
}

# A square corner entered at `at` going `way`, and left going `out`. Its floor falls towards the
# way out, from z.0 to z.1, and a slanted wall across the outside turns the ball.
def corner [at: list, way: list, out: list, width: number, z: list, bottom: number] {
    # The end of the entrance that's farthest from the way out.
    let from = [($at.0 - $out.0 * $width / 2) ($at.1 - $out.1 * $width / 2)]
    # This leaves 40 units clear between the slanted wall and the inside of the corner.
    let cut = 2 * $width - 56
    let point = {|a, b| [
        ($from.0 + $out.0 * $a + $way.0 * $b)
        ($from.1 + $out.1 * $a + $way.1 * $b)
    ] }
    let slant = [(do $point 0 $width) (do $point $cut $width) (do $point 0 ($width - $cut))]
    merge-parts [
        {
            blocks: [
                (slanted $from $out $way [0 $width] [0 $width] [$bottom $bottom] $z green)
                (prism $slant $bottom ($z.0 + $SOLID) wall)
            ]
            glass: [
                (prism $slant ($z.0 + $SOLID) ($z.1 + $HEIGHT) glass)
                (slanted $from $out $way [(0 - $WALL) $width] [0 ($width + $WALL)]
                    (lift $z $HEIGHT) (lift $z ($HEIGHT + $LID)) glass)
            ]
        }
        (side $from $out $way [(0 - $WALL) 0] [0 ($width + $WALL)] [$z.0 $z.0] $bottom)
        (side $from $out $way [0 $width] [$width ($width + $WALL)] $z $bottom)
    ]
}

# A tunnel `width` wide inside, starting at `mouth` (the middle of its floor's edge, [x y z]) and
# going `heading` ("+x", "-x", "+y" or "-y"). Each of `legs` is a length, or `left` or `right` for
# a corner. The floor comes out at height `exit_z`; everything stands on `bottom`.
#
# Returns the worldspawn brushes (`blocks`), the brushes for a `glass` entity (`glass`), and the
# middle of the way out (`exit`).
export def tunnel [
    mouth: list, width: number, heading: string, legs: list, exit_z: number, bottom: number
] {
    let start = match $heading {
        "+x" => [1 0], "-x" => [-1 0], "+y" => [0 1], "-y" => [0 -1]
        _ => { error make { msg: $"tunnel: unknown heading ($heading)" } }
    }
    let turns = [left right]
    let run = $legs | each {|leg| if $leg in $turns { $width * $CORNER } else { $leg } } | math sum
    let fall = ($mouth.2 - $exit_z) / $run
    if $fall < (1 / 6) {
        error make { msg: $"tunnel: falls only 1 in (1 / $fall): balls would stop inside" }
    }
    for leg in $legs {
        if $leg not-in $turns and $leg < 48 {
            error make { msg: $"tunnel: a leg of ($leg) is shorter than 48" }
        }
    }
    mut at = [$mouth.0 $mouth.1]
    mut way = $start
    mut z = $mouth.2
    mut parts = []
    for leg in $legs {
        if $leg in $turns {
            let out = if $leg == left { [(0 - $way.1) $way.0] } else { [$way.1 (0 - $way.0)] }
            let next = $z - $width * $CORNER * $fall
            $parts ++= [(corner $at $way $out $width [$z $next] $bottom)]
            let half = $width / 2
            $at = [
                ($at.0 + ($way.0 + $out.0) * $half)
                ($at.1 + ($way.1 + $out.1) * $half)
            ]
            $way = $out
            $z = $next
        } else {
            let next = $z - $leg * $fall
            $parts ++= [(straight $at $way $width $leg [$z $next] $bottom)]
            $at = [($at.0 + $way.0 * $leg) ($at.1 + $way.1 * $leg)]
            $z = $next
        }
    }
    merge-parts $parts | insert exit [$at.0 $at.1 $exit_z]
}
