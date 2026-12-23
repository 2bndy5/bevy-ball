# Putt hole 2: a left turn. The angled block in the corner sends a straight shot round it.
# Map units: 64 = 1 m, Z up. The first leg runs along +X, the second along +Y (to the left).
use ../../brush.nu *

map [
    (entity worldspawn { mapversion: 220 } [
        (box [0 -96 -48] [512 96 0] green)
        ...(cup-floor [320 96 -48] [512 544 0] [416 464])
        (prism [[384 -96] [512 -96] [512 32]] 0 32 wall)   # the bank-shot block
        (box [-16 -112 -48] [0 112 32] wall)               # behind the start
        (box [0 -112 -48] [528 -96 32] wall)               # right side
        (box [0 96 -48] [320 112 32] wall)                 # left side, up to the corner
        (box [512 -96 -48] [528 560 32] wall)              # far side of both legs
        (box [304 112 -48] [320 560 32] wall)              # inner side of the second leg
        (box [320 544 -48] [512 560 32] wall)              # the end
    ])
    (entity ball_start { origin: "64 0 0", angle: 0 })
    (cup-hole [416 464])
    (entity fall_zone {} [(box [-2048 -2048 -192] [2560 2560 -128] trigger)])
]
