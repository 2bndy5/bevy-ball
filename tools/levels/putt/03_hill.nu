# Putt hole 3: over a hill, with the cup off to one side. Too soft and the ball rolls back.
# Map units: 64 = 1 m, Z up. The course runs along +X.
use ../../brush.nu *

map [
    (entity worldspawn { mapversion: 220 } [
        ...(cup-floor [0 -96 -48] [832 96 0] [704 32])
        (wedge [256 -96 0] [352 96 32] "+x" green)
        (box [352 -96 0] [480 96 32] green)
        (wedge [480 -96 0] [576 96 32] "-x" green)
        # Taller walls than the other holes: the ball can hop off the hill.
        (box [0 -112 -48] [832 -96 56] wall)
        (box [0 96 -48] [832 112 56] wall)
        # Low behind the tee, so it doesn't hide the ball.
        (box [-16 -112 -48] [0 112 24] wall)
        (box [832 -112 -48] [848 112 56] wall)
    ])
    (entity ball_start { origin: "64 0 0", angle: 0 })
    (cup-hole [704 32])
    (entity fall_zone {} [(box [-2048 -2048 -192] [2880 2048 -128] trigger)])
]
