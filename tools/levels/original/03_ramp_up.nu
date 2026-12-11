# Level 3: a ramp up to a raised goal. Teaches building speed to climb, and coin detours.
# Map units: 64 = 1 m, Z up. The course runs along +X ("forward" for angle 0).
use ../../brush.nu *

map [
    (entity worldspawn {
        mapversion: 220
        title: "Ramp Up"
        time_limit: 60
        coins_required: 3
        star_coins: 4
        star_time: 35
        star_time_hard: 46
    } [
        # Lower floor, walled except where the ramp leaves it.
        (box [0 -160 -16] [448 160 0] floor)
        (box [-16 -176 -16] [0 176 16] wall)
        (box [0 -176 -16] [448 -160 16] wall)
        (box [0 160 -16] [448 176 16] wall)
        # The ramp: 3 m wide, rising 0.75 m over 5 m. No rails!
        (wedge [448 -96 0] [768 96 48] "+x" floor)
        # Upper platform with the goal, low walls on three sides.
        (box [768 -128 32] [1088 128 48] floor)
        (box [768 -144 32] [1088 -128 64] wall)
        (box [768 128 32] [1088 144 64] wall)
        (box [1088 -144 32] [1104 144 64] wall)
    ])
    (entity ball_start { origin: "64 0 8", angle: 0 })
    # Two coins in the lower floor's corners, one halfway up the ramp.
    (entity coin { origin: "256 -128 16" })
    (entity coin { origin: "256 128 16" })
    (entity coin { origin: "608 0 40" })
    # A fourth coin off to the side of the upper platform, for the coin star.
    (entity coin { origin: "850 100 64" })
    (entity goal {} [(box [992 -48 48] [1056 48 96] goal)])
    (entity fall_zone {} [(box [-2048 -2048 -128] [3072 2048 -64] trigger)])
]
