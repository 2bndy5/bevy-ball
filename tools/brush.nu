# Helpers for writing TrenchBroom `.map` files from nushell scripts.
#
# Levels are normally edited in TrenchBroom, but generating the first versions from code is
# quicker and easier to review. Coordinates are TrenchBroom map units (Z up, 64 units = 1 m in
# game). Use with `use tools/brush.nu *` from a level script (see tools/levels/).
#
# A brush is a convex shape: the space inside all of its face planes. Each face is written as
# three points on its plane; TrenchBroom expects them wound so that
# `(p3 - p1) × (p2 - p1)` points *out* of the brush. Rather than get that right by hand, `face`
# orients each plane using a point known to be inside the brush.

def vsub [a: list, b: list] { [($a.0 - $b.0) ($a.1 - $b.1) ($a.2 - $b.2)] }
def vdot [a: list, b: list] { $a.0 * $b.0 + $a.1 * $b.1 + $a.2 * $b.2 }
def vcross [a: list, b: list] {
    [
        ($a.1 * $b.2 - $a.2 * $b.1)
        ($a.2 * $b.0 - $a.0 * $b.2)
        ($a.0 * $b.1 - $a.1 * $b.0)
    ]
}
def vmean [points: list] {
    let n = $points | length
    [
        ($points | each {|p| $p.0 } | math sum | $in / $n)
        ($points | each {|p| $p.1 } | math sum | $in / $n)
        ($points | each {|p| $p.2 } | math sum | $in / $n)
    ]
}
def fmt-point [p: list] { $"\( ($p.0) ($p.1) ($p.2) \)" }

# Texture axes in TrenchBroom's "Valve 220" style: project the texture along the axis the face
# mostly points along, so walls and floors both get square, unstretched texels.
def uv-axes [normal: list] {
    let ax = $normal.0 | math abs
    let ay = $normal.1 | math abs
    let az = $normal.2 | math abs
    if $az >= $ax and $az >= $ay {
        "[ 1 0 0 0 ] [ 0 -1 0 0 ]"
    } else if $ax >= $ay {
        "[ 0 1 0 0 ] [ 0 0 -1 0 ]"
    } else {
        "[ 1 0 0 0 ] [ 0 0 -1 0 ]"
    }
}

# One face line: the plane through a, b, c, wound to face away from `inside`.
def face [a: list, b: list, c: list, inside: list, texture: string] {
    let normal = vcross (vsub $c $a) (vsub $b $a)
    let pts = if (vdot $normal (vsub $inside $a)) < 0 { [$a $b $c] } else { [$a $c $b] }
    let normal = vcross (vsub $pts.2 $pts.0) (vsub $pts.1 $pts.0)
    # rotation, x/y scale (1 texel = 1 unit), then Quake 2 content/surface flags and value.
    $"(fmt-point $pts.0) (fmt-point $pts.1) (fmt-point $pts.2) ($texture) (uv-axes $normal) 0 1 1 0 0 0"
}

# A brush from faces given as lists of 3+ of its corner points (only the first three are used).
export def brush-from [vertices: list, faces: list, texture: string] {
    let inside = vmean $vertices
    let lines = $faces | each {|f| face $f.0 $f.1 $f.2 $inside $texture }
    ["{" ...$lines "}"] | str join "\n"
}

# An axis-aligned box brush from `min` to `max` corners ([x y z] lists).
export def box [min: list, max: list, texture: string] {
    let x0 = $min.0; let y0 = $min.1; let z0 = $min.2
    let x1 = $max.0; let y1 = $max.1; let z1 = $max.2
    let v = [
        [$x0 $y0 $z0] [$x1 $y0 $z0] [$x0 $y1 $z0] [$x1 $y1 $z0]
        [$x0 $y0 $z1] [$x1 $y0 $z1] [$x0 $y1 $z1] [$x1 $y1 $z1]
    ]
    brush-from $v [
        [$v.0 $v.2 $v.4] # -X
        [$v.1 $v.3 $v.5] # +X
        [$v.0 $v.1 $v.4] # -Y
        [$v.2 $v.3 $v.6] # +Y
        [$v.0 $v.1 $v.2] # -Z
        [$v.4 $v.5 $v.6] # +Z
    ] $texture
}

# A ramp brush spanning `min`..`max`, rising from `min.2` up to `max.2` in the direction given:
# "+x", "-x", "+y" or "-y". The low edge is a sharp edge at floor height, so the ball can roll
# onto it smoothly.
export def wedge [min: list, max: list, rises: string, texture: string] {
    let x0 = $min.0; let y0 = $min.1; let z0 = $min.2
    let x1 = $max.0; let y1 = $max.1; let z1 = $max.2
    # Bottom corners, then the two top corners along the high edge.
    let v = match $rises {
        "+y" => [[$x0 $y0 $z0] [$x1 $y0 $z0] [$x0 $y1 $z0] [$x1 $y1 $z0] [$x0 $y1 $z1] [$x1 $y1 $z1]]
        "-y" => [[$x0 $y1 $z0] [$x1 $y1 $z0] [$x0 $y0 $z0] [$x1 $y0 $z0] [$x0 $y0 $z1] [$x1 $y0 $z1]]
        "+x" => [[$x0 $y0 $z0] [$x0 $y1 $z0] [$x1 $y0 $z0] [$x1 $y1 $z0] [$x1 $y0 $z1] [$x1 $y1 $z1]]
        "-x" => [[$x1 $y0 $z0] [$x1 $y1 $z0] [$x0 $y0 $z0] [$x0 $y1 $z0] [$x0 $y0 $z1] [$x0 $y1 $z1]]
        _ => { error make {msg: $"wedge: unknown direction ($rises)"} }
    }
    # v0,v1: low edge; v2,v3: bottom of the high edge; v4,v5: top of the high edge.
    brush-from $v [
        [$v.0 $v.1 $v.2] # bottom
        [$v.2 $v.3 $v.4] # high end (vertical)
        [$v.0 $v.1 $v.4] # slope
        [$v.0 $v.2 $v.4] # side
        [$v.1 $v.3 $v.5] # other side
    ] $texture
}

# One entity block. `props` is a record of key/value pairs; `brushes` is a list of brush blocks.
export def entity [classname: string, props: record, brushes: list = []] {
    let keys = [[key value]; [classname $classname]] | append ($props | transpose key value)
    let lines = $keys | each {|kv| $"\"($kv.key)\" \"($kv.value)\"" }
    ["{" ...$lines ...$brushes "}"] | str join "\n"
}

# A whole map file's text from its entity blocks (worldspawn first).
export def map [entities: list] {
    let header = "// Game: bevy-ball\n// Format: Quake2 (Valve)"
    let body = $entities | enumerate | each {|e| $"// entity ($e.index)\n($e.item)" }
    [$header ...$body] | str join "\n"
}


# An upright prism: a convex outline (a list of [x y] corners, in order round it) from `z0` up
# to `z1`.
export def prism [corners: list, z0: number, z1: number, texture: string] {
    let n = $corners | length
    let low = $corners | each {|c| [$c.0 $c.1 $z0] }
    let high = $corners | each {|c| [$c.0 $c.1 $z1] }
    let sides = 0..<$n | each {|i|
        let j = ($i + 1) mod $n
        [($low | get $i) ($low | get $j) ($high | get $i)]
    }
    brush-from ($low | append $high) [
        [$low.0 $low.1 $low.2]
        [$high.0 $high.1 $high.2]
        ...$sides
    ] $texture
}

# A prism lying on its side: a convex outline (a list of [x z] corners, in order round it),
# stretched along Y from `y0` to `y1`. Good for curves seen from the side.
export def prism-y [corners: list, y0: number, y1: number, texture: string] {
    let n = $corners | length
    let near = $corners | each {|c| [$c.0 $y0 $c.1] }
    let far = $corners | each {|c| [$c.0 $y1 $c.1] }
    let sides = 0..<$n | each {|i|
        let j = ($i + 1) mod $n
        [($near | get $i) ($near | get $j) ($far | get $i)]
    }
    brush-from ($near | append $far) [
        [$near.0 $near.1 $near.2]
        [$far.0 $far.1 $far.2]
        ...$sides
    ] $texture
}

# A putting green with a cup in it: the brushes of a floor slab from `min` to `max`, with an
# eight-sided opening 48 units across around `centre` ([x y]). A 0.5 m ball is 32 across.
#
# Brushes can only be convex, so a hole can't be cut out of one: the floor is four slabs round a
# square opening, with a corner piece in each corner to make it eight-sided.
export def cup-floor [min: list, max: list, centre: list] {
    let r = 24 # half the opening's width
    let c = 10 # half the length of each side: r * tan(22.5 degrees), rounded
    let x = $centre.0; let y = $centre.1
    let z0 = $min.2; let z1 = $max.2
    let corners = [[1 1] [1 -1] [-1 1] [-1 -1]] | each {|s|
        prism [
            [($x + $s.0 * $r) ($y + $s.1 * $c)]
            [($x + $s.0 * $c) ($y + $s.1 * $r)]
            [($x + $s.0 * $r) ($y + $s.1 * $r)]
        ] $z0 $z1 green
    }
    [
        (box $min [($x - $r) $max.1 $z1] green)
        (box [($x + $r) $min.1 $z0] $max green)
        (box [($x - $r) $min.1 $z0] [($x + $r) ($y - $r) $z1] green)
        (box [($x - $r) ($y + $r) $z0] [($x + $r) $max.1 $z1] green)
        (box [($x - $r) ($y - $r) $z0] [($x + $r) ($y + $r) ($z0 + 4)] cup)
        ...$corners
    ]
}

# The `hole` entity for a cup made by `cup-floor` in a 48 unit thick floor with its top at `top`. It starts 20 units
# down, so a ball that's fast enough to cross the opening passes over without touching it.
export def cup-hole [centre: list, top: number = 0] {
    let x = $centre.0; let y = $centre.1
    entity hole {} [(box [($x - 24) ($y - 24) ($top - 44)] [($x + 24) ($y + 24) ($top - 20)] trigger)]
}
