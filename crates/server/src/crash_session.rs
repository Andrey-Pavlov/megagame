//! The crash scene for the screen. The messages are listed in protocol/messages.txt.

use crate::wire::{floats, ids};
use crash::{EventKind, Start, World, STEP};
use mechanics::space::V3;

/// Never catch up more than this at once. The rest is dropped, so a slow PC
/// gets slower motion, not bigger steps.
const MOST_SECONDS: f64 = 0.05;

pub struct CrashSession {
    pub world: World,
    times_slower: f64,
    paused: bool,
    owed: f64,
    /// Time handed out by the screen instead of the clock, for tests and recordings.
    ticks: Option<f64>,
    said_hello: bool,
    sent_events: usize,
    lost_panels: Vec<bool>,
    /// Bodies whose resting place has been sent.
    resting: Vec<bool>,
}

impl CrashSession {
    pub fn new(content: &crash::Content) -> CrashSession {
        CrashSession {
            world: World::new(content), times_slower: 8.0, paused: false, owed: 0.0, ticks: None, said_hello: false,
            sent_events: 0, lost_panels: vec![], resting: vec![],
        }
    }

    pub fn receive(&mut self, line: &str, out: &mut String) {
        let mut words = line.split_whitespace();
        let name = words.next().unwrap_or("");
        let numbers: Option<Vec<f64>> = words.map(|w| w.parse::<f64>().ok().filter(|v| v.is_finite())).collect();
        match (name, numbers.as_deref()) {
            ("crash", Some(&[speed, skid, spin, resistance])) => {
                self.world.begin(Start { speed, skid, spin, resistance });
                if !self.said_hello {
                    self.said_hello = true;
                    self.hello(out);
                }
                self.owed = 0.0;
                self.sent_events = 0;
                self.lost_panels = vec![false; self.world.car.panels.len()];
                self.resting.clear();
                *out += "restart\n";
                self.report(0.0, out);
            }
            ("pace", Some(&[slower])) => self.times_slower = slower.clamp(1.0, 1000.0),
            ("tick", Some(&[seconds])) => {
                self.ticks = Some(self.ticks.unwrap_or(0.0) + seconds.clamp(0.0, 1.0));
            }
            ("pause", Some(&[on])) => self.paused = on != 0.0,
            _ => {}
        }
    }

    /// Everything that stays the same between crashes, sent once.
    fn hello(&mut self, out: &mut String) {
        for (i, s) in self.world.solid.stuffs.iter().enumerate() {
            *out += &format!("stuff {i} {}\n", s.name);
        }
        for i in 0..self.world.solid.pieces.len() {
            self.piece(i as u32, out);
        }
        let car = &self.world.car;
        let fresh = floats(car.frame.joints.iter().flat_map(|j| {
            let [ahead, up, right] = car.directions();
            let r = j.at - car.frame.joints[0].at;
            [r.dot(ahead), r.dot(up), r.dot(right)]
        }));
        let panels = ids(car.panels.iter().flat_map(|p| [p.corners[0], p.corners[1], p.corners[2], p.corners[3], p.glass as u32]));
        let wheels = floats(car.wheels.iter().flat_map(|w| [w.joint as f64, w.radius, w.width]));
        *out += &format!("car_shape {fresh} {panels} {wheels}\n");
        *out += "ready\n";
    }

    fn piece(&self, id: u32, out: &mut String) {
        let p = &self.world.solid.pieces[id as usize];
        let faces = floats(p.shape.faces.iter().flat_map(|f| {
            [f.corners.len() as f64, f.raw as u8 as f64].into_iter().chain(f.corners.iter().flat_map(|c| c.array()))
        }));
        *out += &format!("piece {id} {} {} {faces}\n", p.body, p.stuff);
    }

    pub fn advance(&mut self, seconds: f64, out: &mut String) {
        if !self.said_hello || self.paused || !self.world.awake() {
            return;
        }
        let seconds = match &mut self.ticks {
            Some(t) if *t <= 0.0 => return,
            Some(t) => std::mem::take(t),
            None => seconds,
        };
        self.owed = (self.owed + seconds).min(MOST_SECONDS.max(STEP * self.times_slower));
        let cost = |s: &Self| STEP * if s.world.impact() { s.times_slower } else { 1.0 };
        let limit = std::time::Instant::now();
        while self.world.awake() && self.owed >= cost(self) {
            self.owed -= cost(self);
            self.world.step();
            if self.ticks.is_none() && limit.elapsed().as_secs_f64() > MOST_SECONDS {
                self.owed = 0.0;
            }
        }
        let part = if self.world.awake() { (self.owed / cost(self)).min(1.0) * STEP } else { 0.0 };
        self.report(part, out);
    }

    /// Only what changed. `ahead` slides everything a fraction of a step along
    /// its present course, so slow motion looks smooth.
    fn report(&mut self, ahead: f64, out: &mut String) {
        let solid = &mut self.world.solid;
        let (made, gone) = (std::mem::take(&mut solid.made), std::mem::take(&mut solid.gone));
        let bodies = std::mem::take(&mut solid.new_bodies);
        let solid = &self.world.solid;
        if !gone.is_empty() {
            *out += &format!("gone {}\n", ids(gone));
        }
        for p in made {
            if solid.pieces[p as usize].alive {
                self.piece(p, out);
            }
        }
        for b in bodies.iter().map(|b| &solid.bodies[*b as usize]).filter(|b| b.alive && !b.fixed) {
            let Some(first) = b.pieces.first() else { continue };
            *out += &format!("body {} {}\n", solid.pieces[*first as usize].body, ids(b.pieces.iter().copied()));
        }
        self.resting.resize(solid.bodies.len(), false);
        let mut places = vec![];
        for (i, b) in solid.bodies.iter().enumerate() {
            if !b.alive || (self.resting[i] && (b.asleep || b.fixed)) {
                continue;
            }
            self.resting[i] = b.asleep || b.fixed;
            let (o, t) = b.place(ahead);
            places.extend([i as f64, o.x, o.y, o.z, t.v.x, t.v.y, t.v.z, t.w]);
        }
        if !places.is_empty() {
            *out += &format!("places {}\n", floats(places));
        }
        let car = &self.world.car;
        for (i, p) in car.panels.iter().enumerate() {
            if !self.lost_panels[i] && !car.panel_whole(p) {
                self.lost_panels[i] = true;
                *out += &format!("panel_lost {i}\n");
            }
        }
        let (middle, speed, spin) = car.frame.motion();
        let ahead = if self.world.car_asleep { 0.0 } else { ahead };
        let slide = |p: V3| p + (speed + spin.cross(p - middle)) * ahead;
        *out += &format!(
            "car {} {}\n",
            floats(car.frame.joints.iter().flat_map(|j| slide(j.at).array())),
            floats(self.world.axles.iter().zip(&self.world.wheel_roll).flat_map(|(a, r)| [a.x, a.y, a.z, *r])),
        );
        let w = &self.world;
        for e in &w.events[self.sent_events..] {
            let kind = match e.kind {
                EventKind::CurbHit => "hits_the_curb",
                EventKind::TookOff => "leaves_the_ground",
                EventKind::HouseTouched => "reaches_the_house",
                EventKind::WheelLost => "loses_a_wheel",
                EventKind::FloorFell => "a_big_piece_comes_down",
                EventKind::CarStopped => "the_car_lies_still",
                EventKind::AllStill => "everything_is_still",
            };
            *out += &format!("crash_event {kind} {:.3} {:.2}\n", e.time, e.speed);
        }
        self.sent_events = w.events.len();
        *out += &format!(
            "crash_clock {:.3} {} {} {:.2} {:.2} {:.3} {:.1} {:.3}\n",
            w.time(), w.awake() as u8, (w.impact() && self.times_slower > 1.0) as u8, speed.length(),
            w.turns, w.car.damage(), w.erased, w.standing(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(frame: f64, seconds: f64) -> (CrashSession, String) {
        let c = crash::Content::load(
            include_str!("../../../content/solids.txt"),
            include_str!("../../../content/structures.txt"),
            include_str!("../../../content/vehicles.txt"),
        );
        let (mut s, mut out) = (CrashSession::new(&c.unwrap()), String::new());
        for line in ["nonsense", "crash NaN 0 0 0", "pace 1", "crash 33 1.3 -1 0"] {
            s.receive(line, &mut out);
        }
        while s.world.awake() && s.world.time() < seconds {
            s.advance(frame, &mut out);
        }
        (s, out)
    }

    /// Every line sent in a crash matches the message list, and all pieces on
    /// the screen are exactly those in the simulation.
    #[test]
    fn messages_match_the_list() {
        let list = include_str!("../../../protocol/messages.txt");
        let list = list.split("# The crash scene").nth(1).unwrap().split("# ----").next().unwrap();
        let sizes: Vec<Vec<&str>> = list.lines().filter_map(|l| l.strip_prefix("down ")).map(|l| l.split(' ').collect()).collect();
        let (s, out) = play(1.0 / 60.0, 2.5);
        let mut shown = std::collections::BTreeSet::new();
        for line in out.lines() {
            let words: Vec<&str> = line.split(' ').collect();
            let size = sizes.iter().find(|w| w[0] == words[0]).expect(words[0]);
            assert_eq!(words.len(), size.len(), "{}", words[0]);
            if words[0] == "piece" {
                shown.insert(words[1].parse::<usize>().unwrap());
            }
        }
        for name in ["stuff", "piece", "car_shape", "restart", "gone", "body", "places", "car", "crash_event", "crash_clock"] {
            assert!(out.lines().any(|l| l.split(' ').next() == Some(name)), "never sent {name}");
        }
        for (i, p) in s.world.solid.pieces.iter().enumerate().filter(|(_, p)| p.alive) {
            assert!(shown.contains(&i), "piece {i} of body {} was never sent", p.body);
        }
    }
}
