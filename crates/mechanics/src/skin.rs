//! The outside of a solid that is stored as convex pieces: every surface that can
//! really be seen or touched, exactly once, and none of the hidden seams.

use crate::{pierce::{Piece, Rows}, space::V3};
use std::collections::BTreeMap;

pub struct Patch {
    pub normal: V3,
    /// Laid bare by a cut.
    pub raw: bool,
    pub corners: Vec<V3>,
}

const SAME: f64 = 1e-6;
/// Patches smaller than this cannot be seen (a square of 0.03 mm).
const SPECK: f64 = 1e-9;

fn area(p: &[V3]) -> f64 {
    (1..p.len().saturating_sub(1))
        .map(|i| (p[i] - p[0]).cross(p[i + 1] - p[0]))
        .fold(V3::default(), |a, b| a + b)
        .length() * 0.5
}

/// Divides a flat convex patch along a line into inside and outside parts.
fn divide(p: &[V3], n: V3, limit: f64) -> (Vec<V3>, Vec<V3>) {
    let (mut low, mut high) = (vec![], vec![]);
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        let (da, db) = (n.dot(a) - limit, n.dot(b) - limit);
        if da <= 0.0 {
            low.push(a);
        }
        if da >= 0.0 {
            high.push(a);
        }
        if (da < 0.0 && db > 0.0) || (da > 0.0 && db < 0.0) {
            let m = a + (b - a) * (da / (da - db));
            low.push(m);
            high.push(m);
        }
    }
    (low, high)
}

/// What is left of these patches after covering them with another flat shape.
fn uncover(patches: Vec<Vec<V3>>, cover: &[V3], cover_normal: V3) -> Vec<Vec<V3>> {
    let mut left = vec![];
    for p in patches {
        let (mut inside, mut parts) = (p.clone(), vec![]);
        for i in 0..cover.len() {
            let (a, b) = (cover[i], cover[(i + 1) % cover.len()]);
            let out = (b - a).cross(cover_normal).unit();
            let (low, high) = divide(&inside, out, out.dot(a));
            if area(&high) > SPECK {
                parts.push(high);
            }
            inside = low;
            if area(&inside) <= SPECK {
                break;
            }
        }
        if area(&inside) <= SPECK {
            left.push(p);
        } else {
            left.append(&mut parts);
        }
    }
    left
}

/// Two flat convex patches that share a whole edge, as one, if that is convex too.
fn unite(a: &[V3], b: &[V3], n: V3) -> Option<Vec<V3>> {
    const NEAR: f64 = 1e-12;
    let same = |p: V3, q: V3| (p - q).dot(p - q) < NEAR;
    for i in 0..a.len() {
        let (p, q) = (a[i], a[(i + 1) % a.len()]);
        for j in 0..b.len() {
            if !same(b[j], q) || !same(b[(j + 1) % b.len()], p) {
                continue;
            }
            let mut all: Vec<V3> = (1..=a.len()).map(|k| a[(i + k) % a.len()]).collect();
            all.extend((2..b.len()).map(|k| b[(j + k) % b.len()]));
            // Drop corners on a straight line, refuse corners that point inwards.
            let mut k = 0;
            while k < all.len() && all.len() > 3 {
                let m = all.len();
                let (u, v) = (all[k] - all[(k + m - 1) % m], all[(k + 1) % m] - all[k]);
                let bend = u.cross(v).dot(n);
                let straight = 1e-9 * (1.0 + u.length() + v.length()) + 1e-6 * u.length() * v.length();
                if bend < -straight {
                    return None;
                }
                if bend < straight {
                    all.remove(k);
                } else {
                    k += 1;
                }
            }
            return Some(all);
        }
    }
    None
}

/// Joins patches of the same surface, so that there is less to draw.
fn gather(all: Vec<Patch>) -> Vec<Patch> {
    // Patches of one surface come from the same cut, so they face exactly the same way.
    let mut sides: BTreeMap<(bool, [u64; 3]), Vec<Patch>> = BTreeMap::new();
    for p in all {
        sides.entry((p.raw, p.normal.array().map(|v| (v + 0.0).to_bits()))).or_default().push(p);
    }
    let mut done: Vec<Patch> = vec![];
    for side in sides.into_values() {
        gather_side(side, &mut done);
    }
    done
}

fn gather_side(mut all: Vec<Patch>, done: &mut Vec<Patch>) {
    while let Some(mut p) = all.pop() {
        let level = p.normal.dot(p.corners[0]);
        let mut i = 0;
        while i < all.len() {
            let q = &all[i];
            let flat = q.raw == p.raw && q.normal.dot(p.normal) > 0.999_999_9
                && (p.normal.dot(q.corners[0]) - level).abs() < SAME;
            match if flat { unite(&p.corners, &q.corners, p.normal) } else { None } {
                Some(c) => {
                    p.corners = c;
                    all.swap_remove(i);
                    i = 0;
                }
                None => i += 1,
            }
        }
        done.push(p);
    }
}

pub fn skin(pieces: &[Piece]) -> Vec<Patch> {
    let mut all = vec![];
    let rows = Rows::of(pieces);
    let e = V3 { x: SAME, y: SAME, z: SAME };
    for (i, p) in pieces.iter().enumerate() {
        let touching: Vec<&Piece> = rows.near(pieces, p.low - e, p.high + e)
            .filter(|q| {
                !std::ptr::eq(*q, &pieces[i]) && p.low.x <= q.high.x + SAME && q.low.x <= p.high.x + SAME
                    && p.low.y <= q.high.y + SAME && q.low.y <= p.high.y + SAME
                    && p.low.z <= q.high.z + SAME && q.low.z <= p.high.z + SAME
            })
            .collect();
        for f in &p.shape.faces {
            let mut patches = vec![f.corners.clone()];
            if f.raw {
                for g in touching.iter().flat_map(|q| &q.shape.faces) {
                    if (f.limit + g.limit).abs() < SAME && f.normal.dot(g.normal) < -0.999_999 {
                        patches = uncover(patches, &g.corners, g.normal);
                        if patches.is_empty() {
                            break;
                        }
                    }
                }
            }
            all.extend(patches.into_iter().map(|corners| Patch { normal: f.normal, raw: f.raw, corners }));
        }
    }
    gather(all)
}

/// Sides that turn less than this against each other belong to one rounded surface
/// (cosine of the angle).
const ONE: f64 = 0.26;

/// A corner of a triangle: where, which way the surface faces there, laid bare by a cut.
pub type Corner = (V3, V3, bool);

/// The same outside as triangles, with what was never cut rounded off: a trunk of flat
/// sides looks like the round one that it stands for. Sharp edges and the rims of holes
/// stay where they are, so that there are no gaps. `times`: how often all triangles are
/// divided into four.
pub fn rounded(patches: &[Patch], times: usize) -> Vec<Corner> {
    let key = |p: V3| ((p.x * 1e5).round() as i64, (p.y * 1e5).round() as i64, (p.z * 1e5).round() as i64);
    type Key = (i64, i64, i64);
    let fans = |raw: bool| patches.iter().filter(move |p| p.raw == raw).flat_map(|p| (1..p.corners.len().max(2) - 1).map(move |i| ([p.corners[0], p.corners[i], p.corners[i + 1]], p.normal)));
    // Which way the sides around every corner face, each weighted by its angle there.
    let mut around: BTreeMap<Key, Vec<V3>> = BTreeMap::new();
    for (t, n) in fans(false) {
        for k in 0..3 {
            let (a, b) = ((t[(k + 1) % 3] - t[k]).unit(), (t[(k + 2) % 3] - t[k]).unit());
            around.entry(key(t[k])).or_default().push(n * crate::math::angle_of(a.cross(b).length(), a.dot(b)).abs().max(1e-6));
        }
    }
    let mut now: Vec<[(V3, V3); 3]> = fans(false).map(|(t, n)| t.map(|p| {
        let sum = around[&key(p)].iter().filter(|m| m.unit().dot(n) > ONE).fold(V3::default(), |s, m| s + *m);
        (p, if sum.length() > 1e-9 { sum.unit() } else { n })
    })).collect();
    for _ in 0..times {
        // Both sides of an edge have to bend it in the same way: how often it was met,
        // which way the surface faces at its ends, one side of it, how far its middle
        // comes out for each side alone, and whether it is a sharp one.
        #[derive(Default)]
        struct Edge { met: usize, ends: (V3, V3), flat: V3, out: V3, sharp: bool }
        // The middle of a curve that leaves both ends at a right angle to their normals.
        let bulge = |way: V3, a: V3, b: V3| (b * way.dot(b) - a * way.dot(a)) * 0.125;
        let mut edges: BTreeMap<(Key, Key), Edge> = BTreeMap::new();
        for t in &now {
            let flat = (t[1].0 - t[0].0).cross(t[2].0 - t[0].0).unit();
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                let (a, b) = if key(a.0) < key(b.0) { (a, b) } else { (b, a) };
                let e = edges.entry((key(a.0), key(b.0))).or_default();
                e.sharp |= e.met == 1 && e.flat.dot(flat) < ONE;
                e.met += 1;
                e.flat = flat;
                e.ends = (e.ends.0 + a.1, e.ends.1 + b.1);
                e.out += bulge(b.0 - a.0, a.1, b.1);
            }
        }
        let middle = |a: (V3, V3), b: (V3, V3)| {
            let (p, q) = if key(a.0) < key(b.0) { (a, b) } else { (b, a) };
            let e = &edges[&(key(p.0), key(q.0))];
            let way = q.0 - p.0;
            let m = (p.0 + q.0) * 0.5;
            let m = match (e.met, e.sharp) {
                (2, false) => m + bulge(way, e.ends.0.unit(), e.ends.1.unit()),
                (2, true) => m + e.out,
                _ => m,
            };
            let n = a.1 + b.1;
            let n = n - way * (2.0 * way.dot(n) / way.dot(way).max(1e-12));
            (m, if n.length() > 1e-9 { n.unit() } else { a.1 })
        };
        now = now.iter().flat_map(|&[a, b, c]| {
            let (ab, bc, ca) = (middle(a, b), middle(b, c), middle(c, a));
            [[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]
        }).collect();
    }
    let old = now.into_iter().flatten().map(|(p, n)| (p, n, false));
    old.chain(fans(true).flat_map(|(t, n)| t.map(|p| (p, n, true)))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{carve::Shape, chance::Chance, pierce::{crater, cut, tunnel, DUST}, space::v3};

    /// The skin of a shot-up brick is closed: the volume worked out from the skin
    /// alone equals the volume of the pieces, so no patch is missing or doubled.
    #[test]
    fn the_skin_has_no_gaps() {
        let mut b = vec![Piece::new(Shape::cuboid(v3(0.0, 0.0, 0.0), v3(0.25, 0.065, 0.12)))];
        let mut luck = Chance::new(9);
        for i in 0..8 {
            let p = v3(0.03 + 0.19 * luck.next(), 0.01 + 0.045 * luck.next(), 0.0);
            let q = p + v3(0.02, 0.005 * i as f64 - 0.02, 0.13);
            cut(&mut b, &tunnel(p - (q - p) * 0.1, q, 0.006, 0.004, v3(0.0, 1.0, 0.0), 8), DUST);
            cut(&mut b, &crater(p, p - q, 0.015, 0.02, 7, &mut luck), DUST);
            let real: f64 = b.iter().map(|p| p.shape.volume()).sum();
            let from_skin: f64 = skin(&b).iter()
                .flat_map(|f| (1..f.corners.len() - 1).map(|i| f.corners[0].dot(f.corners[i].cross(f.corners[i + 1])) / 6.0).collect::<Vec<_>>())
                .sum();
            assert!((real - from_skin).abs() < 2e-3 * real, "{i}: {real} {from_skin}");
        }
    }

    /// A pole with eight sides gets nearly as round as a real one, its ends stay flat,
    /// and nothing opens up between the triangles, also with a hole through it.
    #[test]
    fn a_pole_gets_round() {
        let mut sides = vec![(v3(0.0, 1.0, 0.0), 1.0), (v3(0.0, -1.0, 0.0), 0.0)];
        sides.extend((0..8).map(|k| { let (s, c) = crate::math::sin_cos(std::f64::consts::PI / 4.0 * k as f64); (v3(c, 0.0, s), 0.1) }));
        let mut b = vec![Piece::new(Shape::from_sides(&sides).unwrap())];
        let volume = |t: &[Corner]| t.chunks(3).map(|t| t[0].0.dot(t[1].0.cross(t[2].0)) / 6.0).sum::<f64>();
        // The corners stay, so the round one goes through them.
        let round = std::f64::consts::PI * 0.01 / crate::math::sin_cos(std::f64::consts::PI / 8.0).1.powi(2);
        let (flat, full) = (volume(&rounded(&skin(&b), 0)), volume(&rounded(&skin(&b), 2)));
        assert!(flat < 0.91 * round && (full / round - 1.0).abs() < 0.03, "{flat} {full} {round}");
        assert!(rounded(&skin(&b), 2).iter().all(|c| (-1e-9..1.0 + 1e-9).contains(&c.0.y)));
        cut(&mut b, &tunnel(v3(-0.3, 0.5, 0.0), v3(0.3, 0.5, 0.0), 0.01, 0.01, v3(0.0, 1.0, 0.0), 8), DUST);
        // A closed surface: seen from everywhere as much faces away as comes near.
        let all = rounded(&skin(&b), 1);
        let sum = all.chunks(3).fold(V3::default(), |s, t| s + (t[1].0 - t[0].0).cross(t[2].0 - t[0].0));
        assert!(sum.length() < 2e-4, "{sum:?}");
    }
}
