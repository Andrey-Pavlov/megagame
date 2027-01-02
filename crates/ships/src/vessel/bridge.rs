//! The bridge: who commands, what comes flying, and how the ship obeys. The
//! captain is a person with a place, air and nerves. What is ordered goes
//! through cables to the real engine and steering jets, or it does not.

use super::*;
use mechanics::captain::{Captain, Choice, Says, Sight};
use mechanics::helm::{foresee, Craft, Danger, Move, Pass, Powers, PARTS, STEADY};

/// What is on its way to the ship.
#[derive(Clone, Copy, Debug)]
pub enum Flying {
    Rock(Rock),
    Shot(Shot),
}

#[derive(Clone, Copy, Debug)]
pub struct Incoming {
    pub id: u32,
    pub what: Flying,
    /// Given to the metal to deal with. Here it only flies on as if nothing happened.
    handed: bool,
    /// Metres between it and the ship, at the closest so far.
    clear: f64,
}

impl Incoming {
    pub fn danger(&self) -> Danger {
        match self.what {
            Flying::Rock(r) => Danger { at: r.at, speed: r.speed, radius: r.radius },
            Flying::Shot(s) => Danger { at: s.at, speed: s.speed, radius: 0.5 * s.wide },
        }
    }
}

/// Attacks that are still to be fired.
#[derive(Clone, Debug)]
pub struct Barrage {
    attack: Attack,
    level: usize,
    height: f64,
    /// When each of them is fired, and at what place along the ship.
    fires: Vec<(f64, f64)>,
}

#[derive(Clone, Debug)]
pub struct Bridge {
    pub captain: Captain,
    /// Who commands, as a number in the crew. None: nobody is left.
    pub person: Option<u32>,
    /// How many have taken over so far.
    pub heirs: u32,
    pub seed: u64,
    /// Seconds without anybody in command.
    empty: f64,
    /// What the engine and the jets are told, and where the throttle is.
    pub moves: Move,
    pub incoming: Vec<Incoming>,
    barrage: Option<Barrage>,
    /// The first attack is not the last.
    pub more: bool,
    next_id: u32,
    missed: u32,
    time: f64,
    /// What every part of the length is worth, from the stern.
    weak: [f64; PARTS],
    /// Decisions of captains who do not command any more.
    past: Vec<Choice>,
    frozen: bool,
    cut: bool,
}

/// Seconds until the next in line sees that nobody commands.
const TAKES_OVER: f64 = 2.5;
/// Something is handed over to the metal this many seconds before it is there.
const BEFORE: f64 = 0.4;
/// Share of the fright in a burning room that it gives to see a hit coming.
const DREAD: f64 = 0.15;
/// No more than this many things are weighed at once.
const MOST_SEEN: usize = 10;

impl Bridge {
    /// Nothing comes, and nothing more will.
    pub fn safe(&self) -> bool {
        self.incoming.is_empty() && self.barrage.as_ref().is_none_or(|f| f.fires.is_empty())
    }

    /// What is still too far away for the metal, to draw it.
    pub fn coming(&self) -> (Vec<Rock>, Vec<Shot>) {
        let (mut rocks, mut shots) = (vec![], vec![]);
        for i in self.incoming.iter().filter(|i| !i.handed) {
            match i.what {
                Flying::Rock(r) => rocks.push(r),
                Flying::Shot(s) => shots.push(s),
            }
        }
        (rocks, shots)
    }
}

impl Vessel {
    /// Puts somebody in command. The same number is always the same person.
    pub fn command(&mut self, seed: u64, worth: &str) {
        let mut weak = [0.3; PARTS];
        let part = |q: &[usize; 3], long: f64| ((2.0 * q[0] as f64 / long * PARTS as f64) as usize).min(PARTS - 1);
        for (s, k) in self.built.spaces.iter().zip(&self.kinds) {
            let value = worth.split_whitespace().filter_map(|w| w.split_once(':')).find(|w| w.0 == k.kind).and_then(|w| w.1.parse().ok()).unwrap_or(0.0) + 0.05 * k.crew as f64;
            for q in &s.squares {
                weak[part(q, self.built.length)] += value / s.squares.len() as f64;
            }
        }
        let mut b = Bridge {
            captain: Captain::new(seed), person: None, heirs: 0, seed, empty: 0.0, moves: STEADY, incoming: vec![], barrage: None, more: false, next_id: 0,
            missed: 0, time: 0.0, weak, past: vec![], frozen: false, cut: false,
        };
        b.person = self.next_in_line();
        if let Some(n) = b.person {
            // Nobody is born with this much experience: it belongs to the person.
            self.minds[n as usize] = Mind::new(seed.wrapping_mul(7) + 1000);
            self.skills[n as usize].years = b.captain.years;
        }
        self.throttle = 0.0;
        self.bridge = Some(b);
    }

    fn next_in_line(&self) -> Option<u32> {
        (0..self.crew.len()).filter(|n| {
            let b = &self.crew[*n];
            let room = self.things[b.thing as usize].room as usize;
            b.state == State::Well && b.pod.is_none() && self.kinds.get(room).is_some_and(|k| k.kind == "bridge")
        }).max_by(|a, b| self.skills[*a].years.total_cmp(&self.skills[*b].years)).map(|n| n as u32)
    }

    /// Whether this person stays at the helm, alarm or not.
    pub(super) fn commands(&self, n: usize) -> bool {
        self.bridge.as_ref().is_some_and(|b| b.person == Some(n as u32) && !b.incoming.is_empty())
    }

    /// The attack, of which the first comes after `lead` seconds and more may follow.
    pub fn expect(&mut self, a: &Attack, level: usize, aim: f64, height: f64, lead: f64) {
        let mut chance = Chance::new(level as u64 * 31 + 5);
        let fires = (1..a.salvos).map(|n| (a.every * n as f64, if a.same { aim } else { aim + 0.7 * (chance.next() - 0.5) })).collect();
        if let Some(b) = &mut self.bridge {
            b.more = a.salvos > 1;
            b.barrage = Some(Barrage { attack: a.clone(), level, height, fires });
        }
        self.fire_at(a, level, aim, height, lead);
    }

    /// Whoever shoots sees where the ship is and how fast it goes, not what it will do.
    fn fire_at(&mut self, a: &Attack, level: usize, aim: f64, height: f64, lead: f64) {
        let (shots, rocks) = (std::mem::take(&mut self.strike.shots), std::mem::take(&mut self.strike.rocks));
        self.attack(a, level, aim, height, lead);
        let shots = std::mem::replace(&mut self.strike.shots, shots);
        let rocks = std::mem::replace(&mut self.strike.rocks, rocks);
        let Some(b) = &mut self.bridge else { return };
        for what in shots.into_iter().map(Flying::Shot).chain(rocks.into_iter().map(Flying::Rock)) {
            b.incoming.push(Incoming { id: b.next_id, what, handed: false, clear: f64::MAX });
            b.next_id += 1;
        }
    }

    /// The ship as the helm sees it.
    pub fn craft(&self) -> Craft {
        let shell = &self.built.shell;
        let whole = |b: &&[u32; 8]| b.iter().all(|j| shell.joints[*j as usize].plates > 0);
        let (mut long, mut high) = (ZERO, ZERO);
        for b in self.built.spaces.iter().flat_map(|s| &s.boxes).filter(whole) {
            let at = |n: usize| shell.joints[b[n] as usize].at;
            long += at(1) - at(0);
            high += at(2) - at(0);
        }
        let ahead = if long.length() > 0.0 { long.unit() } else { V3::axis(0) };
        let up = (high - ahead * high.dot(ahead)).unit();
        let (mut mass, mut at, mut moved) = (0.0, ZERO, ZERO);
        for j in shell.joints.iter().filter(|j| j.plates > 0) {
            mass += j.mass;
            at += j.at * j.mass;
            moved += j.speed * j.mass;
        }
        let over = 1.0 / f64::max(mass, 1e-9);
        // The middle of the hull, not of the weight: as built it is half the length from the stern.
        let home = self.homes.iter().zip(&shell.joints).filter(|(_, j)| j.plates > 0).fold(ZERO, |s, (h, j)| s + (*h - self.low) * (j.mass * over));
        let off = v3(0.5 * self.built.length - home.x, 0.5 * self.built.height - home.y, 0.5 * self.built.width - home.z);
        let at = at * over + ahead * off.x + up * off.y + ahead.cross(up) * off.z;
        Craft {
            at, speed: moved * over, ahead, up,
            half: v3(0.5 * self.built.length, 0.42 * self.built.height, 0.48 * self.built.width), spin: -self.spin.dot(up), throttle: self.throttle,
        }
    }

    /// What the ship can really do at this moment.
    pub fn powers(&self) -> Powers {
        let whole = self.pieces.iter().filter(|p| **p > 0.08).count() < 2;
        let shell = &self.built.shell;
        let work = self.steering.iter().filter(|j| whole && shell.plates[j.plate as usize].alive && j.left > 0.0 && self.obeys[j.room as usize]).count() as f64;
        // Of every eight jets two push the same way, and they sit about a quarter of the length from the middle.
        let push = 0.25 * work * self.timing.jet_push / self.mass;
        let long = self.built.length;
        let e = if self.runs() { self.engine_push } else { 0.0 };
        Powers { ahead: e, astern: e * self.timing.astern, answers: self.timing.answers, turn: push * 0.35 * long / (long * long / 12.0), most_turn: self.timing.most_turn, slip: push * self.timing.slips }
    }

    fn runs(&self) -> bool {
        self.engine_runs && self.valve_open > 0.5
    }

    /// Whether orders from the bridge reach the engine room.
    pub fn helm_reaches(&self) -> bool {
        let ok = |kind: &str| self.rooms_of(kind).any(|r| self.obeys[r as usize]);
        ok("bridge") && ok("engine")
    }

    /// Somebody at the helm could still dodge what comes.
    pub fn needs_engine(&self) -> bool {
        self.bridge.as_ref().is_some_and(|b| b.person.is_some() && b.incoming.iter().any(|i| !i.handed) && self.helm_reaches())
    }

    /// How everything that comes passes, if the ship goes on like this. Of a whole
    /// salvo only some.
    pub fn outlook(&self) -> Vec<(u32, Danger, Pass)> {
        let Some(b) = &self.bridge else { return vec![] };
        let (craft, powers) = (self.craft(), self.powers());
        let every = b.incoming.len().div_ceil(MOST_SEEN).max(1);
        b.incoming.iter().step_by(every).map(|i| (i.id, i.danger(), foresee(&craft, &powers, &b.moves, &i.danger(), 40.0))).collect()
    }

    /// Everything that the captains have decided.
    pub fn decisions(&self) -> Vec<Choice> {
        self.bridge.as_ref().map_or(vec![], |b| b.past.iter().chain(&b.captain.choices).copied().collect())
    }

    /// One moment on the bridge.
    pub(super) fn watch(&mut self, seconds: f64) {
        let Some(mut b) = self.bridge.take() else { return };
        b.time += seconds;
        let mut due = vec![];
        if let Some(f) = &mut b.barrage {
            while f.fires.first().is_some_and(|x| x.0 <= b.time) {
                due.push((f.attack.clone(), f.level, f.fires.remove(0).1, f.height));
            }
        }
        self.bridge = Some(b);
        for (a, level, aim, height) in due {
            let before = self.bridge.as_ref().map_or(0, |b| b.incoming.len());
            self.fire_at(&a, level, aim, height, a.flight);
            let now = self.bridge.as_ref().map_or(0, |b| b.incoming.len());
            self.say(Kind::MoreComes, None, (now - before) as f64);
        }
        let Some(mut b) = self.bridge.take() else { return };
        if b.incoming.is_empty() {
            (b.captain.order, b.captain.helm) = (STEADY, STEADY);
        }
        let craft = self.craft();
        self.fly_on(&mut b, &craft, seconds);
        self.appoint(&mut b, seconds);
        let (stress, able) = match b.person.map(|n| n as usize) {
            Some(n) => {
                let m = &self.minds[n];
                (m.stress, self.crew[n].state == State::Well && m.urge() == Urge::Think)
            }
            None => (0.0, false),
        };
        if b.person.is_some() && !able && !b.frozen && !b.incoming.is_empty() {
            self.say(Kind::CaptainFreezes, None, stress);
        }
        b.frozen = !able && b.person.is_some();
        let powers = self.powers();
        let mut sights: Vec<Sight> = b.incoming.iter().map(|i| Sight { id: i.id, danger: i.danger() }).collect();
        let every = sights.len().div_ceil(MOST_SEEN).max(1);
        sights.retain(|s| s.id as usize % every == 0);
        let reaches = self.helm_reaches();
        // The captain counts on the engine as it should be, until it turns out otherwise.
        let hoped = Powers { ahead: self.engine_push, astern: self.engine_push * self.timing.astern, ..powers };
        for s in b.captain.step(&craft, &hoped, &sights, &b.weak, stress, able, self.runs() && reaches, seconds) {
            match s {
                Says::Spots(_, when) => self.say(Kind::Spotted, None, when),
                Says::Orders(m) => self.say(Kind::Helm, None, code(&m)),
                Says::NoAnswer => self.say(Kind::NoAnswer, None, 0.0),
            }
        }
        if let (Some(n), false) = (b.person, b.incoming.is_empty()) {
            if able && b.captain.order != STEADY {
                self.minds[n as usize].feel(DREAD, false, seconds);
            }
        }
        if reaches {
            b.moves = b.captain.helm;
            b.cut = false;
        } else if !b.cut && b.person.is_some() {
            b.cut = true;
            self.say(Kind::HelmCut, None, 0.0);
        }
        // The engine takes its time.
        let goal = if self.runs() { b.moves.throttle } else { 0.0 };
        let most = seconds / self.timing.answers.max(0.01);
        self.throttle += (goal - self.throttle).clamp(-most, most);
        self.bridge = Some(b);
    }

    /// Moves what comes, hands it to the metal in time, and counts what goes past.
    fn fly_on(&mut self, b: &mut Bridge, craft: &Craft, seconds: f64) {
        let reach = craft.half.length();
        let before = b.incoming.len();
        for i in &mut b.incoming {
            let d = i.danger();
            let (from, meets) = (d.at - craft.at, d.speed - craft.speed);
            let p = [from.dot(craft.ahead), from.dot(craft.up), from.dot(craft.starboard())];
            let h = craft.half.array();
            let out = (0..3).fold(0.0, |s, n| s + (p[n].abs() - h[n]).max(0.0).powi(2)).sqrt();
            i.clear = i.clear.min(out - d.radius);
            if !i.handed && from.length() - reach - d.radius < BEFORE * meets.length() + 15.0 {
                i.handed = true;
                match i.what {
                    Flying::Rock(r) => self.strike.rocks.push(r),
                    Flying::Shot(s) => self.strike.shots.push(s),
                }
            }
            match &mut i.what {
                Flying::Rock(r) => r.at += r.speed * seconds,
                Flying::Shot(s) => s.at += s.speed * seconds,
            }
        }
        let gone = |i: &Incoming| {
            let d = i.danger();
            let from = d.at - craft.at;
            i.handed && from.dot(d.speed - craft.speed) > 0.0 && from.length() > reach + d.radius
        };
        b.missed += b.incoming.iter().filter(|i| gone(i) && i.clear > 0.0).count() as u32;
        let near = b.incoming.iter().filter(|i| gone(i) && i.clear > 0.0).map(|i| i.clear).fold(f64::MAX, f64::min);
        b.incoming.retain(|i| !gone(i));
        if b.incoming.len() < before && b.incoming.is_empty() && b.missed > 0 {
            self.say(Kind::Missed, None, if near < f64::MAX { near } else { 0.0 });
            b.missed = 0;
        }
    }

    /// Who commands now. The next in line needs a moment to see that it is their turn.
    fn appoint(&mut self, b: &mut Bridge, seconds: f64) {
        let fit = b.person.is_some_and(|n| {
            let body = &self.crew[n as usize];
            let room = self.things[body.thing as usize].room as usize;
            matches!(body.state, State::Well | State::Gasping) && body.pod.is_none() && self.kinds.get(room).is_some_and(|k| k.kind == "bridge")
        });
        if fit {
            b.empty = 0.0;
            return;
        }
        if b.person.take().is_some() {
            self.say(Kind::CaptainGone, None, 0.0);
        }
        b.empty += seconds;
        if b.empty < TAKES_OVER {
            return;
        }
        b.empty = 0.0;
        if let Some(n) = self.next_in_line() {
            b.person = Some(n);
            b.heirs += 1;
            let mut next = Captain::new(b.seed.wrapping_add(1000 * b.heirs as u64));
            next.years = self.skills[n as usize].years;
            (next.order, next.helm) = (b.captain.order, b.captain.helm);
            b.past.append(&mut b.captain.choices);
            b.captain = next;
            self.say(Kind::TakesOver, None, self.skills[n as usize].years);
        }
    }

    /// Before anything has hit, the ship moves as one solid thing.
    pub fn sail(&mut self, seconds: f64) {
        if self.bridge.is_none() {
            return;
        }
        self.jets.clear();
        self.watch(seconds);
        // `steer` measures the spin anew, which is a little off; here it is known.
        let turned = self.spin;
        self.steer(true);
        self.spin = turned;
        let craft = self.craft();
        let middle = {
            let shell = &self.built.shell;
            let (m, at) = shell.joints.iter().filter(|j| j.plates > 0).fold((0.0, ZERO), |(m, s), j| (m + j.mass, s + j.at * j.mass));
            at * (1.0 / m)
        };
        let (mut force, mut torque) = (craft.ahead * (self.engine_force() * self.mass), ZERO);
        for j in self.steering.iter().filter(|j| j.on) {
            let shell = &self.built.shell;
            let plate = shell.plates[j.plate as usize];
            let out = shell.normal(&plate).unit() * if self.built.sides[j.plate as usize][0] == OUTSIDE { 1.0 } else { -1.0 };
            let push = out * -self.timing.jet_push;
            force += push;
            torque += (shell.middle(&plate) - middle).cross(push);
        }
        self.recoils.clear();
        let joints = &mut self.built.shell.joints;
        let points: Vec<(V3, f64)> = joints.iter().filter(|j| j.plates > 0).map(|j| (j.at, j.mass)).collect();
        let (_, more) = twist(&points, torque);
        let speed = craft.speed + force * (seconds / self.mass);
        let turning = self.spin + more * seconds;
        for j in joints.iter_mut() {
            j.speed = speed + turning.cross(j.at - middle);
        }
        self.spin = turning;
    }

    /// What the engine gives now, in m/s2 along the ship.
    pub(super) fn engine_force(&self) -> f64 {
        if !self.engine_runs { 0.0 } else if self.throttle < 0.0 { self.engine_push * self.timing.astern * self.throttle } else { self.engine_push * self.throttle }
    }

    /// The turning that the helm wants, and the way in which the ship should slip.
    pub(super) fn wanted(&self, up: V3, starboard: V3) -> (V3, V3) {
        self.bridge.as_ref().map_or((ZERO, ZERO), |b| (up * (-b.moves.turn * self.timing.most_turn), up * b.moves.up + starboard * b.moves.side))
    }
}

/// An order as one number: throttle, turn, up and sideways, each 0 to 2 (1 is nothing), base three.
pub fn code(m: &Move) -> f64 {
    let t = |v: f64| if v > 0.0 { 2.0 } else if v < 0.0 { 0.0 } else { 1.0 };
    t(m.throttle) + 3.0 * t(m.turn) + 9.0 * t(m.up) + 27.0 * t(m.side)
}
