//! Wood and everything else with a grain: it bends, and when it bends too far
//! it breaks into long, jagged ends and loose splinters instead of in a
//! straight line. Works on convex pieces, like `pierce`.

use crate::{chance::Chance, pierce::Piece, space::{side, V3}};

/// The long way of a part and its flat side, taken from its pieces.
#[derive(Clone, Copy, Debug)]
pub struct Grain {
    pub along: V3,
    pub flat: V3,
}

impl Grain {
    /// The grain runs along the longest edge; the flat side is the biggest one.
    pub fn of(pieces: &[Piece]) -> Grain {
        let (mut along, mut flat) = ((0.0, V3::axis(0)), (0.0, V3::axis(1)));
        for f in pieces.iter().flat_map(|p| &p.shape.faces) {
            for i in 0..f.corners.len() {
                let e = f.corners[(i + 1) % f.corners.len()] - f.corners[i];
                if e.dot(e) > along.0 * 1.0001 {
                    along = (e.dot(e), e.unit());
                }
            }
        }
        for f in pieces.iter().flat_map(|p| &p.shape.faces) {
            let size = (1..f.corners.len() - 1).fold(V3::default(), |s, i| s + (f.corners[i] - f.corners[0]).cross(f.corners[i + 1] - f.corners[0])).length();
            if size > flat.0 * 1.0001 && f.normal.dot(along.1).abs() < 0.2 {
                flat = (size, f.normal);
            }
        }
        let n = flat.1 - along.1 * flat.1.dot(along.1);
        Grain { along: along.1, flat: if n.length() > 0.1 { n.unit() } else { side(along.1) } }
    }
}

/// From where to where these pieces go in one direction.
pub fn extent(pieces: &[Piece], way: V3) -> (f64, f64) {
    pieces.iter().flat_map(|p| p.shape.points()).fold((f64::MAX, f64::MIN), |(l, h), p| (l.min(way.dot(p)), h.max(way.dot(p))))
}

/// A beam or board between two supports.
#[derive(Clone, Copy, Debug)]
pub struct Beam {
    /// Free length, and its size with and across the bending, in metres.
    pub span: f64,
    pub thick: f64,
    pub wide: f64,
    pub density: f64,
    /// Pascal, and the stretch at which its fibres tear.
    pub stiff: f64,
    pub tears: f64,
}

impl Beam {
    /// Newton per metre at the middle.
    pub fn spring(&self) -> f64 {
        4.0 * self.stiff * self.wide * (self.thick / self.span).powi(3)
    }
    /// The part of its weight that moves along when it bends.
    pub fn moving(&self) -> f64 {
        0.45 * self.span * self.thick * self.wide * self.density
    }
    /// It breaks when it is bent further than this, in metres.
    pub fn most(&self) -> f64 {
        self.tears * self.span * self.span / (6.0 * self.thick)
    }
    /// How far a push in newton seconds bends it.
    pub fn bends(&self, push: f64) -> f64 {
        push / (self.moving() * self.spring()).sqrt()
    }
}

/// Bends pieces sideways by `by`, most of all at `peak`, and not at all from
/// `from` and `to` on (all measured along the grain). `free`: the end on that
/// side of the peak swings along instead of standing still.
pub fn bend(pieces: &[Piece], along: V3, (from, peak, to): (f64, f64, f64), by: V3, free: (bool, bool)) -> Vec<Piece> {
    const PARTS: usize = 3;
    let by = by - along * by.dot(along);
    let soft = |s: f64| s * s * (3.0 - 2.0 * s);
    let mut nodes: Vec<(f64, f64)> = vec![(-1e6, free.0 as u8 as f64)];
    for i in 0..=PARTS {
        let s = i as f64 / PARTS as f64;
        nodes.push((from + (peak - from) * s, if free.0 { 1.0 } else { soft(s) }));
    }
    for i in 1..=PARTS {
        let s = i as f64 / PARTS as f64;
        nodes.push((peak + (to - peak) * s, if free.1 { 1.0 } else { soft(1.0 - s) }));
    }
    nodes.push((1e6, free.1 as u8 as f64));
    let mut out = vec![];
    for p in pieces {
        let mut rest = Some((*p.shape).clone());
        for w in nodes.windows(2) {
            let Some(now) = rest.take() else { break };
            let (mine, more) = now.split(along, w[1].0, false);
            rest = more;
            let Some(mut mine) = mine else { continue };
            if w[1].0 - w[0].0 < 1e-6 {
                continue;
            }
            // Straight within one part, so flat sides stay flat.
            let k = (w[1].1 - w[0].1) / (w[1].0 - w[0].0);
            for f in &mut mine.faces {
                f.corners.iter_mut().for_each(|c| *c += by * (w[0].1 + k * (along.dot(*c) - w[0].0)));
                f.normal = (f.normal - along * (k * f.normal.dot(by))).unit();
                f.limit = f.normal.dot(f.corners[0]);
            }
            out.push(Piece::new(mine));
        }
    }
    out
}

/// Breaks pieces across the grain at `at`. The wood parts along its fibres, so
/// every strip breaks at a place of its own, in a long slant. Returns both ends
/// first (either can be empty), then the splinters that come free.
pub fn snap(pieces: Vec<Piece>, grain: Grain, at: V3, luck: &mut Chance) -> Vec<Vec<Piece>> {
    const DUST: f64 = 2e-9;
    let Grain { along, flat } = grain;
    let across = along.cross(flat);
    let c = along.dot(at);
    let (low, high) = extent(&pieces, along);
    let ((u0, u1), (v0, v1)) = (extent(&pieces, across), extent(&pieces, flat));
    let (wide, thick) = (u1 - u0, v1 - v0);
    let long = (2.0 * thick + 0.35 * wide).clamp(0.05, 0.30).min(0.4 * (high - low));
    // Not right at an end: there would be nothing left of it.
    let c = c.clamp(low + long * 0.6, high - long * 0.6);
    let strips = ((wide / 0.035).round() as usize).clamp(2, 8);
    let layers = if thick > 0.045 { 2 } else { 1 };
    let mut parts: Vec<Vec<Piece>> = vec![vec![], vec![]];
    let add = |to: usize, s: Option<crate::carve::Shape>, parts: &mut Vec<Vec<Piece>>| {
        if let Some(s) = s.filter(|s| s.volume() > DUST) {
            parts[to].push(Piece::new(s));
        }
    };
    // The same slanting planes for all pieces, so that they fit together.
    let lean = |luck: &mut Chance, n: V3| (n + along * ((luck.next() - 0.5) * 0.16)).unit();
    let sides: Vec<(V3, f64)> = (1..strips).map(|i| {
        let n = lean(luck, across);
        let u = u0 + wide * (i as f64 + (luck.next() - 0.5) * 0.5) / strips as f64;
        (n, n.dot(along * c + across * u + flat * v0))
    }).collect();
    let decks: Vec<(V3, f64)> = (1..layers).map(|_| {
        let n = lean(luck, flat);
        (n, n.dot(along * c + across * u0 + flat * (v0 + thick * (0.35 + 0.3 * luck.next()))))
    }).collect();
    // Where each strip breaks. Some break twice, and the part between flies off.
    let breaks: Vec<(V3, f64, f64)> = (0..strips * layers).map(|i| {
        let turn = (across * (luck.next() - 0.5) + flat * (luck.next() - 0.5)).unit();
        let n = (along * 0.3 + turn).unit();
        let b = c + long * (luck.next() - 0.5) * 1.1;
        let twice = if luck.next() < 0.45 || i == 1 { long * (0.25 + 0.4 * luck.next()) } else { 0.0 };
        (n, b, twice)
    }).collect();
    let mut loose: Vec<Vec<Piece>> = vec![vec![]; breaks.len()];
    for p in pieces {
        let (a, more) = p.shape.split(along, c - long, false);
        add(0, a, &mut parts);
        let Some(more) = more else { continue };
        let (zone, b) = more.split(along, c + long, false);
        add(1, b, &mut parts);
        let mut rest = zone;
        for i in 0..strips {
            let Some(now) = rest.take() else { break };
            let (mine, more) = match sides.get(i) { Some((n, l)) => now.split(*n, *l, true), None => (Some(now), None) };
            rest = more;
            let mut deep = mine;
            for k in 0..layers {
                let Some(now) = deep.take() else { break };
                let (mine, more) = match decks.get(k) { Some((n, l)) => now.split(*n, *l, true), None => (Some(now), None) };
                deep = more;
                let Some(mine) = mine else { continue };
                let (n, b, twice) = breaks[i * layers + k];
                let middle = across * (u0 + wide * (i as f64 + 0.5) / strips as f64) + flat * (v0 + thick * (k as f64 + 0.5) / layers as f64);
                let (a, more) = mine.split(n, n.dot(middle + along * b), true);
                add(0, a, &mut parts);
                let Some(more) = more else { continue };
                if twice > 0.0 {
                    let (free, b) = more.split(n, n.dot(middle + along * (b + twice)), true);
                    add(i * layers + k, free, &mut loose);
                    add(1, b, &mut parts);
                } else {
                    add(1, Some(more), &mut parts);
                }
            }
        }
    }
    parts.extend(loose.into_iter().filter(|l| !l.is_empty()));
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{carve::Shape, pierce::islands, space::v3};

    fn plank() -> Vec<Piece> {
        vec![Piece::new(Shape::cuboid(v3(0.0, 0.0, 0.0), v3(2.0, 0.03, 0.15)))]
    }
    fn volume(p: &[Piece]) -> f64 {
        p.iter().map(|p| p.shape.volume()).sum()
    }

    /// A broken plank has two jagged ends that reach past each other and some
    /// loose splinters; no wood is lost, and each end is still one piece.
    #[test]
    fn a_plank_breaks_into_jagged_ends() {
        let whole = plank();
        let g = Grain::of(&whole);
        assert!(g.along.x.abs() > 0.99 && g.flat.y.abs() > 0.99);
        let parts = snap(whole.clone(), g, v3(1.1, 0.0, 0.0), &mut Chance::new(3));
        let sum: f64 = parts.iter().map(|p| volume(p)).sum();
        assert!((sum - volume(&whole)).abs() < 1e-6, "{sum}");
        assert!(parts.len() > 2);
        let (a, b) = (extent(&parts[0], v3(1.0, 0.0, 0.0)), extent(&parts[1], v3(1.0, 0.0, 0.0)));
        let (left, right) = if a.0 < b.0 { (a, b) } else { (b, a) };
        assert!(left.1 > right.0 + 0.05 && left.0 < 0.001 && right.1 > 1.999, "{left:?} {right:?}");
        for p in &parts[..2] {
            let i = islands(p, false);
            assert!(i[0].len() as f64 > p.len() as f64 * 0.7, "{} {}", i[0].len(), p.len());
        }
    }

    /// Bending moves the middle and leaves the ends where they are; nothing gets
    /// bigger or smaller. A plank that is twice as thick breaks sooner, but
    /// needs far more force.
    #[test]
    fn a_plank_bends_between_its_ends() {
        let whole = plank();
        let bent = bend(&whole, v3(1.0, 0.0, 0.0), (0.0, 1.0, 2.0), v3(0.0, -0.08, 0.0), (false, false));
        assert!((volume(&bent) - volume(&whole)).abs() < 1e-6);
        assert!((extent(&bent, v3(0.0, 1.0, 0.0)).0 + 0.08).abs() < 1e-6 && islands(&bent, false).len() == 1);
        assert!(bent.iter().flat_map(|p| p.shape.points()).filter(|p| p.x < 1e-6).all(|p| p.y > -1e-6));
        let b = Beam { span: 2.0, thick: 0.03, wide: 0.15, density: 520.0, stiff: 1e10, tears: 0.012 };
        let thick = Beam { thick: 0.06, ..b };
        assert!(thick.most() < b.most() && thick.spring() * thick.most() > b.spring() * b.most() * 3.0);
    }
}
