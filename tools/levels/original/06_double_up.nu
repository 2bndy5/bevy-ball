# Level 6: a 0.8 m ledge, too high for one hop. Teaches the double hop.
# Map units: 64 = 1 m, Z up. The course runs along +X ("forward" for angle 0).
use ../../brush.nu *

map [
    # The level's rules (title, time limit, coins, star goals) live in its set.ron entry.
    (entity worldspawn {
        mapversion: 220
    } [
        # The lower floor, walled except where the ledge is.
        (box [0 -160 -16] [448 160 0] floor)
        (box [-16 -176 -16] [0 176 16] wall)
        (box [0 -176 -16] [448 -160 16] wall)
        (box [0 160 -16] [448 176 16] wall)
        (box [448 -176 -16] [464 -144 16] wall)
        (box [448 144 -16] [464 176 16] wall)
        # The ledge, with the goal on top and low walls on three sides.
        (box [448 -128 -16] [832 128 51] floor)
        (box [448 -144 -16] [832 -128 67] wall)
        (box [448 128 -16] [832 144 67] wall)
        (box [832 -144 -16] [848 144 67] wall)
    ])
    (entity ball_start { origin: "64 0 8", angle: 0 })
    (entity pickup { origin: "224 0 16", kind: "double_hop" })
    # Two coins in the lower floor's corners, two on top.
    (entity coin { origin: "128 -112 16" })
    (entity coin { origin: "128 112 16" })
    (entity coin { origin: "560 -80 67" })
    (entity coin { origin: "700 80 67" })
    (entity goal {} [(box [752 -48 51] [800 48 99] goal)])
    (entity fall_zone {} [(box [-2048 -2048 -128] [2880 2048 -64] trigger)])
]
