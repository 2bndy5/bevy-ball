# Level 7: a 4.5 m gap, too wide without a boost.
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
        ...(platform 0 256)
        ...(platform 544 928)
        (box [-16 -144 -16] [0 144 16] wall)
        # Higher than the others: balls arrive here fast.
        (box [928 -144 -16] [944 144 64] wall)
    ])
    (entity ball_start { origin: "64 0 8", angle: 0 })
    (entity pickup { origin: "128 0 16", kind: "boost" })
    (entity coin { origin: "160 -96 16" })
    (entity coin { origin: "160 96 16" })
    (entity coin { origin: "720 -64 16" })
    (entity coin { origin: "720 64 16" })
    (entity goal {} [(box [832 -48 0] [880 48 48] goal)])
    (entity fall_zone {} [(box [-2048 -2048 -128] [2944 2048 -64] trigger)])
]
