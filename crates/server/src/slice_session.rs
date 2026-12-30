//! The sliced car for the screen. The messages are listed in protocol/messages.txt.

use crate::{wire::{floats, ids}, Scene};
use mechanics::{governor::Governor, lattice::Cell, space::{v3, Turn, V3, ZERO}};
use sword::{Content, EventKind, Start, World, STEP};

/// Never catch up more than this. The rest is dropped: slower, not bigger steps.
const MOST_SECONDS: f64 = 0.05;
/// The screen draws the car in groups of boxes, so that a cut only renews a few.
const ROWS: usize = 64;
/// How many times slower everything moves in blade mode.
const AIMING: f64 = 40.0;

pub struct SliceSession {
    pub world: World,
    times_slower: f64,
    paused: bool,
    /// The car waits at its place until it is let go.
    waiting: bool,
    /// Blade mode: time nearly stands still while the player aims.
    aiming: bool,
    owed: f64,
    governor: Governor,
    ticks: Option<f64>,
    said_hello: bool,
    sent_events: usize,
    /// What was last drawn for each box: its version and how far the cut had come.
    drawn: Vec<(u32, bool, V3)>,
    groups: usize,
    wet: bool,
    reports: u32,
    /// Were glass crumbs moving, and how many were there?
    crumbs: bool,
    crumbled: usize,
    puddled: f64,
}

fn group(c: &Cell) -> usize {
    // A cut lengthwise or across then touches few groups.
    if c.block == 0 { c.spot[0] as usize / 2 * 5 + c.spot[2] as usize } else { 100 + c.block as usize }
}

/// Sheets thinner than this are drawn as one surface, metres.
const SHEET: f64 = 0.004;

/// Is this flat shape less than a sheet wide?
fn narrow(p: impl Iterator<Item = V3> + Clone) -> bool {
    let first = p.clone().next().unwrap_or(ZERO);
    let far = |from: V3| p.clone().map(|q| q - from).max_by(|a, b| a.dot(*a).total_cmp(&b.dot(*b))).unwrap_or(ZERO);
    let long = far(first + far(first));
    let way = long.unit();
    let off = |q: V3| (q - first) - way * way.dot(q - first);
    let widest = p.clone().map(off).max_by(|a, b| a.dot(*a).total_cmp(&b.dot(*b))).unwrap_or(ZERO);
    let side = widest.unit();
    let (low, high) = p.map(|q| side.dot(q - first)).fold((0.0f64, 0.0f64), |a, d| (a.0.min(d), a.1.max(d)));
    high - low < SHEET
}

/// Big triangles would stay flat while the box around them bends, and things
/// inside would stick out. So they are halved until they are small enough.
fn finer(t: [V3; 3], add: &mut dyn FnMut(V3)) {
    let long = |i: usize| (t[(i + 1) % 3] - t[i]).dot(t[(i + 1) % 3] - t[i]);
    let i = (0..3).max_by(|a, b| long(*a).total_cmp(&long(*b))).unwrap();
    if long(i) < 0.55 * 0.55 {
        return t.into_iter().for_each(add);
    }
    let (a, b, c) = (t[i], t[(i + 1) % 3], t[(i + 2) % 3]);
    let m = (a + b) * 0.5;
    finer([a, m, c], add);
    finer([m, b, c], add);
}

impl SliceSession {
    pub fn new(content: Content) -> SliceSession {
        SliceSession {
            world: World::new(content), times_slower: 8.0, paused: false, waiting: true, aiming: false, owed: 0.0, ticks: None,
            governor: Governor::new(STEP, 0.7),
            said_hello: false, sent_events: 0, drawn: vec![], groups: 0, wet: true, reports: 0, crumbs: false, crumbled: 0, puddled: -1.0,
        }
    }

    fn shapes(&mut self, out: &mut String) {
        let car = &self.world.car;
        let mut stale = std::collections::BTreeSet::new();
        self.drawn.resize(car.cells.len(), (u32::MAX, false, ZERO));
        for (c, was) in car.cells.iter().zip(&mut self.drawn) {
            let now = (c.version, c.alive, c.slit.as_ref().map_or(ZERO, |s| s.now));
            if (now.0, now.1) != (was.0, was.1) || (now.2 - was.2).length() > 0.08 {
                *was = now;
                stale.insert(group(c));
            }
        }
        self.groups += stale.len();
        for g in stale {
            for clear in [false, true] {
                let (mut points, mut codes, mut corners) = (vec![], vec![], vec![]);
                for (row, c) in car.cells.iter().enumerate().filter(|(_, c)| c.alive && group(c) == g) {
                    let metres = |p: V3| v3(p.x * c.size.x, p.y * c.size.y, p.z * c.size.z);
                    let mut add = |shape: &mechanics::carve::Shape, stuff: u32, part: u32, bent: bool| {
                        let mut thin: Option<V3> = None;
                        for f in &shape.faces {
                            // Seams between boxes are inside the part, not on it.
                            let seam = (0..3).any(|axis| [0.0, 1.0].iter().any(|at| f.corners.iter().all(|p| (p.array()[axis] - at).abs() < 1e-6)));
                            // The narrow sides of sheet metal are finer than the screen shows,
                            // and of its two wide sides one is enough: it is drawn from both ways.
                            if seam || !bent && narrow(f.corners.iter().map(|p| metres(*p))) {
                                continue;
                            }
                            if !bent && thin.is_some_and(|n| n.dot(f.normal) < -0.999) {
                                continue;
                            }
                            if !bent && thin.is_none() {
                                let deep = shape.points().map(|p| f.limit - f.normal.dot(p)).fold(0.0, f64::max) * c.metres(f.normal);
                                if deep < SHEET {
                                    thin = Some(f.normal);
                                }
                            }
                            let code = [row as f64, (stuff * 2 + if clear { self.world.cracked.contains(&part) } else { f.raw } as u32) as f64];
                            let first = points.len() / 3;
                            let mut known: Vec<V3> = vec![];
                            for i in 1..f.corners.len() - 1 {
                                finer([f.corners[0], f.corners[i + 1], f.corners[i]], &mut |p| {
                                    let at = known.iter().position(|q| *q == p).unwrap_or_else(|| {
                                        known.push(p);
                                        points.extend(p.array());
                                        codes.extend(code);
                                        known.len() - 1
                                    });
                                    corners.push((first + at) as u32);
                                });
                            }
                        }
                    };
                    let see_through = |stuff: u32| self.world.stuffs()[stuff as usize].look[3] < 1.0;
                    if c.slit.is_some() || !c.creases.is_empty() {
                        c.shown(self.world.blade.thick, self.world.gives()).iter().filter(|s| see_through(s.0.stuff) == clear).for_each(|s| add(&s.0.shape, s.0.stuff, s.0.part, s.1));
                    } else {
                        c.scraps.iter().filter(|s| see_through(s.stuff) == clear).for_each(|s| add(&s.shape, s.stuff, s.part, false));
                    }
                }
                *out += &format!("slice_shape {g} {} {} {} {}\n", clear as u8, floats(points), floats(codes), ids(corners));
            }
        }
    }

    /// 1 when this PC calculates as fast as it should, less when time is slowed for it.
    fn keeps_up(&self) -> f64 {
        let wanted = if self.aiming { 1.0 / AIMING } else if self.world.cutting() { 1.0 / self.times_slower } else { 1.0 };
        (self.governor.pace() / wanted).min(1.0)
    }

    fn report(&mut self, ahead: f64, out: &mut String) {
        self.shapes(out);
        let car = &self.world.car;
        let ahead = if self.world.asleep { 0.0 } else { ahead };
        let rows = car.cells.len().div_ceil(ROWS) * ROWS;
        let corners = (0..rows).flat_map(|i| {
            let c = car.cells.get(i).filter(|c| c.alive);
            (0..8).flat_map(move |n| {
                let p = c.map_or(ZERO, |c| {
                    let j = &car.frame.joints[c.joints[n] as usize];
                    j.at + j.speed * ahead
                });
                [p.x, p.y, p.z, 1.0]
            })
        });
        *out += &format!("slice_place {rows} {}\n", floats(corners));
        let w = &self.world;
        for e in &w.events[self.sent_events.min(w.events.len())..] {
            let kind = match e.kind {
                EventKind::Touched => "touched",
                EventKind::Divided => "divided",
                EventKind::Glass => "glass",
                EventKind::Cracked => "cracked",
                EventKind::WheelOff => "axle",
                EventKind::Stuck => "stuck",
                EventKind::AllStill => "still",
            };
            *out += &format!("slice_event {kind} {:.3} {:.2} {} {}\n", e.time, e.speed, e.pieces, floats(e.places.iter().flat_map(|p| p.array())));
        }
        self.sent_events = w.events.len();
        let wet = !w.spill.drops.is_empty() || !w.spill.puddles.is_empty();
        if wet || self.wet {
            let drops = w.spill.drops.iter().flat_map(|d| {
                let at = d.at + d.speed * ahead;
                [at.x, at.y, at.z, d.speed.x, d.speed.y, d.speed.z, d.volume.cbrt(), d.stuff as f64]
            });
            *out += &format!("slice_drops {}\n", floats(drops));
            let lies: f64 = w.spill.puddles.iter().map(|p| p.volume).sum();
            // Puddles grow slowly, so they are sent only now and then.
            if lies != self.puddled && (self.reports % 8 == 0 || lies == 0.0 || !w.awake()) {
                self.puddled = lies;
                *out += &format!("slice_puddles {}\n", floats(w.spill.puddles.iter().flat_map(|p| [p.x, p.z, p.radius(), p.stuff as f64])));
            }
        }
        // Every crumb as the first three rows of its place in the world. They are
        // sent as long as they move, and once more when the last lies still.
        let flying = w.crumbs.moving();
        if flying || self.crumbs || w.crumbs.list.len() != self.crumbled {
            let places = w.crumbs.list.iter().enumerate().flat_map(|(i, g)| {
                let turn = Turn::about(v3(0.3, 1.0, 0.2).unit(), i as f64 * 2.4).table();
                let (x, y, z) = (turn.of(V3::axis(0)) * g.size, turn.of(V3::axis(1)) * (g.size * 0.6), turn.of(V3::axis(2)) * g.size);
                let at = if g.still { g.at } else { g.at + g.speed * ahead };
                [x.x, y.x, z.x, at.x, x.y, y.y, z.y, at.y, x.z, y.z, z.z, at.z]
            });
            *out += &format!("slice_crumbs {} {}\n", w.crumbs.list.len(), floats(places));
        }
        (self.crumbs, self.crumbled) = (flying, w.crumbs.list.len());
        self.reports += 1;
        self.wet = wet;
        let pieces = w.pieces();
        *out += &format!("slice_pieces {}\n", floats(pieces.iter().flat_map(|(m, p, s)| [*m, p.x, p.y, p.z, s.length()])));
        let at = w.work.at;
        *out += &format!("slice_clock {:.4} {} {} {:.0} {:.0} {:.3} {:.3} {:.3} {:.3} {:.3}\n",
            w.time(), (w.awake() && !self.waiting) as u8, (self.aiming || w.cutting() && self.times_slower > 1.0) as u8,
            w.work.energy, w.power, at.x, at.y, at.z, w.car.bent(), self.keeps_up());
    }
}

impl Scene for SliceSession {
    fn receive(&mut self, line: &str, out: &mut String) {
        let mut words = line.split_whitespace();
        let name = words.next().unwrap_or("");
        let numbers: Option<Vec<f64>> = words.map(|w| w.parse::<f64>().ok().filter(|v| v.is_finite())).collect();
        match (name, numbers.as_deref()) {
            ("slice_ready", Some(&[speed, angle, offset, lean, lying, height, sharp])) => {
                if !self.said_hello {
                    self.said_hello = true;
                    for (i, s) in self.world.stuffs().iter().enumerate() {
                        let [r, g, b, a] = s.look;
                        let m = self.world.real()[i];
                        let [br, bg, bb] = m.bare;
                        *out += &format!("slice_stuff {i} {} {r} {g} {b} {a} {} {} {} {br} {bg} {bb}\n", s.name.replace(' ', "_"), m.rough, m.shiny as u8, m.metal as u8);
                    }
                }
                self.world.begin(Start { speed, angle, offset, lean, upright: lying == 0.0, height, sharp });
                (self.waiting, self.owed, self.sent_events) = (true, 0.0, 0);
                // Boxes that were cut look different; the others are still right.
                let sound = |c: &Cell, d: &(u32, bool, V3)| (c.version, c.alive, ZERO) == *d;
                let same = self.world.car.cells.len() == self.drawn.len()
                    && self.world.car.cells.iter().zip(&self.drawn).all(|(c, d)| sound(c, d));
                if !same {
                    self.drawn.clear();
                    *out += "slice_clear\n";
                }
                let b = self.world.blade;
                *out += &format!("slice_blade {} {}\n", floats(b.low.array().into_iter().chain(b.high.array())), floats([b.width, b.thick]));
                self.report(0.0, out);
            }
            ("slice_aim", Some(&[on])) => self.aiming = on != 0.0,
            ("slice_slash", Some(&[a, b, c, d, e, f, g, h, i])) if self.said_hello => {
                self.waiting = false;
                self.world.slash(v3(a, b, c), v3(d, e, f), v3(g, h, i));
                self.report(0.0, out);
            }
            ("slice_go", Some(&[])) => self.waiting = false,
            ("pace", Some(&[slower])) => self.times_slower = slower.clamp(1.0, 1000.0),
            ("tick", Some(&[seconds])) => self.ticks = Some(self.ticks.unwrap_or(0.0) + seconds.clamp(0.0, 1.0)),
            ("pause", Some(&[on])) => self.paused = on != 0.0,
            _ => {}
        }
    }

    fn advance(&mut self, seconds: f64, out: &mut String) {
        if !self.said_hello || self.waiting || self.paused || !self.world.awake() {
            return;
        }
        let seconds = match &mut self.ticks {
            Some(t) if *t <= 0.0 => return,
            Some(t) => std::mem::take(t),
            None => seconds,
        };
        let cost = |s: &Self| STEP * if s.aiming { AIMING } else if s.world.cutting() { s.times_slower } else { 1.0 };
        if self.ticks.is_some() {
            // Recording: exactly as much as was asked for, however long it takes.
            self.owed = (self.owed + seconds).min(MOST_SECONDS.max(cost(self)));
            while self.world.awake() && self.owed >= cost(self) {
                self.owed -= cost(self);
                self.world.step();
            }
            return self.report(0.0, out);
        }
        let slower = cost(self);
        let steps = self.governor.steps(seconds, STEP / slower);
        let began = std::time::Instant::now();
        let mut done = 0;
        while done < steps && self.world.awake() {
            self.world.step();
            done += 1;
            // Slow motion starts at once, not a frame later.
            if cost(self) != slower {
                self.governor.drop_rest();
                break;
            }
        }
        self.governor.took(done, began.elapsed().as_secs_f64());
        let part = self.governor.ahead().min(STEP);
        self.report(if self.world.awake() { part } else { 0.0 }, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every line sent while a car is sliced matches the message list, and
    /// only the boxes near the cut are drawn again.
    #[test]
    fn messages_match_the_list() {
        let list = include_str!("../../../protocol/messages.txt");
        let list = list.split("# ---- Sword scene").nth(1).unwrap().split("# ----").next().unwrap();
        let sizes: Vec<Vec<&str>> = list.lines().filter_map(|l| l.strip_prefix("down ")).map(|l| l.split(' ').collect()).collect();
        let content = Content::load(
            include_str!("../../../content/materials.txt"),
            include_str!("../../../content/slicing_car.txt"),
            include_str!("../../../content/slicing.txt"),
            include_str!("../../../content/handbook.txt"),
        );
        let (mut s, mut out) = (SliceSession::new(content.unwrap()), String::new());
        for line in ["nonsense", "slice_ready NaN 0 0 0 0 0 1", "pace 1", "slice_ready 28 0 0 0 0 0.7 0.8", "slice_go"] {
            s.receive(line, &mut out);
        }
        let whole = s.groups;
        while s.world.awake() && s.world.time() < 0.6 {
            s.advance(1.0 / 60.0, &mut out);
        }
        for line in out.lines() {
            let words: Vec<&str> = line.split(' ').collect();
            let size = sizes.iter().find(|w| w[0] == words[0]).expect(words[0]);
            assert_eq!(words.len(), size.len(), "{}", words[0]);
        }
        for size in &sizes {
            assert!(size[0] == "slice_clear" || out.lines().any(|l| l.split(' ').next() == Some(size[0])), "never sent {}", size[0]);
        }
        assert!(s.groups < whole * 8, "{} {whole}", s.groups);
    }
}
