# Level 2: a narrow bridge with no rails. Teaches gentle, careful tilting.
# Map units: 64 = 1 m, Z up. The course runs along +X ("forward" for angle 0).
use ../../brush.nu *

map [
    (entity worldspawn {
        mapversion: 220
        title: "Narrow Bridge"
        time_limit: 45
        coins_required: 2
        star_coins: 3
        star_time: 28
        star_time_hard: 36
    } [
        # Start pad, walled on three sides.
        (box [0 -128 -16] [256 128 0] floor)
        (box [-16 -144 -16] [0 144 16] wall)
        (box [0 -144 -16] [256 -128 16] wall)
        (box [0 128 -16] [256 144 16] wall)
        # The bridge: 1 m wide, 8 m long, no rails.
        (box [256 -32 -16] [768 32 0] floor)
        # End pad, walled except where the bridge arrives.
        (box [768 -128 -16] [1024 128 0] floor)
        (box [768 -144 -16] [1024 -128 16] wall)
        (box [768 128 -16] [1024 144 16] wall)
        (box [1024 -144 -16] [1040 144 16] wall)
    ])
    (entity ball_start { origin: "64 0 8", angle: 0 })
    (entity coin { origin: "384 0 16" })
    (entity coin { origin: "512 0 16" })
    (entity coin { origin: "640 0 16" })
    (entity goal {} [(box [928 -48 0] [992 48 48] goal)])
    (entity fall_zone {} [(box [-2048 -2048 -128] [3072 2048 -64] trigger)])
]
