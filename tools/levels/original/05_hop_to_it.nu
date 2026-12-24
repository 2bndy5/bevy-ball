# Level 5: two gaps, 1.5 m and 2 m wide. Teaches hopping.
# Map units: 64 = 1 m, Z up. The course runs along +X ("forward" for angle 0).
use ../../brush.nu *

# A platform from x1 to x2 with a low wall along both sides.
def platform [x1: int, x2: int] {
    [
        (box [$x1 -128 -16] [$x2 128 0] floor)
        (box [$x1 -144 -16] [$x2 -128 16] wall)
        (box [$x1 128 -16] [$x2 144 16] wall)
    ]
}

map [
    # The level's rules (title, time limit, coins, star goals) live in its set.ron entry.
    (entity worldspawn {
        mapversion: 220
    } [
        ...(platform 0 320)
        ...(platform 416 736)
        ...(platform 864 1184)
        (box [-16 -144 -16] [0 144 16] wall)
        (box [1184 -144 -16] [1200 144 16] wall)
    ])
    (entity ball_start { origin: "64 0 8", angle: 0 })
    # A coin over each gap, at the height of a hop, and two beside the straight line.
    (entity coin { origin: "200 -80 16" })
    (entity coin { origin: "368 0 40" })
    (entity coin { origin: "576 80 16" })
    (entity coin { origin: "800 0 40" })
    (entity goal {} [(box [1088 -48 0] [1136 48 48] goal)])
    (entity fall_zone {} [(box [-2048 -2048 -128] [3200 2048 -64] trigger)])
]
