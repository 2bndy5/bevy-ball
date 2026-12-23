# Putt hole 6: three tunnels down to the next green. The easier a mouth is to hit, the worse the
# place it comes out.
# Map units: 64 = 1 m, Z up. The course runs along +X.
#
#      y
#    176 +---------------+
#        |          left ===================================+
#        |               |                                  V
#     68 |  tee          |            +--------------------- ------------+
#        |  (z 120)  mid ============== [pocket]                         |
#        |           #   |            |        lower green (z 0)         |
#        |         right ==============>                         cup     |
#   -128 +---------------+            +----------------------------------+
#        0              384          816                               1264   x
use ../../brush.nu *
use ../../tunnels.nu *

const UPPER = 120
const BOTTOM = -48 # of everything

let left = tunnel [384 140 $UPPER] 48 "+x" [576 right 48] 0 $BOTTOM
let middle = tunnel [384 0 $UPPER] 72 "+x" [432] 0 $BOTTOM
let right = tunnel [384 -92 $UPPER] 48 "+x" [432] 0 $BOTTOM
let tunnels = [$left $middle $right]

map [
    (entity worldspawn { mapversion: 220 } [
        ...($tunnels | each {|t| $t.blocks } | flatten)

        # The upper green. Its far wall is open at the three mouths.
        (box [0 -128 $BOTTOM] [384 176 $UPPER] green)
        (box [-16 -144 $BOTTOM] [0 192 144] wall)
        (box [0 176 $BOTTOM] [396 192 144] wall)
        (box [0 -144 $BOTTOM] [396 -128 144] wall)
        (box [384 164 $BOTTOM] [396 176 144] wall)
        (box [384 36 $BOTTOM] [396 116 144] wall)
        (box [384 -68 $BOTTOM] [396 -36 144] wall)
        (box [384 -128 $BOTTOM] [396 -116 144] wall)
        # In the way of the right mouth: bank off the wall to get in.
        (box [296 -78 $UPPER] [308 -44 144] wall)

        # The lower green.
        ...(cup-floor [816 -128 $BOTTOM] [1264 68 0] [1180 -92])
        # The middle tunnel's pocket: the ways out are beside the tunnel.
        (box [900 -60 0] [912 60 32] wall)
        (box [864 48 0] [900 60 32] wall)
        (box [864 -60 0] [900 -48 32] wall)
        (box [800 -144 $BOTTOM] [1280 -128 40] wall)
        (box [1264 -128 $BOTTOM] [1280 84 40] wall)
        (box [800 68 $BOTTOM] [960 84 40] wall)
        (box [1008 68 $BOTTOM] [1264 84 40] wall)
        (box [800 -128 $BOTTOM] [816 -116 40] wall)
        (box [800 -68 $BOTTOM] [816 -36 40] wall)
        (box [800 36 $BOTTOM] [816 68 40] wall)
    ])
    (entity ball_start { origin: $"64 0 ($UPPER)", angle: 0 })
    (cup-hole [1180 -92])
    # One each, so only the one in the way fades.
    ...($tunnels | each {|t| entity cover {} $t.cover })
    (entity fall_zone {} [(box [-2048 -2048 -320] [3312 2048 -240] trigger)])
]
