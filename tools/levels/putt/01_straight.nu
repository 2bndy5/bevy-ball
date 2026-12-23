# Putt hole 1: a straight lane. Teaches aiming and how hard to hit.
# Map units: 64 = 1 m, Z up. The course runs along +X, which is "forward" for angle 0.
use ../../brush.nu *

map [
    # The hole's title and par live in its set.ron entry.
    (entity worldspawn { mapversion: 220 } [
        ...(cup-floor [0 -96 -48] [640 96 0] [544 0])
        (box [0 -112 -48] [640 -96 32] wall)
        (box [0 96 -48] [640 112 32] wall)
        (box [-16 -112 -48] [0 112 32] wall)
        (box [640 -112 -48] [656 112 32] wall)
    ])
    (entity ball_start { origin: "64 0 0", angle: 0 })
    (cup-hole [544 0])
    # Far below: touching it means the ball bounced over a wall.
    (entity fall_zone {} [(box [-2048 -2048 -192] [2688 2048 -128] trigger)])
]
