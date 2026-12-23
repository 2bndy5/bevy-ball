# Putt hole 5: a windmill. Time a putt past the sails and through the gateway for a straight run
# at the cup, or take the side lane, which comes out behind a wall.
# Map units: 64 = 1 m, Z up. The course runs along +X.
#
#     y
#    96 +----------------+---------+------------------------+
#       |              s | tower   |                        |
#    29 |  tee         a +---------+                        |
#       |  (z 0)       i   gateway ==>               cup    |
#   -29 |              l +---------+     green (z -24)      |
#       |              s | tower   |                        |
#   -96 +---------+      +---------+-------- wall --+       |
#       |         |    ===== side lane =====>               |
#  -168 +---------+------+---------+------------------------+
#       0        224    448       576              800     1088   x
use ../../brush.nu *

const LOWER = -24
const BOTTOM = -72 # of everything

map [
    (entity worldspawn { mapversion: 220 } [
        # The first green, and the start of the side lane.
        (box [0 -96 $BOTTOM] [448 96 0] green)
        (box [224 -168 $BOTTOM] [448 -96 0] green)
        # The tower's foundations, with the gateway's floor falling 1 in 5 between them.
        (box [448 29 $BOTTOM] [576 96 0] wall)
        (box [448 -96 $BOTTOM] [576 -29 0] wall)
        (box [448 -29 $BOTTOM] [576 29 $LOWER] green)
        (wedge [448 -29 $LOWER] [568 29 0] "-x" green)
        # The side lane falls 1 in 6.
        (box [448 -168 $BOTTOM] [592 -96 $LOWER] green)
        (wedge [448 -168 $LOWER] [592 -96 0] "-x" green)

        # The second green, and the wall between it and the lane's end.
        (box [576 -96 $BOTTOM] [592 96 $LOWER] green)
        ...(cup-floor [592 -168 $BOTTOM] [1088 96 $LOWER] [960 0])
        (box [576 -96 $LOWER] [800 -88 0] wall)

        # The outer walls, 40 high round the lower green: full-power putts hop over lower ones.
        (box [-16 -112 $BOTTOM] [0 112 24] wall)
        (box [0 96 $BOTTOM] [576 112 24] wall)
        (box [576 96 $BOTTOM] [1088 112 16] wall)
        (box [0 -112 $BOTTOM] [224 -96 24] wall)
        (box [208 -184 $BOTTOM] [224 -112 24] wall)
        (box [224 -184 $BOTTOM] [592 -168 24] wall)
        (box [592 -184 $BOTTOM] [1088 -168 16] wall)
        (box [1088 -184 $BOTTOM] [1104 112 16] wall)
    ])
    (entity ball_start { origin: "64 0 0", angle: 0 })
    (cup-hole [960 0] $LOWER)
    # The tower stands from x 448 to 576.
    (entity windmill { origin: "444 0 128", angle: 0, speed: 1.2 })
    (entity fall_zone {} [(box [-2048 -2048 -320] [3136 2048 -240] trigger)])
]
