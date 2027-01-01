//! Packs shapes as text that a screen can unpack in one go (base64 of plain numbers).

use mechanics::{skin::Patch, space::V3};

const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64(bytes: &[u8], out: &mut String) {
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            out.push(if k > c.len() { '=' } else { LETTERS[(n >> (18 - 6 * k) & 63) as usize] as char });
        }
    }
}

/// " corners_of_old_surface corners_of_fresh_surface points normals": triangles,
/// clockwise seen from outside, old surface first.
pub fn triangles(patches: &[Patch], shift: V3, out: &mut String) {
    let (mut points, mut normals, mut counts) = (vec![], vec![], [0usize; 2]);
    for raw in [false, true] {
        for p in patches.iter().filter(|p| p.raw == raw) {
            for i in 1..p.corners.len() - 1 {
                for c in [p.corners[0], p.corners[i + 1], p.corners[i]] {
                    for v in (c + shift).array() {
                        points.extend_from_slice(&(v as f32).to_le_bytes());
                    }
                    for v in p.normal.array() {
                        normals.extend_from_slice(&(v as f32).to_le_bytes());
                    }
                }
                counts[raw as usize] += 3;
            }
        }
    }
    *out += &format!(" {} {} ", counts[0], counts[1]);
    base64(&points, out);
    out.push(' ');
    base64(&normals, out);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The packing matches the known examples of the base64 standard.
    #[test]
    fn base64_matches_the_standard() {
        for (a, b) in [("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foobar", "Zm9vYmFy")] {
            let mut s = String::new();
            base64(a.as_bytes(), &mut s);
            assert_eq!(s, b);
        }
    }
}
