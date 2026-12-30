//! Cutting solid shapes with solid shapes, at game speed (boolean subtract).
//!
//! Every shape is a convex solid with flat faces. Taking a convex tool out of it
//! leaves a few smaller convex solids that fit together exactly, so cuts are
//! true and smooth, never blocky, and the result can be cut again. A laser, a
//! drill, an explosion or a car can all be a tool.

use crate::math::{sin_cos, PI};
use crate::space::{v3, M3, V3, ZERO};

/// Points closer than this to a cutting plane count as on it.
const ON: f64 = 1e-7;

#[derive(Clone, Debug)]
pub struct Face {
    pub normal: V3,
    /// `normal · point` for points on the face. Inside is lower.
    pub limit: f64,
    /// Around the face, anticlockwise seen from outside.
    pub corners: Vec<V3>,
    /// True when this side was made by a cut.
    pub raw: bool,
}

#[derive(Clone, Debug)]
pub struct Shape {
    pub faces: Vec<Face>,
}

/// Flat sides of a cutting tool, as (outward direction, limit).
pub type Tool = Vec<(V3, f64)>;

impl Shape {
    pub fn cuboid(low: V3, high: V3) -> Shape {
        let far = 1e6;
        let mut s = Shape::huge(far);
        for (n, l) in cuboid(low, high) {
            s = s.split(n, l, false).0.expect("a box needs a size");
        }
        s
    }

    fn huge(r: f64) -> Shape {
        let mut faces = vec![];
        for axis in 0..3 {
            for way in [1.0, -1.0] {
                let n = V3::axis(axis) * way;
                let (a, b) = (V3::axis((axis + 1) % 3) * r, V3::axis((axis + 2) % 3) * (r * way));
                let c = n * r;
                faces.push(Face { normal: n, limit: r, corners: vec![c - a - b, c + a - b, c + a + b, c - a + b], raw: false });
            }
        }
        Shape { faces }
    }

    /// The solid enclosed by these sides, if there is any.
    pub fn from_sides(sides: &Tool) -> Option<Shape> {
        sides.iter().try_fold(Shape::huge(1e4), |s, (n, l)| s.split(*n, *l, false).0)
    }

    /// Divides along a plane into the part below and the part above.
    pub fn split(&self, normal: V3, limit: f64, raw: bool) -> (Option<Shape>, Option<Shape>) {
        let (mut below, mut above) = (false, false);
        for p in self.points() {
            let d = normal.dot(p) - limit;
            below |= d < -ON;
            above |= d > ON;
        }
        if !above {
            return (Some(self.clone()), None);
        }
        if !below {
            return (None, Some(self.clone()));
        }
        let (mut low, mut high, mut rim) = (vec![], vec![], vec![]);
        for f in &self.faces {
            let (mut a, mut b) = (vec![], vec![]);
            for i in 0..f.corners.len() {
                let (p, q) = (f.corners[i], f.corners[(i + 1) % f.corners.len()]);
                let (dp, dq) = (normal.dot(p) - limit, normal.dot(q) - limit);
                if dp <= ON {
                    a.push(p);
                }
                if dp >= -ON {
                    b.push(p);
                }
                if dp.abs() <= ON {
                    rim.push(p);
                }
                if (dp < -ON && dq > ON) || (dp > ON && dq < -ON) {
                    // Always worked out from the low side, so both faces along
                    // an edge get exactly the same point.
                    let (u, v, du, dv) = if dp < 0.0 { (p, q, dp, dq) } else { (q, p, dq, dp) };
                    let m = u + (v - u) * (du / (du - dv));
                    a.push(m);
                    b.push(m);
                    rim.push(m);
                }
            }
            for (list, into) in [(a, &mut low), (b, &mut high)] {
                if list.len() > 2 && area(&list) > 1e-10 {
                    into.push(Face { corners: list, ..*f });
                }
            }
        }
        let cap = around(rim, normal);
        if cap.len() > 2 {
            let mut back = cap.clone();
            back.reverse();
            low.push(Face { normal, limit, corners: cap, raw });
            high.push(Face { normal: -normal, limit: -limit, corners: back, raw });
        }
        let real = |f: Vec<Face>| (f.len() > 3).then_some(Shape { faces: f });
        (real(low), real(high))
    }

    /// What is left after taking the tool away: None when the tool misses.
    pub fn minus(&self, tool: &Tool) -> Option<Vec<Shape>> {
        // Quick look: a side that has the whole shape outside means a miss.
        for (n, l) in tool {
            if self.points().all(|p| n.dot(p) - l >= -ON) {
                return None;
            }
        }
        let (mut left, mut inside) = (vec![], self.clone());
        for (n, l) in tool {
            let (below, above) = inside.split(*n, *l, true);
            left.extend(above);
            inside = below?;
        }
        (inside.volume() > 1e-9).then_some(left)
    }

    pub fn points(&self) -> impl Iterator<Item = V3> + '_ {
        self.faces.iter().flat_map(|f| f.corners.iter().copied())
    }

    /// Every corner once.
    pub fn corners(&self) -> Vec<V3> {
        let mut all: Vec<V3> = vec![];
        for p in self.points() {
            if !all.iter().any(|q| (*q - p).dot(*q - p) < 1e-10) {
                all.push(p);
            }
        }
        all
    }

    pub fn bounds(&self) -> (V3, V3) {
        let far = v3(1e9, 1e9, 1e9);
        self.points().fold((far, -far), |(l, h), p| (l.min(p), h.max(p)))
    }

    pub fn volume(&self) -> f64 {
        self.measure().0
    }

    /// Volume, middle, and turning weight around the middle for one kg per cubic metre.
    pub fn measure(&self) -> (f64, V3, M3) {
        let o = self.faces[0].corners[0];
        let (mut volume, mut sum) = (0.0, ZERO);
        let mut squares = [[0.0; 3]; 3];
        for f in &self.faces {
            for i in 1..f.corners.len() - 1 {
                let (a, b, c) = (f.corners[0] - o, f.corners[i] - o, f.corners[i + 1] - o);
                let v = a.dot(b.cross(c)) / 6.0;
                volume += v;
                let s = a + b + c;
                sum += s * (v / 4.0);
                let (a, b, c, s) = (a.array(), b.array(), c.array(), s.array());
                for m in 0..3 {
                    for n in 0..3 {
                        squares[m][n] += v / 20.0 * (a[m] * a[n] + b[m] * b[n] + c[m] * c[n] + s[m] * s[n]);
                    }
                }
            }
        }
        if volume < 1e-15 {
            return (0.0, o, M3::NONE);
        }
        let r = sum * (1.0 / volume);
        let ra = r.array();
        for m in 0..3 {
            for n in 0..3 {
                squares[m][n] -= volume * ra[m] * ra[n];
            }
        }
        let all = squares[0][0] + squares[1][1] + squares[2][2];
        let row = |m: usize| V3::axis(m) * all - V3::from_array(squares[m]);
        (volume, o + r, M3([row(0), row(1), row(2)]))
    }

    /// Nearest point of the outside to p, or None when p is inside.
    pub fn nearest(&self, p: V3) -> Option<V3> {
        let mut best: Option<(f64, V3)> = None;
        for f in &self.faces {
            let d = f.normal.dot(p) - f.limit;
            if d <= 0.0 {
                continue;
            }
            let mut q = p - f.normal * d;
            let n = f.corners.len();
            let outside = (0..n).any(|i| {
                let (a, b) = (f.corners[i], f.corners[(i + 1) % n]);
                f.normal.cross(b - a).dot(q - a) < 0.0
            });
            if outside {
                let mut near = (f64::MAX, q);
                for i in 0..n {
                    let (a, b) = (f.corners[i], f.corners[(i + 1) % n]);
                    let e = b - a;
                    let on = a + e * ((q - a).dot(e) / e.dot(e).max(1e-18)).clamp(0.0, 1.0);
                    let far = (on - q).dot(on - q);
                    if far < near.0 {
                        near = (far, on);
                    }
                }
                q = near.1;
            }
            let far = (q - p).dot(q - p);
            if best.map_or(true, |b| far < b.0) {
                best = Some((far, q));
            }
        }
        best.map(|b| b.1)
    }
}

fn area(p: &[V3]) -> f64 {
    let mut n = ZERO;
    for i in 1..p.len() - 1 {
        n += (p[i] - p[0]).cross(p[i + 1] - p[0]);
    }
    n.length() / 2.0
}

/// Puts the points of a flat convex face in order, and drops doubles.
fn around(points: Vec<V3>, normal: V3) -> Vec<V3> {
    let mut list: Vec<V3> = vec![];
    for p in points {
        if !list.iter().any(|q| (*q - p).dot(*q - p) < 1e-14) {
            list.push(p);
        }
    }
    if list.len() < 3 {
        return vec![];
    }
    let middle = list.iter().fold(ZERO, |s, p| s + *p) * (1.0 / list.len() as f64);
    let side = (list[0] - middle).unit();
    let up = normal.cross(side);
    let mut keyed: Vec<(f64, V3)> = list.into_iter().map(|p| {
        // Rises with the angle, without needing one.
        let (x, y) = ((p - middle).dot(side), (p - middle).dot(up));
        let k = x / (x.abs() + y.abs()).max(1e-12);
        (if y >= 0.0 { 1.0 - k } else { 3.0 + k }, p)
    }).collect();
    keyed.sort_by(|a, b| a.0.total_cmp(&b.0));
    keyed.into_iter().map(|k| k.1).collect()
}

/// The part of two faces that touch each other, when they lie back to back.
pub fn shared(a: &Face, b: &Face) -> Option<Vec<V3>> {
    if a.normal.dot(b.normal) > -0.99999 || (a.limit + b.limit).abs() > 2e-3 {
        return None;
    }
    let mut area_left = a.corners.clone();
    let n = b.corners.len();
    for i in 0..n {
        let (p, q) = (b.corners[i], b.corners[(i + 1) % n]);
        let out = (q - p).cross(b.normal);
        let l = out.length();
        if l < 1e-9 {
            continue;
        }
        let (out, limit) = (out * (1.0 / l), out.dot(p) / l);
        let mut next = vec![];
        for i in 0..area_left.len() {
            let (u, v) = (area_left[i], area_left[(i + 1) % area_left.len()]);
            let (du, dv) = (out.dot(u) - limit, out.dot(v) - limit);
            if du <= 0.0 {
                next.push(u);
            }
            if (du < 0.0 && dv > 0.0) || (du > 0.0 && dv < 0.0) {
                next.push(u + (v - u) * (du / (du - dv)));
            }
        }
        area_left = next;
        if area_left.len() < 3 {
            return None;
        }
    }
    Some(area_left)
}

pub fn cuboid(low: V3, high: V3) -> Tool {
    (0..3).flat_map(|n| {
        let a = V3::axis(n);
        [(a, a.dot(high)), (-a, -a.dot(low))]
    }).collect()
}

/// A straight round beam, such as a laser or a drill.
pub fn beam(from: V3, to: V3, radius: f64, sides: usize) -> Tool {
    let way = (to - from).unit();
    let other = if way.y.abs() < 0.9 { v3(0.0, 1.0, 0.0) } else { v3(1.0, 0.0, 0.0) };
    let a = way.cross(other).unit();
    let b = way.cross(a);
    let mut tool = vec![(way, way.dot(to)), (-way, -way.dot(from))];
    for i in 0..sides {
        let (s, c) = sin_cos(2.0 * PI * i as f64 / sides as f64);
        let n = a * c + b * s;
        tool.push((n, n.dot(from) + radius));
    }
    tool
}

/// A tight wrapping around points, with one flat side for each direction.
pub fn wrap(points: &[V3], directions: &[V3]) -> Tool {
    directions.iter().map(|n| {
        let n = n.unit();
        (n, points.iter().fold(f64::MIN, |m, p| m.max(n.dot(*p))))
    }).collect()
}

/// A many-sided ball.
pub fn ball(middle: V3, radius: f64) -> Tool {
    let mut tool = vec![];
    for x in -1..=1 {
        for y in -1..=1 {
            for z in -1..=1 {
                if (x, y, z) != (0, 0, 0) {
                    let n = v3(x as f64, y as f64, z as f64).unit();
                    tool.push((n, n.dot(middle) + radius));
                }
            }
        }
    }
    tool
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall() -> Shape {
        Shape::cuboid(ZERO, v3(2.0, 2.0, 0.2))
    }

    fn total(list: &[Shape]) -> f64 {
        list.iter().map(Shape::volume).sum()
    }

    /// A laser through a wall leaves a clean round hole: exactly the beam's volume is gone.
    #[test]
    fn laser_makes_a_true_hole() {
        let tool = beam(v3(1.0, 1.0, -1.0), v3(1.0, 1.0, 1.0), 0.1, 16);
        let left = wall().minus(&tool).unwrap();
        let hole = 16.0 * 0.01 * (PI / 16.0).tan() * 0.2;
        assert!((wall().volume() - total(&left) - hole).abs() < 1e-9);
        let near = left.iter().flat_map(|s| s.points()).map(|p| (p - v3(1.0, 1.0, p.z)).length()).fold(9.0, f64::min);
        assert!(near > 0.0999, "{near}");
        assert!(left.len() <= 16);
    }

    /// Two hundred overlapping cuts from all sides never lose or gain material by mistake.
    #[test]
    fn many_cuts_stay_exact() {
        let mut list = vec![wall()];
        let mut before = total(&list);
        let mut seed = 7u32;
        let mut random = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as f64 / (1u32 << 24) as f64
        };
        for _ in 0..200 {
            let from = v3(random() * 2.0, random() * 2.0, -0.5);
            let tool = beam(from, v3(random() * 2.0, random() * 2.0, 0.7), 0.02, 6);
            let solid = Shape::from_sides(&tool).unwrap();
            let mut next = vec![];
            for s in list {
                // What a cut takes is what both shapes have in common.
                let both = solid.faces.iter().try_fold(s.clone(), |s, f| s.split(f.normal, f.limit, true).0);
                let both = both.map_or(0.0, |b| b.volume());
                match s.minus(&tool) {
                    Some(left) => {
                        assert!((s.volume() - total(&left) - both).abs() < 1e-7);
                        next.extend(left.into_iter().filter(|s| s.volume() > 1e-9));
                    }
                    None => next.push(s),
                }
            }
            list = next;
            let now = total(&list);
            assert!(now <= before + 1e-9 && now >= 0.0);
            before = now;
        }
        assert!(before < 0.79, "{before}");
    }

    /// Weight, middle and turning weight of a box match the school formulas.
    #[test]
    fn box_matches_school_formulas() {
        let (v, m, t) = Shape::cuboid(v3(1.0, 2.0, 3.0), v3(2.0, 4.0, 6.0)).measure();
        assert!((v - 6.0).abs() < 1e-9 && (m - v3(1.5, 3.0, 4.5)).length() < 1e-9);
        assert!((t.0[0].x - 6.0 * (4.0 + 9.0) / 12.0).abs() < 1e-6, "{t:?}");
        assert!(t.0[0].y.abs() < 1e-6);
    }
}
