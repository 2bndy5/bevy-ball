# Level 1: a straight, walled runway. Teaches tilting, coins and the goal.
# Map units: 64 = 1 m, Z up. The course runs along +X, which is "forward" for angle 0.
use ../../brush.nu *

map [
    (entity worldspawn {
        mapversion: 220
        title: "First Roll"
        time_limit: 60
        coins_required: 2
        star_coins: 3
        star_time: 48
        star_time_hard: 53
    } [
        (box [0 -128 -16] [640 128 0] floor)       # floor: 10 m long, 4 m wide
        (box [0 -144 -16] [640 -128 16] wall)      # right wall (low, 0.25 m)
        (box [0 128 -16] [640 144 16] wall)        # left wall
        (box [-16 -144 -16] [0 144 16] wall)       # back wall behind the start
    ])
    (entity ball_start { origin: "64 0 8", angle: 0 })
    (entity coin { origin: "224 -64 16" })
    (entity coin { origin: "352 64 16" })
    (entity coin { origin: "480 0 16" })
    # The goal is a trigger volume at the far end; the far end itself is open, so overshooting
    # the goal means falling off.
    (entity goal {} [(box [576 -48 0] [624 48 48] goal)])
    # Far below the level: touching it means the ball fell off.
    (entity fall_zone {} [(box [-2048 -2048 -128] [2688 2048 -64] trigger)])
]
