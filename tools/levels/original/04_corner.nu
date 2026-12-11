# Level 4: an L-shaped course turning left. Teaches turning the camera (Q / E, right stick).
# Map units: 64 = 1 m, Z up. The first leg runs along +X, the second along +Y (to the left).
use ../../brush.nu *

map [
    (entity worldspawn {
        mapversion: 220
        title: "Corner"
        time_limit: 60
        coins_required: 3
        star_coins: 4
        star_time: 29
        star_time_hard: 43
    } [
        # First leg and the corner.
        (box [0 -128 -16] [896 128 0] floor)
        (box [-16 -144 -16] [0 144 16] wall)          # behind the start
        (box [0 -144 -16] [912 -128 16] wall)         # right side, round the corner
        (box [0 128 -16] [640 144 16] wall)           # left side, up to the corner
        (box [896 -128 -16] [912 768 16] wall)        # far side of the corner and second leg
        # Second leg, heading left.
        (box [640 128 -16] [896 768 0] floor)
        (box [624 144 -16] [640 768 16] wall)         # inner side of the second leg
    ])
    (entity ball_start { origin: "64 0 8", angle: 0 })
    (entity coin { origin: "320 0 16" })
    (entity coin { origin: "768 0 16" })
    (entity coin { origin: "768 416 16" })
    # A fourth coin in the corner's outer dead end, for the coin star.
    (entity coin { origin: "864 -96 16" })
    # The second leg's end is open: overshoot the goal and you fall.
    (entity goal {} [(box [720 640 0] [816 704 48] goal)])
    (entity fall_zone {} [(box [-2048 -2048 -128] [3072 2048 -64] trigger)])
]
