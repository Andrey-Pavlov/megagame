//! Holes that a fast body leaves in solids. Works out which part of a path runs
//! through a solid, and makes the cutting tools for the tunnel and for the
//! crater where a brittle material breaks out. `carve` then does the cutting.

use crate::{carve::{shared, Face, Shape, Tool}, chance::Chance, math::{sin_cos, PI}, space::{side, v3, V3, ZERO}};
use std::sync::Arc;

/// A convex piece of a solid, with the box around it for quick looks. Copies
/// share the same shape, so a solid with hundreds of pieces is quick to copy.
#[derive(Clone, Debug)]
pub struct Piece {
    pub shape: Arc<Shape>,
    pub low: V3,
    pub high: V3,
    /// Cubic metres.
    pub volume: f64,
}

/// Boxes around every few pieces in a row. Pieces that lie next to each other in
/// the list mostly lie next to each other in space too, because a cut puts them
/// where the piece was that they came from. So a look at a solid full of holes
/// only has to go through the few rows near the place it is about.
#[derive(Clone, Debug, Default)]
pub struct Rows(Vec<(V3, V3)>);

const ROW: usize = 12;
/// Fewer pieces than this are quicker to go through one by one.
const WORTH_ROWS: usize = 24;

/// Neighbours next to each other in the list: then the boxes of `Rows` are small, also
/// in something that is full of holes. Goes along a curve that fills space.
pub fn in_rows(pieces: &mut [Piece], low: V3, high: V3) {
    if pieces.len() < 2 * WORTH_ROWS {
        return;
    }
    let size = high - low;
    let cell = (size.x.max(size.y).max(size.z) / 32.0).max(1e-6);
    pieces.sort_by_cached_key(|p| {
        let m = ((p.low + p.high) * 0.5 - low).array().map(|v| (v / cell).clamp(0.0, 31.0) as u32);
        (0..5).fold(0u32, |k, bit| m.iter().enumerate().fold(k, |k, (axis, v)| k | (v >> bit & 1) << (3 * bit + axis as u32)))
    });
}

impl Rows {
    pub fn of(pieces: &[Piece]) -> Rows {
        if pieces.len() < WORTH_ROWS {
            return Rows(vec![]);
        }
        let far = V3 { x: 1e9, y: 1e9, z: 1e9 };
        Rows(pieces.chunks(ROW).map(|c| c.iter().fold((far, -far), |(l, h), p| (l.min(p.low), h.max(p.high)))).collect())
    }

    /// The pieces whose row comes near this box, in the order of the list.
    pub fn near<'a>(&'a self, pieces: &'a [Piece], low: V3, high: V3) -> impl Iterator<Item = &'a Piece> + 'a {
        let few = self.0.is_empty();
        let all = if few { pieces } else { &[] };
        let rows = self.0.iter().enumerate().filter(move |(_, (l, h))| {
            !(l.x > high.x || l.y > high.y || l.z > high.z || h.x < low.x || h.y < low.y || h.z < low.z)
        });
        all.iter().chain(rows.flat_map(move |(n, _)| pieces[n * ROW..((n + 1) * ROW).min(pieces.len())].iter()))
    }

    /// Like `share`, for a solid with many pieces.
    pub fn share(&self, pieces: &[Piece], a: V3, b: V3) -> f64 {
        self.near(pieces, a.min(b), a.max(b)).filter_map(|p| p.within(a, b)).map(|(f, t)| t - f).sum::<f64>().min(1.0)
    }
}

impl Piece {
    pub fn new(shape: Shape) -> Piece {
        let (low, high) = shape.bounds();
        Piece { volume: shape.volume(), shape: Arc::new(shape), low, high }
    }

    /// The shape, to change it. Other copies stay as they are.
    pub fn change(&mut self) -> &mut Shape {
        Arc::make_mut(&mut self.shape)
    }

    /// True when one side of the tool has this whole piece outside.
    fn misses(&self, tool: &Tool) -> bool {
        tool.iter().any(|(n, l)| {
            let least = n.x * if n.x > 0.0 { self.low.x } else { self.high.x }
                + n.y * if n.y > 0.0 { self.low.y } else { self.high.y }
                + n.z * if n.z > 0.0 { self.low.z } else { self.high.z };
            least - l > 1e-9
        })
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
fn minus(shape: &Shape, tool: &Tool) -> Option<(Vec<Shape>, Shape)> {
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
    let inside = inside.unwrap_or_else(|| shape.clone());
    (inside.volume() > 1e-13).then_some((left, inside))
}

/// Where the way from a to b first gets into these pieces: how far along, which
/// way that surface faces, and how deep b lies below it.
pub fn entry<'a>(pieces: impl IntoIterator<Item = &'a Piece>, a: V3, b: V3) -> Option<(f64, V3, f64)> {
    let mut best: Option<(f64, V3, f64)> = None;
    for p in pieces {
        let Some((from, _)) = p.within(a, b) else { continue };
        if best.is_some_and(|b| b.0 <= from) {
            continue;
        }
        // The side it came through, or the nearest one when it started inside.
        let mut through = (f64::MIN, V3::default(), 0.0);
        for f in &p.shape.faces {
            let (da, db) = (f.normal.dot(a) - f.limit, f.normal.dot(b) - f.limit);
            let order = if from > 0.0 { if da > 0.0 { da / (da - db) } else { -1.0 } } else { db };
            if order > through.0 {
                through = (order, f.normal, -db);
            }
        }
        best = Some((from, through.1, through.2.max(0.0)));
    }
    best
}

/// Groups of pieces that hang together, the biggest first. Pieces hang together
/// where flat sides lie against each other; `welded` ones already at an edge.
pub fn islands(pieces: &[Piece], welded: bool) -> Vec<Vec<usize>> {
    const NEAR: f64 = 2e-5;
    let mut group: Vec<usize> = (0..pieces.len()).collect();
    fn root(g: &mut [usize], mut i: usize) -> usize {
        while g[i] != i {
            g[i] = g[g[i]];
            i = g[i];
        }
        i
    }
    let edge = |a: &Piece, b: &Piece| a.shape.points().any(|p| b.shape.faces.iter().all(|f| f.normal.dot(p) <= f.limit + NEAR));
    // In order along the longest side, so that far ones are never compared.
    let far = V3 { x: 1e9, y: 1e9, z: 1e9 };
    let (low, high) = pieces.iter().fold((far, -far), |(l, h), p| (l.min(p.low), h.max(p.high)));
    let size = (high - low).array();
    let axis = (0..3).fold(0, |b, k| if size[k] > size[b] { k } else { b });
    let span: Vec<(f64, f64)> = pieces.iter().map(|p| (p.low.array()[axis], p.high.array()[axis])).collect();
    let mut order: Vec<usize> = (0..pieces.len()).collect();
    order.sort_by(|&a, &b| span[a].0.total_cmp(&span[b].0).then(a.cmp(&b)));
    for (n, &one) in order.iter().enumerate() {
        for &two in order[n + 1..].iter().take_while(|&&t| span[t].0 <= span[one].1 + NEAR) {
            let (i, j) = (one.max(two), one.min(two));
            let (a, b) = (&pieces[i], &pieces[j]);
            let gap = |l: f64, h: f64| l > h + NEAR;
            if gap(a.low.x, b.high.x) || gap(a.low.y, b.high.y) || gap(a.low.z, b.high.z)
                || gap(b.low.x, a.high.x) || gap(b.low.y, a.high.y) || gap(b.low.z, a.high.z)
            {
                continue;
            }
            let (p, q) = (root(&mut group, i), root(&mut group, j));
            if p != q && (contact(a, b, NEAR, 2e-7) > 0.0 || welded && (edge(a, b) || edge(b, a))) {
                group[p.max(q)] = p.min(q);
            }
        }
    }
    let mut all: Vec<Vec<usize>> = vec![];
    let mut place = vec![usize::MAX; pieces.len()];
    for i in 0..pieces.len() {
        let r = root(&mut group, i);
        if place[r] == usize::MAX {
            place[r] = all.len();
            all.push(vec![]);
        }
        all[place[r]].push(i);
    }
    let size = |g: &Vec<usize>| g.iter().map(|&i| pieces[i].volume).sum::<f64>();
    let mut sized: Vec<(f64, Vec<usize>)> = all.into_iter().map(|g| (size(&g), g)).collect();
    sized.sort_by(|a, b| b.0.total_cmp(&a.0));
    sized.into_iter().map(|s| s.1).collect()
}

/// True when everything around this box still hangs together. Then a solid that
/// was one before, and changed only in this box, is still one. Much quicker than
/// `islands` for a solid with many holes. False: it has to be looked at.
pub fn joined_around(pieces: &[Piece], low: V3, high: V3, welded: bool) -> bool {
    let e = V3 { x: 1e-4, y: 1e-4, z: 1e-4 };
    let (low, high) = (low - e, high + e);
    let near: Vec<Piece> = pieces.iter().filter(|p| p.low.x <= high.x && p.low.y <= high.y && p.low.z <= high.z
        && p.high.x >= low.x && p.high.y >= low.y && p.high.z >= low.z).cloned().collect();
    !near.is_empty() && islands(&near, welded).len() == 1
}

/// Takes the smallest bits out of a solid that has been shot to shreds, until no
/// more than `most` are left. Returns the volume that is gone.
pub fn crumble(pieces: &mut Vec<Piece>, most: usize) -> f64 {
    if pieces.len() <= most {
        return 0.0;
    }
    let mut sizes: Vec<f64> = pieces.iter().map(|p| p.volume).collect();
    let over = pieces.len() - most;
    let limit = *sizes.select_nth_unstable_by(over - 1, f64::total_cmp).1;
    let (mut gone, mut left) = (0.0, over);
    pieces.retain(|p| {
        let small = left > 0 && p.volume <= limit;
        left -= small as usize;
        gone += if small { p.volume } else { 0.0 };
        !small
    });
    gone
}

/// How much surface of two pieces lies against each other, in square metres.
/// Less than `least` counts as nothing.
pub fn contact(a: &Piece, b: &Piece, gap: f64, least: f64) -> f64 {
    let mut sum = 0.0;
    for f in &a.shape.faces {
        for g in &b.shape.faces {
            // Measured at the sides themselves: far from the origin, two sides that
            // differ a hair in direction can seem to be in the same place.
            let off = |c: &V3| (f.normal.dot(*c) - f.limit).abs() <= gap + 1e-9;
            if f.normal.dot(g.normal) < -0.9999 && g.corners.iter().any(off) {
                if let Some(c) = shared(f, g) {
                    let m = c.iter().fold(V3::default(), |s, p| s + *p) * (1.0 / c.len() as f64);
                    if (f.normal.dot(m) - f.limit).abs().max((g.normal.dot(m) - g.limit).abs()) > gap + 1e-9 {
                        continue;
                    }
                    let twice = (1..c.len() - 1).fold(V3::default(), |s, i| s + (c[i] - c[0]).cross(c[i + 1] - c[0]));
                    sum += twice.length() * 0.5;
                }
            }
        }
    }
    if sum >= least { sum } else { 0.0 }
}

/// Cuts a tool out of a solid. Returns the volume that is gone, or None if the
/// tool missed it. Loose bits smaller than `dust` cubic metres crumble away.
pub fn cut(pieces: &mut Vec<Piece>, tool: &Tool, dust: f64) -> Option<f64> {
    cut_out(pieces, tool, dust, &mut vec![])
}

/// Like `cut`, and also keeps what was cut out, as solids of their own.
pub fn cut_out(pieces: &mut Vec<Piece>, tool: &Tool, dust: f64, out: &mut Vec<Piece>) -> Option<f64> {
    let (mut gone, mut hit) = (0.0, false);
    let mut next = Vec::with_capacity(pieces.len() + 8);
    for p in pieces.drain(..) {
        if p.misses(tool) {
            next.push(p);
            continue;
        }
        match minus(&p.shape, tool) {
            None => next.push(p),
            Some((rest, core)) => {
                hit = true;
                out.push(Piece::new(core));
                gone += p.volume;
                for s in rest {
                    let s = Piece::new(s);
                    let v = s.volume;
                    gone -= v;
                    if v > dust {
                        next.push(s);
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

/// Puts pieces around this box together again where that makes one convex piece,
/// give or take `slack` metres. A cut that grows bit by bit would otherwise
/// leave a new sliver at every step.
pub fn fuse(pieces: &mut Vec<Piece>, low: V3, high: V3, slack: f64) {
    let near = |p: &Piece, l: V3, h: V3| p.low.x <= h.x && p.low.y <= h.y && p.low.z <= h.z && p.high.x >= l.x && p.high.y >= l.y && p.high.z >= l.z;
    let e = V3 { x: 1e-5, y: 1e-5, z: 1e-5 };
    let mut i = 0;
    while i < pieces.len() {
        if near(&pieces[i], low - e, high + e) {
            let (l, h) = (pieces[i].low - e, pieces[i].high + e);
            let found = (0..pieces.len()).filter(|&j| j != i && near(&pieces[j], l, h)).find_map(|j| Some((j, one(&pieces[i], &pieces[j], slack)?)));
            if let Some((j, p)) = found {
                pieces[i.min(j)] = p;
                pieces.remove(i.max(j));
                i = i.min(j);
                continue;
            }
        }
        i += 1;
    }
}

/// These two as one convex piece, if they share a whole side and that fits.
fn one(a: &Piece, b: &Piece, slack: f64) -> Option<Piece> {
    let seam = a.shape.faces.iter().enumerate().find_map(|(i, f)| {
        let j = b.shape.faces.iter().position(|g| f.normal.dot(g.normal) < -0.999_999 && (f.limit + g.limit).abs() < 1e-5)?;
        Some((i, j))
    })?;
    let mut sides: Vec<(V3, f64, bool)> = vec![];
    for (from, to, skip) in [(a, b, seam.0), (b, a, seam.1)] {
        for (_, f) in from.shape.faces.iter().enumerate().filter(|(k, _)| *k != skip) {
            let most = to.shape.points().map(|p| f.normal.dot(p)).fold(f.limit, f64::max);
            if most > f.limit + slack {
                return None;
            }
            // The same side of both counts once.
            if !sides.iter().any(|s| s.0.dot(f.normal) > 0.999_999 && (s.1 - most).abs() < slack) {
                sides.push((f.normal, most, f.raw));
            }
        }
    }
    let e = V3 { x: 0.01, y: 0.01, z: 0.01 };
    let mut shape = Shape::cuboid(a.low.min(b.low) - e, a.high.max(b.high) + e);
    for (n, l, raw) in sides {
        shape = shape.split(n, l, raw).0?;
    }
    let (was, now) = (a.volume + b.volume, shape.volume());
    (now > was * 0.98 && now < was * 1.03).then(|| Piece::new(shape))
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
pub fn facing<'a>(pieces: impl IntoIterator<Item = &'a Piece>, at: V3, way: V3) -> V3 {
    let mut best = (f64::MAX, -way);
    for p in pieces.into_iter().filter(|p| p.near(at)) {
        for f in p.shape.faces.iter().filter(|f| f.normal.dot(way) < -1e-3) {
            let d = (f.normal.dot(at) - f.limit).abs();
            if d < best.0 {
                best = (d, f.normal);
            }
        }
    }
    best.1
}

/// A flat sheet around these corners. All sides stand upright on the sheet.
pub fn plate(thick: f64, corners: &[V3]) -> Option<Shape> {
    let n = (corners[1] - corners[0]).cross(corners[2] - corners[0]).unit();
    let middle = corners.iter().fold(ZERO, |s, p| s + *p) * (1.0 / corners.len() as f64);
    let at = n.dot(corners[0]);
    let mut sides = vec![(n, at + thick / 2.0), (-n, -at + thick / 2.0)];
    for i in 0..corners.len() {
        let (a, b) = (corners[i], corners[(i + 1) % corners.len()]);
        let out = (b - a).cross(n).unit();
        let out = if out.dot(middle - a) > 0.0 { -out } else { out };
        sides.push((out, out.dot(a)));
    }
    Shape::from_sides(&sides)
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

/// Slivers that wood loses around a hole: long wedges that run out along the
/// grain, the deepest at the hole. Each one is a tool of its own.
pub fn slivers(mouth: V3, out: V3, grain: V3, deep: f64, long: f64, count: usize, luck: &mut Chance) -> Vec<Tool> {
    let out = out.unit();
    let along = (grain - out * grain.dot(out)).unit();
    let across = out.cross(along);
    (0..count * 2).map(|i| {
        let to = if i % 2 == 0 { along } else { -along };
        let beside = across * (deep * 1.6 * (i as f64 / 2.0 - 0.5 * count as f64 + luck.next()));
        let (l, d) = (long * (0.35 + 0.65 * luck.next()), deep * (0.4 + 0.6 * luck.next()));
        let wide = deep * (0.35 + 0.5 * luck.next());
        let at = mouth + beside;
        // Narrower and shallower the further it runs.
        let slope = |n: V3, size: f64| {
            let v = n * (1.0 / size) + to * (1.0 / l);
            let k = 1.0 / v.length();
            (v * k, (v.dot(at) + 1.0) * k)
        };
        vec![slope(-out, d), slope(across, wide), slope(-across, wide), (out, out.dot(at) + 0.004), (-to, -to.dot(at) + 0.002)]
    }).collect()
}

/// How deep a brittle surface breaks out when something pushes on it from
/// behind: the force has to tear a cone of material loose.
pub fn breakout_depth(force: f64, tension: f64) -> f64 {
    (force / (PI * std::f64::consts::SQRT_2 * tension)).sqrt()
}

/// A hit on thin metal: what hit it, and how.
pub struct Punch {
    pub at: V3,
    pub way: V3,
    /// Which way the surface faces that was hit.
    pub facing: V3,
    pub along: V3,
    pub wide: f64,
    pub narrow: f64,
    pub thick: f64,
    /// How far the metal around it is pulled in.
    pub dent: f64,
    /// How deep that is, as a share of `dent`.
    pub deep: f64,
    /// The paint comes off around it.
    pub bare: bool,
    /// It went through. Otherwise it only leaves a dent.
    pub open: bool,
}

/// Dents a thin sheet around a hit, and folds the torn edge out like petals.
/// False when there is not enough flat sheet around: then a plain hole must do.
pub fn punch(pieces: &mut Vec<Piece>, p: &Punch) -> bool {
    const SIDES: usize = 8;
    let n = -p.facing;
    let c = p.at + n * (p.thick * 0.5);
    let u = (p.along - n * p.along.dot(n)).unit();
    let u = if u.length() > 0.5 { u } else { side(n) };
    let v = n.cross(u);
    // Slanted hits tear a longer opening along the way.
    let ring = |a: f64, b: f64, deep: f64| -> Vec<V3> {
        (0..SIDES).map(|i| {
            let (s, k) = sin_cos(2.0 * PI * (i as f64 + 0.5) / SIDES as f64);
            c + u * (a * k) + v * (b * s) + n * deep
        }).collect()
    };
    let outer = ring(p.wide + p.dent, p.narrow + p.dent, 0.0);
    let more = p.thick * 0.3;
    let solid = |q: V3| pieces.iter().any(|w| w.holds(q + n * more) || w.holds(q)) && pieces.iter().any(|w| w.holds(q - n * more));
    if !outer.iter().chain(&ring(p.wide, p.narrow, 0.0)).all(|q| solid(*q)) {
        return false;
    }
    let mut tool = vec![(n, n.dot(c) + 0.004), (-n, -n.dot(c) + 0.004)];
    for i in 0..SIDES {
        let (a, b) = (outer[i], outer[(i + 1) % SIDES]);
        let out = (b - a).cross(n).unit();
        let out = if out.dot(a - c) < 0.0 { -out } else { out };
        tool.push((out, out.dot(a)));
    }
    if cut(pieces, &tool, DUST).is_none() {
        return false;
    }
    let deep = p.dent * p.deep;
    let inner = ring(p.wide, p.narrow, deep);
    let mut add = |corners: &[V3], bare: bool| {
        if let Some(mut s) = plate(p.thick, corners) {
            s.faces.iter_mut().for_each(|f| f.raw = bare);
            pieces.push(Piece::new(s));
        }
    };
    let lean = (p.way - n * p.way.dot(n)) * 0.6;
    for i in 0..SIDES {
        let k = (i + 1) % SIDES;
        // Two flat halves, because a slanted ring segment is not flat.
        add(&[outer[i], outer[k], inner[k]], false);
        // Paint flakes off in points around the hole.
        add(&[outer[i], inner[k], inner[i]], p.bare);
        if p.open {
            // A petal, bent along with whatever went through.
            let (a, b) = (inner[i], inner[k]);
            let middle = (a + b) * 0.5;
            let away = (middle - c - n * deep).unit();
            let long = p.narrow * if i % 2 == 0 { 1.25 } else { 0.85 };
            add(&[a, b, middle + (n + lean + away * 0.45).unit() * long], true);
        }
    }
    if !p.open {
        let mut floor = inner.clone();
        floor.dedup();
        add(&floor, p.bare);
    }
    true
}

/// Cracks in a thin brittle pane: they run out from the hit, and short ones
/// join them up, so that the pieces near the hole come loose.
pub fn crack_star(pieces: &mut Vec<Piece>, at: V3, facing: V3, count: usize, size: f64, luck: &mut Chance) {
    const GAP: f64 = 0.0003;
    let (u, v) = (side(facing), facing.cross(side(facing)));
    let turn = luck.next();
    let ways: Vec<V3> = (0..count).map(|i| {
        let (s, c) = sin_cos(2.0 * PI * (i as f64 + turn + 0.7 * luck.next()) / count as f64);
        u * c + v * s
    }).collect();
    let mut line = |a: V3, b: V3| {
        let way = (b - a).unit();
        let across = facing.cross(way);
        let tool = vec![(way, way.dot(b)), (-way, -way.dot(a)), (facing, facing.dot(at) + 0.02), (-facing, -facing.dot(at) + 0.02),
            (across, across.dot(a) + GAP), (-across, -across.dot(a) + GAP)];
        cut(pieces, &tool, DUST);
    };
    let long: Vec<f64> = ways.iter().map(|_| size * (2.0 + 7.0 * luck.next() * luck.next())).collect();
    for (w, l) in ways.iter().zip(&long) {
        line(at, at + *w * *l);
    }
    for (ring, chance) in [(0.55, 1.0), (1.25, 0.75), (2.4, 0.35)] {
        let r: Vec<f64> = ways.iter().map(|_| size * ring * (0.8 + 0.4 * luck.next())).collect();
        for i in 0..count {
            let k = (i + 1) % count;
            if luck.next() < chance && r[i] < long[i] && r[k] < long[k] {
                let (a, b) = (at + ways[i] * r[i], at + ways[k] * r[k]);
                let more = (b - a).unit() * 0.0006;
                line(a - more, b + more);
            }
        }
    }
}

/// One crack right through a block.
pub fn crack_through(pieces: &mut Vec<Piece>, at: V3, across: V3) {
    let l = across.dot(at);
    cut(pieces, &vec![(across, l + 0.0003), (-across, -l + 0.0003)], DUST);
}

/// Breaks a pane or block into about this many flat-sided bits.
pub fn shards(pieces: Vec<Piece>, facing: V3, count: usize, luck: &mut Chance) -> Vec<Piece> {
    let mut all: Vec<(f64, Piece)> = pieces.into_iter().map(|p| (p.shape.volume(), p)).collect();
    let (u, v) = (side(facing), facing.cross(side(facing)));
    for _ in 0..count * 2 {
        if all.len() >= count {
            break;
        }
        let i = (0..all.len()).fold(0, |b, i| if all[i].0 > all[b].0 { i } else { b });
        let p = &all[i].1;
        // Across its longer side, a little askew.
        let d = p.high - p.low;
        let (lu, lv) = (d.dot(v3(u.x.abs(), u.y.abs(), u.z.abs())), d.dot(v3(v.x.abs(), v.y.abs(), v.z.abs())));
        let (main, less) = if lu > lv { (u, v) } else { (v, u) };
        let n = (main + less * ((luck.next() - 0.5) * 1.1)).unit();
        let m = p.shape.measure().1 + main * (d.dot(main).abs() * 0.2 * (luck.next() - 0.5));
        if let (Some(a), Some(b)) = p.shape.split(n, n.dot(m), true) {
            all.swap_remove(i);
            all.push((a.volume(), Piece::new(a)));
            all.push((b.volume(), Piece::new(b)));
        }
    }
    all.into_iter().map(|a| a.1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brick() -> Vec<Piece> {
        vec![Piece::new(Shape::cuboid(v3(0.0, 0.0, 0.0), v3(0.25, 0.065, 0.12)))]
    }

    /// A sliver is longest along the grain and gets shallower towards its tip.
    #[test]
    fn wood_loses_long_slivers() {
        let mut b = vec![Piece::new(Shape::cuboid(v3(0.0, 0.0, 0.0), v3(0.05, 1.0, 0.03)))];
        let mut bits = vec![];
        for t in slivers(v3(0.025, 0.5, 0.03), v3(0.0, 0.0, 1.0), v3(0.0, 1.0, 0.0), 0.006, 0.12, 2, &mut Chance::new(3)) {
            cut_out(&mut b, &t, DUST, &mut bits);
        }
        assert!(bits.len() >= 4);
        // Later ones overlap earlier ones, so only the first is whole.
        for s in &bits[..1] {
            let d = s.high - s.low;
            assert!(d.y > 2.0 * d.x && d.y > 3.0 * d.z, "{d:?}");
        }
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

    /// A wall with sixty holes is looked at only where it matters, with the same answers
    /// as when everything is looked at; the smallest bits can crumble away.
    #[test]
    fn a_solid_full_of_holes_is_quick_and_the_same() {
        let mut luck = Chance::new(5);
        let mut quick = 0;
        let mut b = vec![Piece::new(Shape::cuboid(v3(0.0, 0.0, 0.0), v3(2.0, 1.0, 0.2)))];
        for _ in 0..60 {
            let p = v3(0.05 + 1.9 * luck.next(), 0.05 + 0.9 * luck.next(), -0.02);
            let q = p + v3(0.02, 0.01, 0.24);
            let mut core = vec![];
            cut_out(&mut b, &tunnel(p, q, 0.004, 0.004, v3(0.0, 1.0, 0.0), 6), DUST, &mut core);
            let (l, h) = core.iter().fold((core[0].low, core[0].high), |(l, h), p| (l.min(p.low), h.max(p.high)));
            // Whoever looks only around the hole and says "still one" must be right.
            let one = joined_around(&b, l, h, false);
            quick += usize::from(one);
            assert!(!one || islands(&b, false).len() == 1);
            let rows = Rows::of(&b);
            for _ in 0..10 {
                let (x, y) = (v3(2.0 * luck.next(), luck.next(), 0.3), v3(2.0 * luck.next(), luck.next(), -0.1));
                assert_eq!(rows.share(&b, x, y), share(&b, x, y));
            }
        }
        assert!(b.len() > 250 && quick > 40, "{} {quick}", b.len());
        // A slot right through makes two of it, and that is noticed.
        cut(&mut b, &vec![(v3(1.0, 0.0, 0.0), 1.01), (v3(-1.0, 0.0, 0.0), -1.0)], DUST);
        assert!(!joined_around(&b, v3(1.0, 0.0, 0.0), v3(1.01, 1.0, 0.2), false));
        let (n, before) = (b.len(), b.iter().map(|p| p.volume).sum::<f64>());
        let gone = crumble(&mut b, n * 4 / 5);
        assert!(b.len() == n * 4 / 5 && gone < before * 0.01, "{gone} of {before}");
    }

    /// A crater is wide at the surface and closed at its point.
    #[test]
    fn craters_open_outwards() {
        let mut b = brick();
        cut(&mut b, &crater(v3(0.12, 0.03, 0.12), v3(0.0, 0.0, 1.0), 0.02, 0.02, 7, &mut Chance::new(1)), DUST);
        let open = |z: f64, x: f64| !b.iter().any(|p| p.holds(v3(0.12 + x, 0.03, z)));
        assert!(open(0.119, 0.008) && !open(0.104, 0.008) && !open(0.09, 0.0));
    }

    /// A bullet through thin metal leaves an opening with bent petals behind it, and
    /// one that is stopped leaves a closed dent. Both stay one connected sheet.
    #[test]
    fn thin_metal_dents_and_tears() {
        for open in [true, false] {
            let mut b = vec![Piece::new(Shape::cuboid(v3(-0.5, -0.5, 0.0), v3(0.5, 0.5, 0.0008)))];
            let p = Punch { at: ZERO, way: v3(0.0, 0.1, 1.0).unit(), facing: v3(0.0, 0.0, -1.0), along: v3(1.0, 0.0, 0.0), deep: if open { 0.4 } else { 0.62 }, bare: true,
                wide: 0.005, narrow: 0.004, thick: 0.0008, dent: 0.01, open };
            assert!(punch(&mut b, &p));
            assert_eq!(islands(&b, true).len(), 1);
            assert_eq!(share(&b, v3(0.0, 0.0, -0.05), v3(0.0, 0.0, 0.05)) == 0.0, open);
            assert!(b.iter().any(|p| p.high.z > 0.004));
        }
    }

    /// Cracks in a pane free the pieces around the hole, but not the pane itself.
    #[test]
    fn panes_crack_in_a_star() {
        let mut b = vec![Piece::new(Shape::cuboid(v3(-0.3, -0.5, 0.0), v3(0.3, 0.5, 0.004)))];
        cut(&mut b, &tunnel(v3(0.0, 0.0, -0.01), v3(0.0, 0.0, 0.01), 0.005, 0.005, v3(1.0, 0.0, 0.0), 8), DUST);
        crack_star(&mut b, ZERO, v3(0.0, 0.0, 1.0), 9, 0.05, &mut Chance::new(4));
        let i = islands(&b, false);
        let size = |g: &Vec<usize>| g.iter().map(|&k| b[k].shape.volume()).sum::<f64>();
        assert!(i.len() > 5 && b.len() < 200, "{} {}", i.len(), b.len());
        assert!(size(&i[0]) > 0.9 * 0.6 * 0.004, "{}", size(&i[0]));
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
