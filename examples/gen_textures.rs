//! Writes the level textures in `assets/textures/` (run with `nur textures`).
//!
//! They're simple patterns drawn in code, so they're ours to license, and easy to restyle. Each
//! is 64×64 pixels; levels map one texel to one map unit, so a texture tile is 1 m in game.
use image::{Rgb, RgbImage};

const SIZE: u32 = 64;

/// A flat colour with a darker 2-pixel border, so tiles show a 1 m grid as the ball rolls.
fn bordered(fill: [u8; 3], border: [u8; 3]) -> RgbImage {
    RgbImage::from_fn(SIZE, SIZE, |x, y| {
        let edge = x < 2 || y < 2 || x >= SIZE - 2 || y >= SIZE - 2;
        Rgb(if edge { border } else { fill })
    })
}

/// A checkerboard of `cell`-pixel squares.
fn checker(a: [u8; 3], b: [u8; 3], cell: u32) -> RgbImage {
    RgbImage::from_fn(SIZE, SIZE, |x, y| {
        Rgb(if (x / cell + y / cell).is_multiple_of(2) {
            a
        } else {
            b
        })
    })
}

fn main() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/textures");
    std::fs::create_dir_all(&dir).expect("create assets/textures");
    let textures = [
        ("floor", bordered([206, 204, 196], [150, 148, 140])),
        ("wall", bordered([74, 112, 178], [52, 80, 132])),
        ("goal", checker([70, 190, 110], [235, 245, 235], 8)),
        ("green", bordered([98, 168, 92], [84, 150, 80])),
        ("cup", bordered([34, 38, 34], [22, 24, 22])),
        // Only seen in TrenchBroom: `trigger` faces are removed when a level loads.
        ("trigger", checker([200, 40, 200], [40, 10, 40], 16)),
    ];
    for (name, image) in textures {
        let path = dir.join(format!("{name}.png"));
        image.save(&path).expect("write texture");
        println!("wrote {}", path.display());
    }
}
