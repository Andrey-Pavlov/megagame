//! The sliced car for the screen. The messages are listed in protocol/messages.txt.

use crate::{wire::floats, Scene};
use mechanics::{lattice::Cell, space::{v3, V3, ZERO}};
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
    ticks: Option<f64>,
    said_hello: bool,
    sent_events: usize,
    /// What was last drawn for each box: its version and how far the cut had come.
    drawn: Vec<(u32, bool, V3)>,
    groups: usize,
    wet: bool,
}

fn group(c: &Cell) -> usize {
    if c.block == 0 { c.spot[0] as usize } else { 100 + c.block as usize }
}

/// Big triangles would stay flat while the box around them bends, and things
/// inside would stick out. So they are halved until they are small enough.
fn finer(t: [V3; 3], add: &mut dyn FnMut(V3)) {
    let long = |i: usize| (t[(i + 1) % 3] - t[i]).dot(t[(i + 1) % 3] - t[i]);
    let i = (0..3).max_by(|a, b| long(*a).total_cmp(&long(*b))).unwrap();
    if long(i) < 0.36 * 0.36 {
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
            said_hello: false, sent_events: 0, drawn: vec![], groups: 0, wet: true,
        }
    }

    fn shapes(&mut self, out: &mut String) {
        let car = &self.world.car;
        let mut stale = std::collections::BTreeSet::new();
        self.drawn.resize(car.cells.len(), (u32::MAX, false, ZERO));
        for (c, was) in car.cells.iter().zip(&mut self.drawn) {
            let now = (c.version, c.alive, c.slit.as_ref().map_or(ZERO, |s| s.now));
            if (now.0, now.1) != (was.0, was.1) || (now.2 - was.2).length() > 0.01 {
                *was = now;
                stale.insert(group(c));
            }
        }
        self.groups += stale.len();
        for g in stale {
            for clear in [false, true] {
                let (mut points, mut ways, mut codes) = (vec![], vec![], vec![]);
                for (row, c) in car.cells.iter().enumerate().filter(|(_, c)| c.alive && group(c) == g) {
                    let mut add = |shape: &mechanics::carve::Shape, stuff: u32, bent: bool| {
                        for f in &shape.faces {
                            // Seams between boxes are inside the part, not on it.
                            let seam = (0..3).any(|axis| [0.0, 1.0].iter().any(|at| f.corners.iter().all(|p| (p.array()[axis] - at).abs() < 1e-6)));
                            if seam {
                                continue;
                            }
                            for i in 1..f.corners.len() - 1 {
                                let three = [f.corners[0], f.corners[i + 1], f.corners[i]];
                                // Bent bits face another way than their part did.
                                let way = if bent { (three[2] - three[0]).cross(three[1] - three[0]).unit() } else { f.normal };
                                finer(three, &mut |p| {
                                    points.extend(p.array());
                                    ways.extend(way.array());
                                    codes.extend([row as f64, (stuff * 2 + f.raw as u32) as f64]);
                                });
                            }
                        }
                    };
                    let see_through = |stuff: u32| self.world.stuffs()[stuff as usize].look[3] < 1.0;
                    if c.slit.is_some() || !c.creases.is_empty() {
                        c.shown(self.world.blade.thick, self.world.gives()).iter().filter(|s| see_through(s.0.stuff) == clear).for_each(|s| add(&s.0.shape, s.0.stuff, s.1));
                    } else {
                        c.scraps.iter().filter(|s| see_through(s.stuff) == clear).for_each(|s| add(&s.shape, s.stuff, false));
                    }
                }
                *out += &format!("slice_shape {g} {} {} {} {}\n", clear as u8, floats(points), floats(ways), floats(codes));
            }
        }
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
            let puddles = w.spill.puddles.iter().flat_map(|p| [p.x, p.z, p.radius(), p.stuff as f64]);
            *out += &format!("slice_liquid {} {}\n", floats(drops), floats(puddles));
        }
        self.wet = wet;
        let pieces = w.pieces();
        *out += &format!("slice_pieces {}\n", floats(pieces.iter().flat_map(|(m, p, s)| [*m, p.x, p.y, p.z, s.length()])));
        let at = w.work.at;
        *out += &format!("slice_clock {:.4} {} {} {:.0} {:.0} {:.3} {:.3} {:.3} {:.3}\n",
            w.time(), (w.awake() && !self.waiting) as u8, (self.aiming || w.cutting() && self.times_slower > 1.0) as u8,
            w.work.energy, w.power, at.x, at.y, at.z, w.car.bent());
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
                        *out += &format!("slice_stuff {i} {} {r} {g} {b} {a}\n", s.name.replace(' ', "_"));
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
        self.owed = (self.owed + seconds).min(MOST_SECONDS.max(STEP * self.times_slower.max(AIMING)));
        let cost = |s: &Self| STEP * if s.aiming { AIMING } else if s.world.cutting() { s.times_slower } else { 1.0 };
        let began = std::time::Instant::now();
        while self.world.awake() && self.owed >= cost(self) {
            self.owed -= cost(self);
            self.world.step();
            if self.ticks.is_none() && began.elapsed().as_secs_f64() > 0.03 {
                self.owed = 0.0;
            }
        }
        let part = (self.owed / cost(self)).min(1.0) * STEP;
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
