//! Holes that a fast body leaves in solids. Works out which part of a path runs
//! through a solid, and makes the cutting tools for the tunnel and for the
//! crater where a brittle material breaks out. `carve` then does the cutting.

use crate::{carve::{Face, Shape, Tool}, chance::Chance, math::{sin_cos, PI}, space::{side, V3}};

/// A convex piece of a solid, with the box around it for quick looks.
#[derive(Clone, Debug)]
pub struct Piece {
    pub shape: Shape,
    pub low: V3,
    pub high: V3,
}

impl Piece {
    pub fn new(shape: Shape) -> Piece {
        let (low, high) = shape.bounds();
        Piece { shape, low, high }
    }

    /// Where the straight line from a to b is inside, as shares of the way.
    pub fn within(&self, a: V3, b: V3) -> Option<(f64, f64)> {
        let (l, h) = (a.min(b), a.max(b));
        if l.x > self.high.x || l.y > self.high.y || l.z > self.high.z
            || h.x < self.low.x || h.y < self.low.y || h.z < self.low.z
        {
            return None;
        }
        let (mut from, mut to) = (0.0f64, 1.0f64);
        for f in &self.shape.faces {
            let (da, db) = (f.normal.dot(a) - f.limit, f.normal.dot(b) - f.limit);
            if da > 0.0 && db > 0.0 {
                return None;
            }
            if da > 0.0 {
                from = from.max(da / (da - db));
            } else if db > 0.0 {
                to = to.min(da / (da - db));
            }
        }
        (from < to).then_some((from, to))
    }

    fn near(&self, p: V3) -> bool {
        const EDGE: f64 = 0.002;
        p.x >= self.low.x - EDGE && p.y >= self.low.y - EDGE && p.z >= self.low.z - EDGE
            && p.x <= self.high.x + EDGE && p.y <= self.high.y + EDGE && p.z <= self.high.z + EDGE
    }

    pub fn holds(&self, p: V3) -> bool {
        p.x >= self.low.x && p.y >= self.low.y && p.z >= self.low.z
            && p.x <= self.high.x && p.y <= self.high.y && p.z <= self.high.z
            && self.shape.faces.iter().all(|f| f.normal.dot(p) <= f.limit)
    }
}

/// Smaller than a grain of sand.
pub const DUST: f64 = 1e-11;

/// Which share of the way from a to b runs through these pieces.
pub fn share(pieces: &[Piece], a: V3, b: V3) -> f64 {
    pieces.iter().filter_map(|p| p.within(a, b)).map(|(f, t)| t - f).sum::<f64>().min(1.0)
}

/// Like `Shape::minus`, but always cuts along the side of the tool that leaves
/// most outside. Small tools in much-damaged solids then leave far fewer pieces.
fn minus(shape: &Shape, tool: &Tool) -> Option<Vec<Shape>> {
    const ON: f64 = 1e-7;
    let (mut left, mut inside) = (vec![], None::<Shape>);
    loop {
        let now = inside.as_ref().unwrap_or(shape);
        let mut best = (ON, None);
        for (n, l) in tool {
            let (mut most, mut least) = (f64::MIN, f64::MAX);
            for p in now.points() {
                let d = n.dot(p) - l;
                most = most.max(d);
                least = least.min(d);
            }
            if least >= -ON {
                return None;
            }
            if most > best.0 {
                best = (most, Some((*n, *l)));
            }
        }
        let Some((n, l)) = best.1 else { break };
        let (below, above) = now.split(n, l, true);
        // Numbers too close to call: take the piece as it is.
        if above.is_none() {
            break;
        }
        left.extend(above);
        inside = Some(below?);
    }
    (inside.as_ref().unwrap_or(shape).volume() > 1e-13).then_some(left)
}

/// Cuts a tool out of a solid. Returns the volume that is gone, or None if the
/// tool missed it. Loose bits smaller than `dust` cubic metres crumble away.
pub fn cut(pieces: &mut Vec<Piece>, tool: &Tool, dust: f64) -> Option<f64> {
    let (mut gone, mut hit) = (0.0, false);
    let mut next = Vec::with_capacity(pieces.len() + 8);
    for p in pieces.drain(..) {
        match minus(&p.shape, tool) {
            None => next.push(p),
            Some(rest) => {
                hit = true;
                gone += p.shape.volume();
                for s in rest {
                    let v = s.volume();
                    gone -= v;
                    if v > dust {
                        next.push(Piece::new(s));
                    } else {
                        gone += v;
                    }
                }
            }
        }
    }
    *pieces = next;
    hit.then_some(gone.max(0.0))
}

/// Is this side of a piece really on the outside, or does another piece touch it?
pub fn exposed(pieces: &[Piece], face: &Face) -> bool {
    let c = &face.corners;
    (1..c.len() - 1).any(|i| {
        let middle = (c[0] + c[i] + c[i + 1]) * (1.0 / 3.0) + face.normal * 2e-6;
        !pieces.iter().any(|p| p.holds(middle))
    })
}

/// Which way the surface faces where something that goes this `way` enters.
pub fn facing(pieces: &[Piece], at: V3, way: V3) -> V3 {
    let mut best = (f64::MAX, -way);
    for p in pieces.iter().filter(|p| p.near(at)) {
        for f in p.shape.faces.iter().filter(|f| f.normal.dot(way) < -0.05) {
            let d = (f.normal.dot(at) - f.limit).abs();
            if d < best.0 {
                best = (d, f.normal);
            }
        }
    }
    best.1
}

/// A tunnel that is `wide` one way and `narrow` the other (half sizes).
pub fn tunnel(from: V3, to: V3, wide: f64, narrow: f64, along: V3, sides: usize) -> Tool {
    let way = (to - from).unit();
    let a = (along - way * along.dot(way)).unit();
    let a = if a.length() > 0.5 { a } else { side(way) };
    let b = way.cross(a);
    let mut tool = vec![(way, way.dot(to)), (-way, -way.dot(from))];
    for i in 0..sides {
        let (s, c) = sin_cos(2.0 * PI * i as f64 / sides as f64);
        let n = a * c + b * s;
        tool.push((n, n.dot(from) + (wide * wide * c * c + narrow * narrow * s * s).sqrt()));
    }
    tool
}

/// A rough cone that opens towards `way`: `deep` below `mouth` it is a point,
/// at the mouth it has about this radius.
pub fn crater(mouth: V3, way: V3, deep: f64, radius: f64, sides: usize, luck: &mut Chance) -> Tool {
    let way = way.unit();
    let (a, b) = (side(way), way.cross(side(way)));
    // Goes on past the surface, so that slanted surfaces are opened too.
    let mut tool = vec![(way, way.dot(mouth) + deep), (-way, -way.dot(mouth) + deep * 0.9)];
    let turn = luck.next();
    for i in 0..sides {
        let (s, c) = sin_cos(2.0 * PI * (i as f64 + turn) / sides as f64);
        let r = radius * (0.7 + 0.6 * luck.next());
        let l = (deep * deep + r * r).sqrt();
        let n = (a * c + b * s) * (deep / l) - way * (r / l);
        tool.push((n, n.dot(mouth - way * deep)));
    }
    tool
}

/// How deep a brittle surface breaks out when something pushes on it from
/// behind: the force has to tear a cone of material loose.
pub fn breakout_depth(force: f64, tension: f64) -> f64 {
    (force / (PI * std::f64::consts::SQRT_2 * tension)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space::v3;

    fn brick() -> Vec<Piece> {
        vec![Piece::new(Shape::cuboid(v3(0.0, 0.0, 0.0), v3(0.25, 0.065, 0.12)))]
    }

    /// After a hole is cut, a second body can fly through it untouched, but not
    /// beside it.
    #[test]
    fn a_hole_is_a_real_opening() {
        let mut b = brick();
        let (from, to) = (v3(0.12, 0.03, -0.01), v3(0.12, 0.03, 0.13));
        assert!((share(&b, from, to) - 0.12 / 0.14).abs() < 1e-9);
        let gone = cut(&mut b, &tunnel(from, to, 0.005, 0.004, v3(1.0, 0.0, 0.0), 8), DUST).unwrap();
        assert!((gone - PI * 0.005 * 0.004 * 0.12).abs() < 0.1 * gone, "{gone}");
        assert_eq!(share(&b, from, to), 0.0);
        let aside = v3(0.02, 0.0, 0.0);
        assert!(share(&b, from + aside, to + aside) > 0.8);
    }

    /// A crater is wide at the surface and closed at its point.
    #[test]
    fn craters_open_outwards() {
        let mut b = brick();
        cut(&mut b, &crater(v3(0.12, 0.03, 0.12), v3(0.0, 0.0, 1.0), 0.02, 0.02, 7, &mut Chance::new(1)), DUST);
        let open = |z: f64, x: f64| !b.iter().any(|p| p.holds(v3(0.12 + x, 0.03, z)));
        assert!(open(0.119, 0.008) && !open(0.104, 0.008) && !open(0.09, 0.0));
    }

    /// Fifteen slanted holes in one brick keep the sums right, and the number of
    /// pieces stays bearable.
    #[test]
    fn many_holes_in_one_brick() {
        let (mut b, mut luck, mut gone) = (brick(), Chance::new(3), 0.0);
        for _ in 0..15 {
            let p = v3(luck.next() * 0.25, luck.next() * 0.065, -0.01);
            let q = v3(luck.next() * 0.25, luck.next() * 0.065, 0.13);
            gone += cut(&mut b, &tunnel(p, q, 0.006, 0.004, v3(0.0, 1.0, 0.0), 8), DUST).unwrap_or(0.0);
        }
        let left: f64 = b.iter().map(|p| p.shape.volume()).sum();
        assert!((left + gone - 0.25 * 0.065 * 0.12).abs() < 1e-7, "{left} {gone}");
        assert!(b.len() < 1200, "{}", b.len());
    }
}
