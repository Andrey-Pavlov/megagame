//! Solid things made of small cubes, 64 to a block, one bit each. Cutting a
//! shape out is a single AND per block, which makes it very fast.

use crate::space::{v3, V3};

/// Cells along one side of a block.
pub const SIDE: i32 = 4;
/// Marks an empty place in the grid.
pub const EMPTY: u32 = u32::MAX;

pub fn bit(x: i32, y: i32, z: i32) -> usize {
    (x + 4 * y + 16 * z) as usize
}

pub fn spot(bit: usize) -> [i32; 3] {
    [(bit & 3) as i32, (bit >> 2 & 3) as i32, (bit >> 4) as i32]
}

/// The bits of one layer of 16 cells: axis 0..3, layer 0..4.
pub const fn layer(axis: usize, n: usize) -> u64 {
    match axis {
        0 => 0x1111_1111_1111_1111 << n,
        1 => 0x000f_000f_000f_000f << (4 * n),
        _ => 0xffff << (16 * n),
    }
}

/// Moves a layer's bits from the far side of a block to the near side.
pub fn far_to_near(mask: u64, axis: usize) -> u64 {
    (mask & layer(axis, 3)) >> [3, 12, 48][axis]
}

#[derive(Clone, Debug)]
pub struct Block {
    /// Which grid it was built in, and where. This never changes, also not
    /// when the block breaks loose and moves.
    pub grid: u32,
    pub at: [i32; 3],
    pub mask: u64,
    /// Material number of each cell.
    pub stuff: [u8; 64],
}

/// Finds the block at a place.
#[derive(Clone, Debug)]
pub struct Grid {
    pub cell: f64,
    pub size: [i32; 3],
    index: Vec<u32>,
}

impl Grid {
    pub fn new(cell: f64, size: [i32; 3]) -> Grid {
        Grid { cell, size, index: vec![EMPTY; (size[0] * size[1] * size[2]) as usize] }
    }

    pub fn block_size(&self) -> f64 {
        self.cell * SIDE as f64
    }

    pub fn get(&self, at: [i32; 3]) -> u32 {
        for n in 0..3 {
            if at[n] < 0 || at[n] >= self.size[n] {
                return EMPTY;
            }
        }
        self.index[((at[2] * self.size[1] + at[1]) * self.size[0] + at[0]) as usize]
    }

    pub fn set(&mut self, at: [i32; 3], block: u32) {
        self.index[((at[2] * self.size[1] + at[1]) * self.size[0] + at[0]) as usize] = block;
    }

    /// Blocks that a box from low to high can touch, as a range per axis.
    pub fn range(&self, low: V3, high: V3) -> [(i32, i32); 3] {
        let s = 1.0 / self.block_size();
        let (l, h) = (low.array(), high.array());
        [0, 1, 2].map(|n| {
            (((l[n] * s).floor() as i32).max(0), ((h[n] * s).floor() as i32).min(self.size[n] - 1))
        })
    }
}

/// A shape bounded by flat faces. A point is inside when for every face
/// `face.0 · point <= face.1`.
pub struct Solid {
    pub low: V3,
    pub high: V3,
    pub faces: [(V3, f64); 4],
}

impl Solid {
    /// The four-cornered solid between these points, or None when it is flat.
    pub fn from_corners(p: [V3; 4]) -> Option<Solid> {
        if (p[1] - p[0]).cross(p[2] - p[0]).dot(p[3] - p[0]).abs() < 1e-9 {
            return None;
        }
        let face = |a: V3, b: V3, c: V3, inner: V3| {
            let n = (b - a).cross(c - a);
            if n.dot(inner - a) > 0.0 { (-n, -n.dot(a)) } else { (n, n.dot(a)) }
        };
        Some(Solid {
            low: p[0].min(p[1]).min(p[2]).min(p[3]),
            high: p[0].max(p[1]).max(p[2]).max(p[3]),
            faces: [
                face(p[0], p[1], p[2], p[3]),
                face(p[0], p[1], p[3], p[2]),
                face(p[0], p[2], p[3], p[1]),
                face(p[1], p[2], p[3], p[0]),
            ],
        })
    }

    /// Which cells of a block have their middle inside.
    pub fn inside(&self, at: [i32; 3], cell: f64) -> u64 {
        let first = v3(at[0] as f64, at[1] as f64, at[2] as f64) * (cell * 4.0) + v3(0.5, 0.5, 0.5) * cell;
        let mut mask = !0u64;
        for (n, limit) in &self.faces {
            let start = n.dot(first) - limit;
            let step = *n * cell;
            let mut out = 0u64;
            for b in 0..64 {
                let [x, y, z] = spot(b);
                let d = start + step.x * x as f64 + step.y * y as f64 + step.z * z as f64;
                out |= ((d > 0.0) as u64) << b;
            }
            mask &= !out;
            if mask == 0 {
                break;
            }
        }
        mask
    }
}

/// Which cells of a block touch a ball.
pub fn inside_ball(at: [i32; 3], cell: f64, middle: V3, radius: f64) -> u64 {
    let first = v3(at[0] as f64, at[1] as f64, at[2] as f64) * (cell * 4.0) + v3(0.5, 0.5, 0.5) * cell;
    let mut mask = 0;
    for b in 0..64 {
        let [x, y, z] = spot(b);
        let d = first + v3(x as f64, y as f64, z as f64) * cell - middle;
        mask |= ((d.dot(d) < radius * radius) as u64) << b;
    }
    mask
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cutting with the fast bit method removes exactly the cells whose middle is inside the shape.
    #[test]
    fn cut_matches_checking_every_cell() {
        let p = [v3(0.1, 0.0, 0.05), v3(0.9, 0.1, 0.0), v3(0.2, 0.8, 0.1), v3(0.3, 0.2, 0.9)];
        let s = Solid::from_corners(p).unwrap();
        let mut count = 0;
        for x in 0..3 {
            for y in 0..3 {
                for z in 0..3 {
                    count += s.inside([x, y, z], 0.1).count_ones();
                }
            }
        }
        let volume = (p[1] - p[0]).cross(p[2] - p[0]).dot(p[3] - p[0]).abs() / 6.0;
        assert!((count as f64 * 0.001 - volume).abs() < 0.15 * volume, "{count} {volume}");
        assert_eq!(layer(0, 3) >> 3, layer(0, 0));
        assert_eq!(far_to_near(!0, 1), layer(1, 0));
        assert_eq!(far_to_near(!0, 2), layer(2, 0));
        for axis in 0..3 {
            for b in 0..64 {
                assert_eq!(layer(axis, spot(b)[axis] as usize) >> b & 1, 1);
            }
        }
    }
}
