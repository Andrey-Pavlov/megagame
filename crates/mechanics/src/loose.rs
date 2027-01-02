//! Loose solid objects: they fall, turn, hit things, slide, pile up and come to
//! rest. Made for many small ones among a lot of scenery that stands still.
//! What stands still, and the shapes, come from the game through `Place`.

use crate::{gang::in_order, pierce::{entry, Piece, Rows}, space::{Turn, M3, V3, ZERO}};

pub trait Place {
    /// Everything that stands still near this box.
    fn standing(&self, low: V3, high: V3, out: &mut Vec<u32>);
    /// The pieces of a part, and how far they are shifted.
    fn shape(&self, part: u32) -> (&[Piece], V3);
    /// Helps to find the few pieces of a part that count, when it is full of holes.
    fn rows(&self, _part: u32) -> Option<&Rows> {
        None
    }
    /// Parts of a big body near a box, where it was built. False: look at all.
    fn parts_near(&self, _body: usize, _low: V3, _high: V3, _out: &mut Vec<u32>) -> bool {
        false
    }
    /// How high the ground is here.
    fn floor(&self, _x: f64, _z: f64) -> f64 {
        0.0
    }
    /// The box around a part, where it was built.
    fn around(&self, part: u32) -> (V3, V3);
    /// Another number whenever the shape of this part has changed.
    fn stamp(&self, _part: u32) -> u32 {
        0
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Weight {
    pub mass: f64,
    pub middle: V3,
    /// Turning weight around the middle.
    pub turning: Option<M3>,
}

impl Weight {
    pub fn of(pieces: &[Piece], shift: V3, density: f64) -> Weight {
        Weight::sum(pieces.iter().map(|p| {
            let (v, m, t) = p.shape.measure();
            let row = |r: V3| r * density;
            Weight { mass: v * density, middle: m + shift, turning: Some(M3(t.0.map(row))) }
        }).collect::<Vec<_>>().iter())
    }

    pub fn sum<'a>(all: impl Iterator<Item = &'a Weight> + Clone) -> Weight {
        let mass: f64 = all.clone().map(|w| w.mass).sum();
        if mass <= 0.0 {
            return Weight::default();
        }
        let middle = all.clone().fold(ZERO, |s, w| s + w.middle * w.mass) * (1.0 / mass);
        let turning = all.fold(M3::NONE, |s, w| {
            s.plus(w.turning.unwrap_or(M3::NONE)).plus(M3::turning_weight(w.mass, w.middle - middle))
        });
        Weight { mass, middle, turning: Some(turning) }
    }
}

struct Feeler {
    /// Compared to the middle of the body, as it was built.
    at: V3,
    /// Last place in the world where it was outside everything.
    clear: V3,
}

pub struct Body {
    pub parts: Vec<u32>,
    pub mass: f64,
    /// The middle of the weight, where it was built and where it is now.
    pub middle: V3,
    pub at: V3,
    pub turn: Turn,
    pub table: M3,
    pub speed: V3,
    pub spin: V3,
    pub asleep: bool,
    pub alive: bool,
    /// Never cleared away to save work.
    pub keep: bool,
    /// Moved by something else, such as muscles: it does not fall and nothing
    /// pushes it aside. The pushes it gets are kept here instead.
    pub led: bool,
    pub nudge: V3,
    /// How those pushes would turn it around its middle (newton metre seconds).
    pub twist: V3,
    /// The hardest blow of something that flew or fell against it, in joules. Only what
    /// that thing brought along counts: something heavy that lies still, leans on it or
    /// is walked into does no harm.
    pub knock: f64,
    /// Bodies of the same group (not 0) pass through each other.
    pub group: u32,
    /// Distance from the middle to the furthest point.
    pub reach: f64,
    pub low: V3,
    pub high: V3,
    light: M3,
    feelers: Vec<Feeler>,
    /// The box around them, as it was built.
    built: (V3, V3),
    still: f64,
    /// Scenery it could touch as long as it stays in this box.
    near: Vec<u32>,
    around: (V3, V3),
    seen: bool,
}

/// Something landed: how fast it hit.
#[derive(Clone, Copy, Debug)]
pub struct Thud {
    pub body: usize,
    pub at: V3,
    pub speed: f64,
}

/// A joint that turns freely, like a hip or a link of a chain. Both bodies were
/// built in the same place, so one point is enough.
#[derive(Clone, Copy, Debug)]
pub struct Tie {
    pub a: usize,
    pub b: usize,
    pub at: V3,
    /// How far it can turn away from how it was built, as the cosine.
    pub bend: f64,
    /// A muscle that wants to turn b to here, compared to a, and how strong it is
    /// (newton metres). Zero: the joint only rubs a little.
    pub want: Turn,
    pub strength: f64,
}

#[derive(Default)]
pub struct Loose {
    bunches: Vec<(V3, V3)>,
    /// The living bodies, neighbours next to each other, and how many there were.
    order: Vec<(i32, i32, u32)>,
    bunched: usize,
    pub bodies: Vec<Body>,
    pub thuds: Vec<Thud>,
    pub ties: Vec<Tie>,
    /// Parts of one group hit each other as well, except neighbours on a joint.
    pub selves: bool,
    /// Those neighbours, in order.
    kin: Vec<(u32, u32)>,
    /// Boxes where the scenery changed since the last step.
    fresh: Vec<(V3, V3)>,
}

struct Contact {
    a: usize,
    /// The other body, if it is not scenery.
    b: Option<usize>,
    at: V3,
    normal: V3,
    deep: f64,
    wanted: f64,
    push: f64,
    rub: [f64; 2],
    sides: [V3; 2],
    /// For each of the three directions: how a push there turns a and b, and how
    /// much speed it gives there.
    turns: [(V3, V3, f64); 3],
}

const BOUNCE: f64 = 0.22;
const GRIP: f64 = 0.55;
const SLOP: f64 = 0.0003;
const ROUNDS: usize = 6;
const FASTEST: f64 = 80.0;
const FEW_FEELERS: usize = 8;
const MOST_FEELERS: usize = 20;
/// Two things that are both lighter than this do not feel each other.
const LIGHT: f64 = 0.02;
/// How much of a body goes along with a part that is hit, in weights of that part.
const FOLLOWS: f64 = 1.5;
/// Bodies with more parts than this are searched through the game's own index.
pub const BIG: usize = 64;
/// Heavier things (kg) are not caught by bumps this high (m): those crumble.
const HEAVY: f64 = 150.0;
const EDGE: f64 = 0.012;
const AIR: f64 = 1.2;
const MOST_FEELERS_BIG: usize = 90;

/// Points far apart from each other, the outermost first.
fn spread(mut from: Vec<V3>, most: usize) -> Vec<V3> {
    let mut far: Vec<f64> = from.iter().map(|p| p.length()).collect();
    let mut out: Vec<V3> = vec![];
    while out.len() < most && !from.is_empty() {
        let i = (0..far.len()).fold(0, |b, i| if far[i] > far[b] { i } else { b });
        if !out.is_empty() && far[i] < 0.003 {
            break;
        }
        let p = from.swap_remove(i);
        far.swap_remove(i);
        for (q, f) in from.iter().zip(&mut far) {
            let d = (*q - p).length();
            *f = if out.is_empty() { d } else { f.min(d) };
        }
        out.push(p);
    }
    out
}

/// What one body found around it.
struct Touch {
    around: Option<(V3, V3, Vec<u32>)>,
    clear: Vec<V3>,
    contacts: Vec<Contact>,
}

/// Which bodies are near a place, so that nobody has to look at all of them.
struct Map {
    /// Square of ground and body, in order.
    small: Vec<(i32, i32, u32)>,
    /// Bodies too big for that.
    big: Vec<u32>,
}

impl Map {
    const SQUARE: f64 = 1.0;

    /// Every body is listed once, by its lowest corner.
    fn of(bodies: &[Body]) -> Map {
        let mut m = Map { small: vec![], big: vec![] };
        for (i, b) in bodies.iter().enumerate().filter(|(_, b)| b.alive) {
            if (b.high.x - b.low.x).max(b.high.z - b.low.z) > Self::SQUARE {
                m.big.push(i as u32);
            } else {
                m.small.push(((b.low.x / Self::SQUARE).floor() as i32, (b.low.z / Self::SQUARE).floor() as i32, i as u32));
            }
        }
        m.small.sort_unstable();
        m
    }

    fn around(&self, low: V3, high: V3) -> Vec<usize> {
        let square = |v: f64| (v / Self::SQUARE).floor() as i32;
        let mut all: Vec<usize> = self.big.iter().map(|&i| i as usize).collect();
        // One square more to the left: things reach into the next one.
        for x in square(low.x) - 1..=square(high.x) {
            let from = self.small.partition_point(|s| (s.0, s.1) < (x, square(low.z) - 1));
            all.extend(self.small[from..].iter().take_while(|s| (s.0, s.1) <= (x, square(high.z))).map(|s| s.2 as usize));
        }
        all.sort_unstable();
        all
    }
}

impl Body {
    pub fn new(parts: Vec<u32>, w: Weight, place: &impl Place) -> Body {
        let (mut points, mut reach) = (vec![], 0.0f64);
        for &p in &parts {
            let (pieces, shift) = place.shape(p);
            for f in pieces.iter().flat_map(|p| &p.shape.faces) {
                for i in 0..f.corners.len() {
                    let (a, b) = (f.corners[i] + shift - w.middle, f.corners[(i + 1) % f.corners.len()] + shift - w.middle);
                    reach = reach.max(a.length());
                    points.push(a);
                    // Long edges need feelers in between.
                    let n = ((b - a).length() / 0.4) as usize;
                    points.extend((1..=n).map(|k| a + (b - a) * (k as f64 / (n + 1) as f64)));
                }
            }
        }
        // One point per small cell is enough to start from: the outermost one.
        const HALF: usize = 7;
        const WIDE: usize = 2 * HALF + 1;
        let cell = (reach / 6.0).max(0.002);
        let place_of = |p: V3| p.array().map(|v| ((v / cell).round() as i32 + HALF as i32) as usize);
        let mut seen: Vec<(usize, V3)> = if points.len() > 1500 {
            let mut all: Vec<Option<(f64, V3)>> = vec![None; WIDE * WIDE * WIDE];
            for p in points {
                let [x, y, z] = place_of(p);
                let (far, spot) = (p.dot(p), &mut all[(x * WIDE + y) * WIDE + z]);
                if spot.map_or(true, |s| far > s.0) {
                    *spot = Some((far, p));
                }
            }
            all.into_iter().enumerate().filter_map(|(i, p)| p.map(|p| (i, p.1))).collect()
        } else {
            points.into_iter().map(|p| {
                let [x, y, z] = place_of(p);
                ((x * WIDE + y) * WIDE + z, p)
            }).collect()
        };
        seen.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.length().total_cmp(&a.1.length())));
        seen.dedup_by_key(|s| s.0);
        let most = if reach > 0.6 { MOST_FEELERS_BIG } else if reach < 0.05 { FEW_FEELERS } else { MOST_FEELERS };
        let feelers: Vec<Feeler> = spread(seen.into_iter().map(|s| s.1).collect(), most).into_iter().map(|p| {
            let p = p - p.unit() * 0.001f64.min(p.length() * 0.2);
            Feeler { at: p, clear: w.middle + p }
        }).collect();
        let far = crate::space::v3(1e9, 1e9, 1e9);
        let built = feelers.iter().fold((far, -far), |(l, h), f: &Feeler| (l.min(f.at), h.max(f.at)));
        let r = crate::space::v3(reach, reach, reach);
        Body {
            parts, mass: w.mass, middle: w.middle, at: w.middle, turn: Turn::NONE, table: M3::ONE,
            speed: ZERO, spin: ZERO, asleep: false, alive: true, keep: false, led: false, nudge: ZERO, twist: ZERO, knock: 0.0, group: 0, reach,
            low: w.middle - r, high: w.middle + r,
            light: w.turning.unwrap_or(M3::ONE).undo(), feelers, built, still: 0.0,
            near: vec![], around: (ZERO, ZERO), seen: false,
        }
    }

    /// A body that comes off another one goes on where that one was.
    pub fn like(mut self, o: &Body) -> Body {
        self.turn = o.turn;
        self.table = o.table;
        self.at = o.to_world(self.middle);
        self.speed = o.speed_at(self.at);
        self.spin = o.spin;
        for f in &mut self.feelers {
            f.clear = self.at + self.table.of(f.at);
        }
        self.box_up();
        self
    }

    /// Starts it somewhere else, moving.
    pub fn put(&mut self, at: V3, speed: V3, spin: V3) {
        (self.at, self.speed, self.spin) = (at, speed, spin);
        for f in &mut self.feelers {
            f.clear = at + self.table.of(f.at);
        }
        self.box_up();
    }

    pub fn to_world(&self, built: V3) -> V3 {
        self.at + self.table.of(built - self.middle)
    }
    pub fn to_built(&self, world: V3) -> V3 {
        self.table.flipped().of(world - self.at) + self.middle
    }
    pub fn way_to_built(&self, way: V3) -> V3 {
        self.table.flipped().of(way)
    }
    pub fn speed_at(&self, world: V3) -> V3 {
        self.speed + self.spin.cross(world - self.at)
    }

    fn yields(&self) -> M3 {
        self.table.times(self.light).times(self.table.flipped())
    }

    /// A short push at a point, in newton seconds.
    pub fn push(&mut self, at: V3, push: V3) {
        if self.led {
            self.nudge += push;
            self.twist += (at - self.at).cross(push);
            return;
        }
        self.speed += push * (1.0 / self.mass);
        self.spin += self.yields().of((at - self.at).cross(push));
        self.wake();
    }

    /// How heavy it is for something that meets it at this point, from this side: a
    /// corner of a long beam gives way more easily than its middle.
    pub fn heft(&self, at: V3, way: V3) -> f64 {
        let arm = (at - self.at).cross(way);
        1.0 / (1.0 / self.mass + self.yields().of(arm).dot(arm))
    }

    /// Something else touches this led body. `mass` is all of it, `heft` what counts at
    /// this point, and `comes` how fast it came by itself (m/s, 0 for what only lies there).
    pub fn feel(&mut self, at: V3, push: V3, mass: f64, heft: f64, comes: f64) {
        // It gives way, with what hangs on it: so a piece of a house does not hand over
        // more than that can take.
        let own = FOLLOWS * self.mass;
        self.push(at, push * (own / (own + mass)));
        if comes > 0.0 {
            self.knock = self.knock.max(0.5 * heft * own / (heft + own) * comes * comes);
        }
    }

    /// Puts it exactly here. Its speed is only noted, for when it is let go.
    pub fn lead(&mut self, at: V3, turn: Turn, dt: f64) {
        self.speed = (at - self.at) * (1.0 / dt);
        (self.at, self.turn, self.table) = (at, turn, turn.table());
        // Nothing here pushes a led body, so a box around its own box is good enough.
        let (l, h) = self.built;
        let (m, e) = ((l + h) * 0.5, (h - l) * 0.5);
        let M3([x, y, z]) = self.table;
        let wide = |r: V3| r.x.abs() * e.x + r.y.abs() * e.y + r.z.abs() * e.z + 0.004;
        let (m, e) = (at + self.table.of(m), crate::space::v3(wide(x), wide(y), wide(z)));
        (self.low, self.high) = (m - e, m + e);
    }

    /// Lets go of something that was led.
    pub fn release(&mut self) {
        self.led = false;
        for f in &mut self.feelers {
            f.clear = self.at + self.table.of(f.at * 0.2);
        }
        self.wake();
    }

    pub fn wake(&mut self) {
        self.asleep = self.led;
        self.still = 0.0;
    }

    /// How easily it turns, as it was built (the inverse of its turning weight).
    pub fn lightness(&self) -> M3 {
        self.light
    }

    /// Where another way of working out the movement has brought it.
    pub fn moved(&mut self, at: V3, turn: Turn, speed: V3, spin: V3, asleep: bool) {
        (self.at, self.turn, self.table) = (at, turn, turn.table());
        (self.speed, self.spin, self.asleep, self.still) = (speed, spin, asleep, 0.0);
        for f in &mut self.feelers {
            f.clear = self.at + self.table.of(f.at);
        }
        self.box_up();
    }

    fn box_up(&mut self) {
        let far = crate::space::v3(1e9, 1e9, 1e9);
        let (mut l, mut h) = (far, -far);
        for f in &self.feelers {
            let p = self.at + self.table.of(f.at);
            l = l.min(p);
            h = h.max(p);
        }
        let e = crate::space::v3(0.004, 0.004, 0.004);
        (self.low, self.high) = (l - e, h + e);
    }
}

/// Bodies per box when looking for near ones, and how far they can move before the
/// boxes are drawn again.
const BUNCH: usize = 8;
const MOVED: f64 = 0.25;

fn apart(al: V3, ah: V3, bl: V3, bh: V3) -> bool {
    al.x > bh.x || al.y > bh.y || al.z > bh.z || bl.x > ah.x || bl.y > ah.y || bl.z > ah.z
}

impl Loose {
    pub fn add(&mut self, b: Body) -> usize {
        self.bodies.push(b);
        self.bodies.len() - 1
    }

    /// Something near this box changed, so nothing there can go on sleeping.
    pub fn wake_near(&mut self, low: V3, high: V3) {
        let mut todo = vec![(low, high)];
        while let Some((l, h)) = todo.pop() {
            for b in &mut self.bodies {
                if b.alive && b.asleep && !b.led && !apart(l, h, b.low, b.high) {
                    b.wake();
                    todo.push((b.low, b.high));
                }
            }
        }
    }

    /// Call when something was added to what stands still, or went away there.
    pub fn scenery_changed(&mut self, low: V3, high: V3) {
        self.fresh.push((low, high));
    }

    /// Boxes where the scenery changed since somebody last asked.
    pub fn take_changes(&mut self) -> Vec<(V3, V3)> {
        std::mem::take(&mut self.fresh)
    }

    /// Living bodies whose box touches this one.
    pub fn near(&self, low: V3, high: V3) -> Vec<usize> {
        let mut out = vec![];
        let mut look = |i: usize| {
            let b = &self.bodies[i];
            if b.alive && !apart(low, high, b.low, b.high) {
                out.push(i);
            }
        };
        // Whole bunches at once: the boxes around them are a moment old.
        let e = crate::space::v3(MOVED, MOVED, MOVED);
        for (n, (l, h)) in self.bunches.iter().enumerate() {
            if !apart(low - e, high + e, *l, *h) {
                self.order[n * BUNCH..((n + 1) * BUNCH).min(self.order.len())].iter().for_each(|o| look(o.2 as usize));
            }
        }
        (self.bunched..self.bodies.len()).for_each(look);
        out.sort_unstable();
        out
    }

    /// Call after things moved: draws a box around every few bodies.
    pub fn bunch(&mut self) {
        self.bunched = self.bodies.len();
        self.bunches.clear();
        // By squares of two metres, so that the boxes stay small.
        let square = |v: f64| (v * 0.5).floor() as i32;
        // Most are where they were, so the last order is nearly right already.
        let bodies = &self.bodies;
        self.order.retain_mut(|o| {
            let Some(b) = bodies.get(o.2 as usize).filter(|b| b.alive) else { return false };
            (o.0, o.1) = (square(b.at.x), square(b.at.z));
            true
        });
        if self.order.len() != bodies.iter().filter(|b| b.alive).count() {
            self.order.clear();
            self.order.extend(bodies.iter().enumerate().filter(|(_, b)| b.alive).map(|(i, b)| (square(b.at.x), square(b.at.z), i as u32)));
        }
        self.order.sort_unstable();
        let bodies = &self.bodies;
        self.bunches.extend(self.order.chunks(BUNCH).map(|c| c.iter().map(|o| &bodies[o.2 as usize]).fold(
            (crate::space::v3(9e9, 9e9, 9e9), crate::space::v3(-9e9, -9e9, -9e9)), |(l, h), b| (l.min(b.low), h.max(b.high)))));
    }

    pub fn moving(&self) -> usize {
        self.bodies.iter().filter(|b| b.alive && !b.asleep).count()
    }

    pub fn step(&mut self, place: &(impl Place + Sync), gravity: f64, dt: f64) {
        self.thuds.clear();
        let awake: Vec<usize> = (0..self.bodies.len()).filter(|&i| self.bodies[i].alive && !self.bodies[i].asleep).collect();
        for &i in &awake {
            let b = &mut self.bodies[i];
            b.speed.y -= gravity * dt;
            b.spin = b.spin * (1.0 - 0.4 * dt);
            let v = b.speed.length();
            // Air slows light flat things much more than heavy ones.
            let front = 1.1 * b.reach * b.reach;
            b.speed = b.speed * (1.0 / (1.0 + 0.5 * AIR * front * v / b.mass * dt));
            if v > FASTEST {
                b.speed = b.speed * (FASTEST / v);
            }
            b.at += b.speed * dt;
            b.turn = b.turn.spun(b.spin, dt);
            b.table = b.turn.table();
            b.box_up();
        }
        let mut contacts: Vec<Contact> = vec![];
        let map = Map::of(&self.bodies);
        self.kin.clear();
        if self.selves {
            for (n, t) in self.ties.iter().enumerate() {
                let mut add = |a: usize, b: usize| self.kin.push((a.min(b) as u32, a.max(b) as u32));
                add(t.a, t.b);
                // Two arms on one chest touch it and each other near the joint.
                self.ties[..n].iter().filter(|o| o.a == t.a).for_each(|o| add(o.b, t.b));
            }
            self.kin.sort_unstable();
        }
        // Where the scenery is new, what stood near has to be looked up again.
        for (l, h) in std::mem::take(&mut self.fresh) {
            for &i in &awake {
                let b = &mut self.bodies[i];
                b.seen &= apart(l, h, b.around.0, b.around.1);
            }
        }
        let me = &*self;
        let found = in_order(&awake, 12, |&i| me.touch(i, place, &map));
        for (&i, t) in awake.iter().zip(found) {
            let b = &mut self.bodies[i];
            if let Some((low, high, near)) = t.around {
                (b.around, b.near, b.seen) = ((low, high), near, true);
            }
            for (f, c) in b.feelers.iter_mut().zip(t.clear) {
                f.clear = c;
            }
            contacts.extend(t.contacts);
        }
        for c in &contacts {
            if let Some(b) = c.b {
                if self.bodies[b].asleep && c.wanted > 0.05 {
                    self.bodies[b].wake();
                }
            }
        }
        // Which bodies can move, and how easily they turn.
        let yields: Vec<Option<M3>> = self.bodies.iter()
            .map(|b| (b.alive && !b.asleep).then(|| b.yields())).collect();
        // What muscles hold can't be pushed aside here, but it feels the push.
        let felt: Vec<(usize, usize, f64)> = contacts.iter().enumerate().filter_map(|(n, c)| {
            c.b.filter(|&b| self.bodies[b].led).map(|b| {
                let (a, b_) = (self.bodies[c.a].speed_at(c.at), self.bodies[b].speed_at(c.at));
                (n, b, (-a.dot(c.normal)).min((b_ - a).dot(c.normal)))
            })
        }).collect();
        for c in &mut contacts {
            c.b = c.b.filter(|&b| {
                // Something asleep stands still like scenery.
                yields[b].is_some()
            });
            for (k, n) in [c.normal, c.sides[0], c.sides[1]].into_iter().enumerate() {
                let give = |i: usize| {
                    let (b, r) = (&self.bodies[i], c.at - self.bodies[i].at);
                    let t = yields[i].unwrap_or(M3::NONE).of(r.cross(n));
                    (t, 1.0 / b.mass + t.cross(r).dot(n))
                };
                let (a, b) = (give(c.a), c.b.map_or((ZERO, 0.0), give));
                c.turns[k] = (a.0, b.0, a.1 + b.1);
            }
        }
        let ties = std::mem::take(&mut self.ties);
        let held: Vec<Held> = ties.iter().filter_map(|t| Held::of(&self.bodies, &yields, t, dt)).collect();
        for _ in 0..ROUNDS {
            for c in &mut contacts {
                solve(&mut self.bodies, c);
            }
            for h in &held {
                h.pull(&mut self.bodies);
            }
        }
        self.ties = ties;
        for (n, b, comes) in felt {
            let c = &contacts[n];
            let push = (c.normal * c.push + c.sides[0] * c.rub[0] + c.sides[1] * c.rub[1]) * -1.0;
            let (mass, heft) = (self.bodies[c.a].mass, 1.0 / c.turns[0].2);
            self.bodies[b].feel(c.at, push, mass, heft, comes);
        }
        for c in &contacts {
            if c.wanted > 0.0 {
                self.thuds.push(Thud { body: c.a, at: c.at, speed: c.wanted / BOUNCE });
            }
        }
        // Push overlapping things apart, gently.
        let mut moved = vec![ZERO; self.bodies.len()];
        for c in &contacts {
            let b = c.b;
            let done = (moved[c.a] - b.map_or(ZERO, |b| moved[b])).dot(c.normal);
            let more = (c.deep - SLOP - done).clamp(0.0, 0.05) * 0.6;
            match b {
                Some(b) => {
                    let (ma, mb) = (self.bodies[c.a].mass, self.bodies[b].mass);
                    moved[c.a] += c.normal * (more * mb / (ma + mb));
                    moved[b] -= c.normal * (more * ma / (ma + mb));
                }
                None => moved[c.a] += c.normal * more,
            }
        }
        for &i in &awake {
            let b = &mut self.bodies[i];
            b.at += moved[i];
            let quick = b.speed.length() + b.spin.length() * b.reach;
            b.still = if quick < 0.12 { b.still + dt } else { (b.still - dt).max(0.0) };
            if b.still > 0.35 {
                b.asleep = true;
                b.speed = ZERO;
                b.spin = ZERO;
                b.box_up();
            }
        }
    }

    /// What this body touches. Only looks, so many bodies can do it at once.
    fn touch(&self, i: usize, place: &(impl Place + Sync), map: &Map) -> Touch {
        let me = &self.bodies[i];
        let mut out: Vec<Contact> = vec![];
        let mut around = None;
        let slack = me.speed.length() * 0.01 + 0.002;
        let e = crate::space::v3(slack, slack, slack);
        let (low, high) = (me.low - e, me.high + e);
        let inside = |a: V3, b: V3| low.x >= a.x && low.y >= a.y && low.z >= a.z && high.x <= b.x && high.y <= b.y && high.z <= b.z;
        if !me.seen || !inside(me.around.0, me.around.1) {
            let more = 0.03 + me.speed.length() * 0.012;
            let e = crate::space::v3(more, more, more);
            let mut near = vec![];
            place.standing(low - e, high + e, &mut near);
            around = Some((low - e, high + e, near));
        }
        let near = around.as_ref().map_or(&me.near, |a| &a.2);
        let others: Vec<usize> = map.around(low, high).into_iter().filter(|&j| {
            let o = &self.bodies[j];
            j != i && (o.group == 0 || o.group != me.group || self.selves && !o.led && self.kin.binary_search(&(i.min(j) as u32, i.max(j) as u32)).is_err()) && o.mass.max(me.mass) > LIGHT && !apart(low, high, o.low, o.high)
        }).collect();
        // Rims are low: only near the ground is it worth looking closer.
        let ground = if low.y < 0.0 { 0.0 } else { place.floor(me.at.x, me.at.z).max(0.0) };
        let mut clear = vec![];
        let mut whose = vec![];
        let mut few = vec![];
        let mut some = vec![];
        for f in &me.feelers {
            let to = me.at + me.table.of(f.at);
            let from = f.clear;
            // The ground first.
            let mut best: Option<(V3, f64, Option<usize>)> = (to.y < ground).then(|| (V3::axis(1), place.floor(to.x, to.z) - to.y, None)).filter(|b| b.1 > 0.0);
            let (l, h) = (from.min(to), from.max(to));
            // Many things around: look only at the few close to this feeler.
            let list = if near.len() > 160 {
                few.clear();
                place.standing(l, h, &mut few);
                &few
            } else {
                near
            };
            for &p in list {
                let (bl, bh) = place.around(p);
                if apart(l, h, bl, bh) {
                    continue;
                }
                if let Some((_, n, d)) = enter(place, p, from, to) {
                    if best.map_or(true, |b| d > b.1) {
                        best = Some((n, d, None));
                    }
                }
            }
            for &j in &others {
                let o = &self.bodies[j];
                if best.is_some() || apart(l, h, o.low, o.high) {
                    continue;
                }
                let (a, b) = (o.to_built(from), o.to_built(to));
                let (al, ah) = (a.min(b), a.max(b));
                some.clear();
                let part_list = if o.parts.len() > BIG && place.parts_near(j, al, ah, &mut some) { &some } else { &o.parts };
                for &p in part_list {
                    let (bl, bh) = place.around(p);
                    if apart(al, ah, bl, bh) {
                        continue;
                    }
                    if let Some((_, n, d)) = enter(place, p, a, b) {
                        best = Some((o.table.of(n), d, Some(j)));
                        break;
                    }
                }
            }
            let Some((normal, deep, b)) = best else {
                clear.push(to);
                continue;
            };
            whose.push(clear.len());
            clear.push(to + normal * (deep + 0.0004));
            let speed = me.speed_at(to) - b.map_or(ZERO, |b| self.bodies[b].speed_at(to));
            let closing = -speed.dot(normal);
            let side = crate::space::side(normal);
            out.push(Contact {
                a: i, b, at: to, normal, deep, push: 0.0, rub: [0.0; 2], sides: [side, normal.cross(side)], turns: [(ZERO, ZERO, 0.0); 3],
                wanted: if closing > 0.5 { closing * BOUNCE } else { 0.0 },
            });
        }
        if me.mass > HEAVY && whose.len() > 2 {
            // What stands in the way of its main support only counts once it is
            // more than a crumbling edge.
            let main = out.iter().fold(ZERO, |s, c| s + c.normal).unit();
            let mut k = 0;
            for n in whose {
                if out[k].deep < EDGE && out[k].normal.dot(main) < 0.85 {
                    out.remove(k);
                    clear[n] = me.feelers[n].clear;
                } else {
                    k += 1;
                }
            }
        }
        Touch { around, clear, contacts: out }
    }
}

fn enter(place: &impl Place, part: u32, a: V3, b: V3) -> Option<(f64, V3, f64)> {
    let (pieces, shift) = place.shape(part);
    let (a, b) = (a - shift, b - shift);
    match place.rows(part) {
        Some(r) => entry(r.near(pieces, a.min(b), a.max(b)), a, b),
        None => entry(pieces, a, b),
    }
}

/// A joint, ready to be solved for one step.
struct Held {
    a: usize,
    b: usize,
    /// From the middle of each body to the joint.
    ra: V3,
    rb: V3,
    ya: M3,
    yb: M3,
    give: M3,
    /// Speed that closes the gap between the two.
    close: V3,
    /// Turning back where it is bent too far, and rubbing in the joint.
    back: V3,
    /// What the muscle may still do in this step, and the spin it wants.
    firm: Option<(V3, M3, f64)>,
}

impl Held {
    fn of(bodies: &[Body], yields: &[Option<M3>], t: &Tie, dt: f64) -> Option<Held> {
        let (a, b) = (&bodies[t.a], &bodies[t.b]);
        if !a.alive || !b.alive || yields[t.a].is_none() && yields[t.b].is_none() {
            return None;
        }
        let (pa, pb) = (a.to_world(t.at), b.to_world(t.at));
        let (ra, rb) = (pa - a.at, pb - b.at);
        let (ya, yb) = (yields[t.a].unwrap_or(M3::NONE), yields[t.b].unwrap_or(M3::NONE));
        let mut rows = [ZERO; 3];
        for (k, row) in rows.iter_mut().enumerate() {
            let n = V3::axis(k);
            for (y, r, m, on) in [(ya, ra, a.mass, yields[t.a].is_some()), (yb, rb, b.mass, yields[t.b].is_some())] {
                if on {
                    *row += n * (1.0 / m) + y.of(r.cross(n)).cross(r);
                }
            }
        }
        let gap = pb - pa;
        let close = gap * (0.2 / dt);
        let close = if close.length() > 4.0 { close.unit() * 4.0 } else { close };
        let (ua, ub) = (a.table.of(V3::axis(1)), b.table.of(V3::axis(1)));
        let bent = t.bend - ua.dot(ub);
        let back = if bent > 0.0 { ub.cross(ua).unit() * (bent * 12.0).min(6.0) } else { ZERO };
        let firm = (t.strength > 0.0).then(|| {
            let way = crate::muscle::apart(b.turn, t.want.then(a.turn)) * 11.0;
            (if way.length() > 9.0 { way.unit() * 9.0 } else { way }, ya.plus(yb).undo(), t.strength * dt / ROUNDS as f64)
        });
        Some(Held { a: t.a, b: t.b, ra, rb, ya, yb, give: M3(rows).undo(), close, back, firm })
    }

    fn pull(&self, bodies: &mut [Body]) {
        let (sa, sb) = (bodies[self.a].speed_at(bodies[self.a].at + self.ra), bodies[self.b].speed_at(bodies[self.b].at + self.rb));
        // The table is symmetric, so rows and columns are the same.
        let push = self.give.of(self.close - (sa - sb));
        let spin = bodies[self.b].spin - bodies[self.a].spin;
        // Muscles and skin rub a little; a joint at its end stops altogether.
        let stop = if self.back != ZERO { (self.back - spin) * 0.4 } else { spin * -0.02 };
        for (i, r, y, s) in [(self.a, self.ra, self.ya, 1.0), (self.b, self.rb, self.yb, -1.0)] {
            if y != M3::NONE {
                let b = &mut bodies[i];
                b.speed += push * (s / b.mass);
                b.spin += y.of(r.cross(push)) * s - stop * (s * 0.5);
            }
        }
        if let Some((way, heavy, most)) = self.firm {
            let twist = heavy.of(way - (bodies[self.b].spin - bodies[self.a].spin));
            let twist = if twist.length() > most { twist.unit() * most } else { twist };
            bodies[self.b].spin += self.yb.of(twist);
            bodies[self.a].spin -= self.ya.of(twist);
        }
    }
}

fn solve(bodies: &mut [Body], c: &mut Contact) {
    for k in [0, 1, 2] {
        let n = if k == 0 { c.normal } else { c.sides[k - 1] };
        let speed = bodies[c.a].speed_at(c.at) - c.b.map_or(ZERO, |b| bodies[b].speed_at(c.at));
        let (ta, tb, gives) = c.turns[k];
        let more = (if k == 0 { c.wanted } else { 0.0 } - speed.dot(n)) / gives;
        let most = GRIP * c.push;
        let old = if k == 0 { &mut c.push } else { &mut c.rub[k - 1] };
        let new = if k == 0 { (*old + more).max(0.0) } else { (*old + more).clamp(-most, most) };
        let size = new - *old;
        *old = new;
        let a = &mut bodies[c.a];
        a.speed += n * (size / a.mass);
        a.spin += ta * size;
        if let Some(b) = c.b {
            let b = &mut bodies[b];
            b.speed -= n * (size / b.mass);
            b.spin -= tb * size;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{carve::Shape, space::v3};

    struct Yard(Vec<Vec<Piece>>, usize);

    impl Place for Yard {
        fn standing(&self, _: V3, _: V3, out: &mut Vec<u32>) {
            out.extend(0..self.1 as u32);
        }
        fn shape(&self, part: u32) -> (&[Piece], V3) {
            (&self.0[part as usize], ZERO)
        }
        fn around(&self, part: u32) -> (V3, V3) {
            let p = &self.0[part as usize][0];
            (p.low, p.high)
        }
    }

    fn block(l: V3, h: V3) -> Vec<Piece> {
        vec![Piece::new(Shape::cuboid(l, h))]
    }

    fn fall(yard: &Yard, seconds: f64) -> Loose {
        let mut l = Loose::default();
        for p in yard.1..yard.0.len() {
            let w = Weight::of(&yard.0[p], ZERO, 1800.0);
            l.add(Body::new(vec![p as u32], w, yard));
        }
        for _ in 0..(seconds / 0.004) as usize {
            l.step(yard, 9.81, 0.004);
        }
        l
    }

    /// A brick let go above a table lands on it and lies still, flat, on top.
    #[test]
    fn a_brick_lands_on_a_table() {
        let y = Yard(vec![block(v3(-1.0, 0.7, -1.0), v3(1.0, 0.75, 1.0)), block(v3(0.0, 1.5, 0.0), v3(0.25, 1.565, 0.12))], 1);
        let l = fall(&y, 3.0);
        let b = &l.bodies[0];
        assert!(b.asleep && (b.at.y - 0.7825).abs() < 0.003, "{:?} {:?}", b.at, b.speed);
    }

    /// The same brick over the edge of the table tips off and lies on the ground.
    #[test]
    fn a_brick_over_the_edge_tips_off() {
        let y = Yard(vec![block(v3(-1.0, 0.7, -1.0), v3(0.08, 0.75, 1.0)), block(v3(0.0, 0.80, 0.0), v3(0.25, 0.865, 0.12))], 1);
        let b = &fall(&y, 4.0).bodies[0];
        assert!(b.asleep && b.at.y < 0.13, "{:?}", b.at);
    }

    /// Something heavy that leans on somebody, or that somebody runs into, does no harm.
    /// The same lump falling from three metres is a hard blow, and throws nobody about
    /// faster than it came itself.
    #[test]
    fn only_what_flies_hits_hard() {
        let y = Yard(vec![block(v3(-0.4, 1.0, -0.4), v3(0.4, 1.1, 0.4)), block(v3(-0.25, 0.0, -0.25), v3(0.25, 0.5, 0.25))], 0);
        let meet = |lift: f64, runs: V3| {
            let mut l = Loose::default();
            let mut who = Body::new(vec![0], Weight::of(&y.0[0], ZERO, 500.0), &y);
            (who.led, who.asleep, who.keep, who.group) = (true, true, true, 1);
            l.add(who);
            l.add(Body::new(vec![1], Weight::of(&y.0[1], ZERO, 2300.0), &y));
            l.bodies[1].at.y += lift;
            let (mut blow, mut shove) = (0.0f64, 0.0f64);
            for _ in 0..250 {
                let b = &mut l.bodies[0];
                let (to, turn) = (b.at + runs * 0.004, b.turn);
                b.lead(to, turn, 0.004);
                l.step(&y, 9.81, 0.004);
                let b = &mut l.bodies[0];
                blow = blow.max(std::mem::take(&mut b.knock));
                shove = shove.max(std::mem::replace(&mut b.nudge, ZERO).length() / b.mass);
            }
            (blow, shove)
        };
        let (rests, walked, falls) = (meet(1.101, ZERO), meet(0.45, v3(0.0, -4.0, 0.0)), meet(4.3, ZERO));
        assert!(rests.0 < 5.0 && walked.0 < 15.0, "{rests:?} {walked:?}");
        assert!(falls.0 > 500.0 && falls.1 < 14.0, "{falls:?}");
    }

    /// A falling plate does not slip through a thin metal sheet, and loose
    /// things rest on other loose things.
    #[test]
    fn thin_sheets_hold_and_things_pile_up() {
        let y = Yard(vec![block(v3(-1.0, 0.7, -1.0), v3(1.0, 0.7008, 1.0)),
            block(v3(0.0, 3.0, 0.0), v3(0.4, 3.05, 0.4)), block(v3(0.1, 4.0, 0.1), v3(0.3, 4.05, 0.3))], 1);
        let l = fall(&y, 4.0);
        let (a, b) = (l.bodies[0].at.y, l.bodies[1].at.y);
        assert!((a - 0.7258).abs() < 0.004 && (b - 0.7758).abs() < 0.006, "{a} {b}");
        assert_eq!(l.moving(), 0);
    }

    /// Two rods on a hinge fall together and stay together, whatever happens.
    #[test]
    fn a_joint_holds_two_rods_together() {
        let y = Yard(vec![block(v3(-0.05, 1.0, -0.05), v3(0.05, 1.4, 0.05)), block(v3(-0.05, 1.4, -0.05), v3(0.05, 1.9, 0.05))], 0);
        let mut l = Loose::default();
        for p in 0..2 {
            let mut b = Body::new(vec![p], Weight::of(&y.0[p as usize], ZERO, 1000.0), &y);
            b.group = 1;
            l.add(b);
        }
        l.bodies[1].spin = v3(4.0, 0.0, 1.0);
        let at = v3(0.0, 1.4, 0.0);
        l.ties.push(Tie { a: 0, b: 1, at, bend: -0.5, want: Turn::NONE, strength: 0.0 });
        let mut worst = 0.0f64;
        for _ in 0..1000 {
            l.step(&y, 9.81, 0.004);
            worst = worst.max((l.bodies[0].to_world(at) - l.bodies[1].to_world(at)).length());
        }
        assert!(worst < 0.03 && l.moving() == 0 && l.bodies.iter().all(|b| b.at.y < 0.3), "{worst} {} {:?}", l.moving(), l.bodies[1].at);
    }

    /// A joint with a muscle holds a rod up that would fall over without it, and
    /// parts of one body do not pass through each other.
    #[test]
    fn a_muscle_holds_a_rod_up() {
        let y = Yard(vec![block(v3(-0.25, 0.0, -0.25), v3(0.25, 0.3, 0.25)), block(v3(-0.05, 0.31, -0.05), v3(0.05, 0.9, 0.05)), block(v3(-0.05, 0.92, -0.05), v3(0.05, 1.4, 0.05))], 0);
        let ends = |strength: f64| {
            let mut l = Loose { selves: true, ..Default::default() };
            for p in 0..3 {
                let mut b = Body::new(vec![p], Weight::of(&y.0[p as usize], ZERO, 1000.0), &y);
                b.group = 1;
                l.add(b);
            }
            l.bodies[2].spin = v3(2.5, 0.0, 0.0);
            for _ in 0..500 {
                let tie = |a, b, high| Tie { a, b, at: v3(0.0, high, 0.0), bend: -0.9, want: Turn::NONE, strength };
                l.ties = vec![tie(0, 1, 0.305), tie(1, 2, 0.91)];
                l.step(&y, 9.81, 0.004);
            }
            let free = l.bodies[2].low.y > 0.28 || l.bodies[2].high.z < -0.2 || l.bodies[2].low.z > 0.2;
            (l.bodies[2].at.y, free)
        };
        let (held, fell) = (ends(120.0), ends(0.0));
        assert!(held.0 > 1.1 && fell.0 < 0.8 && fell.1, "{held:?} {fell:?}");
    }

    /// A push off centre moves and turns a body by exactly the school formulas.
    #[test]
    fn pushes_follow_the_school_formulas() {
        let y = Yard(vec![block(v3(0.0, 0.0, 0.0), v3(0.2, 0.2, 0.2))], 0);
        let w = Weight::of(&y.0[0], ZERO, 1000.0);
        let mut b = Body::new(vec![0], w, &y);
        b.push(v3(0.1, 0.2, 0.1), v3(4.0, 0.0, 0.0));
        assert!((b.speed.x - 0.5).abs() < 1e-6);
        // m a² / 6 = 0.0533; 4 N·s at 0.1 m = 0.4.
        assert!((b.spin.z + 0.4 / 0.053_333).abs() < 1e-3, "{:?}", b.spin);
    }

    /// However a led body is turned, the quick box around it holds every point of it.
    #[test]
    fn a_quick_box_holds_everything() {
        let y = Yard(vec![block(v3(0.0, 1.0, 0.0), v3(0.5, 1.1, 0.2))], 0);
        let mut b = Body::new(vec![0], Weight::of(&y.0[0], ZERO, 1000.0), &y);
        b.led = true;
        for k in 0..40 {
            let turn = Turn::about(v3(1.0, k as f64 * 0.1, 0.5), k as f64 * 0.37);
            b.lead(v3(k as f64, 2.0, 0.0), turn, 0.004);
            for f in &b.feelers {
                let p = b.at + b.table.of(f.at);
                assert!(p.x >= b.low.x && p.y >= b.low.y && p.z >= b.low.z && p.x <= b.high.x && p.y <= b.high.y && p.z <= b.high.z, "{k} {p:?}");
            }
            assert!((b.high - b.low).length() < 1.0);
        }
    }

    /// Bodies that come and go never leave the list of neighbours wrong: it always holds
    /// exactly those that exist.
    #[test]
    fn the_order_follows_who_is_there() {
        let y = Yard((0..6).map(|i| block(v3(i as f64 * 2.0, 3.0, 0.0), v3(i as f64 * 2.0 + 0.2, 3.2, 0.2))).collect(), 0);
        let mut l = Loose::default();
        for p in 0..6 {
            l.add(Body::new(vec![p], Weight::of(&y.0[p as usize], ZERO, 800.0), &y));
            l.step(&y, 9.81, 0.004);
            if p == 3 {
                l.bodies[1].alive = false;
            }
            l.bunch();
        }
        let mut there: Vec<u32> = l.order.iter().map(|o| o.2).collect();
        there.sort();
        assert_eq!(there, vec![0, 2, 3, 4, 5]);
    }
}
