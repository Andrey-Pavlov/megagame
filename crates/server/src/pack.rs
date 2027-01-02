//! Packs shapes as text that a screen can unpack in one go (base64 of plain numbers).

use mechanics::{skin::{rounded, Patch}, space::V3};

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
/// clockwise seen from outside, old surface first and rounded off so many times.
pub fn triangles(patches: &[Patch], times: usize, shift: V3, out: &mut String) {
    let corners = if times > 0 { rounded(patches, times) } else {
        [false, true].into_iter().flat_map(|raw| patches.iter().filter(move |p| p.raw == raw))
            .flat_map(|p| (1..p.corners.len().max(2) - 1).flat_map(move |i| [p.corners[0], p.corners[i], p.corners[i + 1]].map(|c| (c, p.normal, p.raw)))).collect()
    };
    let (mut points, mut normals) = (Vec::with_capacity(corners.len() * 12), Vec::with_capacity(corners.len() * 12));
    let old = corners.iter().filter(|c| !c.2).count();
    for t in corners.chunks(3) {
        for (p, n, _) in [t[0], t[2], t[1]] {
            (p + shift).array().iter().for_each(|v| points.extend_from_slice(&(*v as f32).to_le_bytes()));
            n.array().iter().for_each(|v| normals.extend_from_slice(&(*v as f32).to_le_bytes()));
        }
    }
    *out += &format!(" {} {} ", old, corners.len() - old);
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
