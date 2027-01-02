//! Weapons that are not guns: a cutting beam without end, and grenades.

use crate::{
    fall::{Blow, GIVE},
    scene::{RoundId, SolidId},
    world::{Event, Happening, World, TICK},
};
use mechanics::{
    blast, carve::{ball, Shape, Tool}, chance::Chance, craters::{self, Craters}, loose::Body, math::{sin_cos, PI}, pierce::{self, Piece},
    space::{side, v3, V3, ZERO}, tumble::Tumbler,
};

/// Half the width of the cut a beam makes.
const KERF: f64 = 0.005;
const BEAM_REACH: f64 = 420.0;
/// A swinging beam cuts this often.
pub const BEAM_TICK: u64 = 12 * TICK;

#[derive(Clone, Copy)]
pub struct Beam {
    pub from: V3,
    pub way: V3,
    /// The distance the shooter aimed at when the beam went on.
    pub far: f64,
}

/// Something with a burning fuse.
pub struct Fuse {
    pub body: usize,
    pub lit: u64,
    pub ends: u64,
}

/// What grenades are like. All from the content files.
pub struct Grenade {
    pub charge: f64,
    pub shell: f64,
    pub filling: f64,
    pub fuse: f64,
    /// Seconds that one fuse can burn longer than another.
    pub spread: f64,
    pub throw: f64,
    pub fragment: RoundId,
    pub fragments: usize,
}

/// How far a blast is followed, in metres.
const REACH: f64 = 9.0;
/// How far it is still loud enough to numb the ears (m).
const DEAFENS: f64 = 30.0;
/// Fragments that fly towards somebody closer than this are all followed (m).
const FOLLOWED: f64 = 30.0;
/// What the fireball gives to things close by, in joules per square metre.
const FIREBALL: f64 = 9e4;

/// A pressure wave on its way outwards.
pub(crate) struct Wave {
    at: V3,
    charge: f64,
    stage: u8,
    echo: f64,
    breach: f64,
    hole: Tool,
    began: u64,
    /// What it still has to reach, the nearest last.
    near: Vec<(f64, SolidId)>,
    loose: Vec<(f64, usize)>,
}

impl World {
    /// Cuts everything the beam swept over since the last time.
    pub(crate) fn burn(&mut self) {
        let v = self.view();
        let now = Beam { from: v.muzzle, way: v.barrel, far: v.far };
        let was = self.beam.replace(now);
        let was = was.unwrap_or(now);
        let turned = was.way.cross(now.way);
        // The flat way the beam moved, or any when it stood still.
        let n = if turned.length() > 1e-5 { turned.unit() } else { side(now.way) };
        let edge = |b: &Beam, other: &Beam| {
            let out = b.way.cross(n).unit();
            let out = if out.dot(other.way) > 0.0 { -out } else { out };
            (out, out.dot(b.from) + KERF)
        };
        let mut tool: Tool = vec![
            (n, n.dot(now.from).max(n.dot(was.from)) + KERF),
            (-n, -n.dot(now.from).min(n.dot(was.from)) + KERF),
            (-now.way, -now.way.dot(now.from) - 0.02),
            (now.way, now.way.dot(now.from) + BEAM_REACH),
        ];
        if turned.length() > 1e-5 {
            tool.push(edge(&now, &was));
            tool.push(edge(&was, &now));
        } else {
            let m = now.way.cross(n);
            tool.push((m, m.dot(now.from) + KERF));
            tool.push((-m, -m.dot(now.from) + KERF));
        }
        let mut hit: Vec<SolidId> = self.swept(&was, &now, None);
        for b in 0..self.loose.bodies.len() {
            let l = &self.loose.bodies[b];
            if !l.alive {
                continue;
            }
            let t = (l.at - now.from).dot(now.way);
            let d = (now.from + now.way * t - l.at).length();
            if t < -l.reach || d > l.reach + 0.05 + t.max(0.0) * turned.length() {
                continue;
            }
            let here = |b: &Beam| Beam { from: l.to_built(b.from), way: l.way_to_built(b.way), far: 0.0 };
            if l.parts.len() > 64 {
                hit.extend(self.swept(&here(&was), &here(&now), Some(b)));
            } else {
                hit.extend(l.parts.iter().map(|p| SolidId(*p as usize)));
            }
        }
        self.beam_through_cloth(now.from, now.way);
        let mut first: Option<(f64, V3, SolidId)> = None;
        let mut touched = vec![];
        for id in hit {
            let s = &self.scene.solids[id.0];
            if s.gone || s.liquid_of.is_some() {
                continue;
            }
            // The beam as it looks from where the solid was built.
            let (body, at) = (s.body, s.at);
            let mine: Tool = tool.iter().map(|(n, l)| {
                let (n, l) = match body.map(|b| &self.loose.bodies[b]) {
                    Some(b) => {
                        let m = b.way_to_built(*n);
                        (m, l - n.dot(b.at) + m.dot(b.middle))
                    }
                    None => (*n, *l),
                };
                (n, l - n.dot(at))
            }).collect();
            let (low, high) = (s.low - at, s.high - at);
            // Joints can lie a little outside the solid itself.
            const REACH: f64 = 0.05;
            let (low, high) = (low - v3(REACH, REACH, REACH), high + v3(REACH, REACH, REACH));
            let misses = mine.iter().any(|(n, l)| {
                let nearest = v3(if n.x > 0.0 { low.x } else { high.x }, if n.y > 0.0 { low.y } else { high.y }, if n.z > 0.0 { low.z } else { high.z });
                n.dot(nearest) > *l
            });
            if misses {
                continue;
            }
            if self.scene.stuff_of(id).fuel.is_some() {
                touched.push(id);
            }
            let whole: Tool = mine.iter().map(|(n, l)| (*n, l + n.dot(at))).collect();
            let severed = self.scene.sever(id, &whole);
            let mut pieces = self.scene.pieces(id).to_vec();
            let mut core = vec![];
            if pierce::cut_out(&mut pieces, &mine, pierce::DUST, &mut core).is_none() {
                if severed {
                    self.blows.push(Blow { solid: id, at: ZERO, push: ZERO, shatter: false, lost: None });
                }
                continue;
            }
            let far = v3(1e9, 1e9, 1e9);
            let (l, h) = core.iter().fold((far, -far), |(l, h), c| (l.min(c.low), h.max(c.high)));
            pierce::fuse(&mut pieces, l, h, 3e-4);
            self.scene.reshape(id, pieces);
            self.touch_up(id);
            let shatter = self.scene.stuff_of(id).shatters;
            self.blows.push(Blow { solid: id, at: ZERO, push: ZERO, shatter, lost: None });
            let middle = (low + high) * 0.5 + at;
            let (middle, _) = self.now_at(id, middle, ZERO);
            let far = (middle - now.from).dot(now.way);
            if first.map_or(true, |f| far < f.0) {
                first = Some((far, middle, id));
            }
            self.burn_tank(id, &now);
        }
        if let Some((_, _, id)) = first {
            let seen = self.look(now.from, now.way, BEAM_REACH).map_or(0.0, |s| s.0);
            let far = seen.max(0.05).min(first.map_or(1.0, |f| f.0 + 0.3).max(0.05));
            let stuff = self.scene.forms[self.scene.solids[id.0].form.0].stuff;
            self.events.push(Event { what: Happening::Burned, at: now.from + now.way * far, way: -now.way, size: 1.0, stuff, solid: Some(id) });
        }
        self.heat_along(now.from, now.way, touched, 4e4);
    }

    /// Everything whose box the beam could have touched between two moments.
    /// Works where things were built, so it also serves big loose bodies.
    fn swept(&self, a: &Beam, b: &Beam, body: Option<usize>) -> Vec<SolidId> {
        const STEP: f64 = 0.22;
        let Some((from, to)) = self.scene.within_reach(b.from, b.way, BEAM_REACH) else { return vec![] };
        let mut out: Vec<u32> = vec![];
        let mut one = vec![];
        let mut t = from;
        while t < to {
            let (p, q) = (a.from + a.way * t, b.from + b.way * t);
            let many = ((q - p).length() / STEP) as usize + 1;
            for k in 0..=many {
                let m = p + (q - p) * (k as f64 / many as f64);
                let e = v3(STEP, STEP, STEP) * 0.56;
                one.clear();
                self.scene.in_box_of(m - e, m + e, body, &mut one);
                out.append(&mut one);
            }
            t += STEP;
        }
        out.sort();
        out.dedup();
        out.into_iter().map(|i| SolidId(i as usize)).collect()
    }

    fn burn_tank(&mut self, id: SolidId, beam: &Beam) {
        if self.scene.solids[id.0].wall_of.is_none() {
            return;
        }
        let (from, way) = match self.scene.solids[id.0].body.map(|b| &self.loose.bodies[b]) {
            Some(b) => (b.to_built(beam.from), b.way_to_built(beam.way)),
            None => (beam.from, beam.way),
        };
        let s = &self.scene.solids[id.0];
        let middle = (s.low + s.high) * 0.5;
        let on = from + way * (middle - from).dot(way);
        let at = on.max(s.low).min(s.high);
        // One hole per hand's width is enough for the flow to be right.
        if self.leaks.iter().any(|l| l.solid == id && (l.at - at).length() < 0.05) {
            return;
        }
        self.open_tank(id, at, way, 4.0 * KERF * 0.02);
    }

    // ---- grenades ----

    pub(crate) fn throw(&mut self) {
        if self.folk.all.first().is_some_and(|f| !f.vitals.awake || f.limp || f.vitals.arms[0].max(f.vitals.arms[1]) < 0.3) {
            return;
        }
        // One that lies here already goes first: back where it came from.
        if !self.folk.all.is_empty() && self.start_toss(0) {
            return;
        }
        if !self.folk.all.is_empty() {
            self.take_out(0, self.player.body.feet, false);
            return;
        }
        let v = self.view();
        let hand = v.shoulder + v.look * 0.35 + v3(0.0, 0.25, 0.0);
        self.hurl(hand, (v.look + v3(0.0, 0.22, 0.0)).unit() * (self.grenade.throw * 0.8) + self.player.body.speed);
    }

    /// A grenade with a burning fuse, from this hand with this speed.
    pub fn hurl(&mut self, hand: V3, speed: V3) {
        let n = self.new_grenade(hand);
        self.loose.bodies[n].put(hand, speed, speed.unit().cross(v3(0.0, 1.0, 0.0)).unit() * -9.0);
        self.light(n);
    }

    pub(crate) fn new_grenade(&mut self, at: V3) -> usize {
        let id = self.scene.add("grenade", self.grenade_form, ZERO);
        self.scene.solids[id.0].grounded = false;
        let w = self.scene.weigh(id);
        let mut b = Body::new(vec![id.0 as u32], w, &self.scene);
        b.keep = true;
        b.put(at, ZERO, ZERO);
        let n = self.loose.add(b);
        self.scene.solids[id.0].body = Some(n);
        self.moved_to.push((n, id));
        self.touch_up(id);
        n
    }

    pub(crate) fn burn_fuses(&mut self) {
        while let Some(i) = self.fuses.iter().position(|f| f.ends <= self.time) {
            let f = self.fuses.remove(i);
            let b = &mut self.loose.bodies[f.body];
            if !b.alive {
                continue;
            }
            let (at, speed) = (b.at, b.speed);
            b.alive = false;
            for p in b.parts.clone() {
                self.vanish(SolidId(p as usize));
            }
            self.explode(at, speed);
        }
    }

    /// Kilograms of explosive in one grenade, as TNT.
    pub fn charge(&self) -> f64 {
        self.grenade.charge
    }

    pub fn explode(&mut self, at: V3, speed: V3) {
        let (charge, shell) = (self.grenade.charge, self.grenade.shell);
        let at = v3(at.x, at.y.max(0.03), at.z);
        self.events.push(Event { what: Happening::Blast, at, way: v3(0.0, 1.0, 0.0), size: charge * 1e3, stuff: self.soil, solid: None });
        self.waves.push(Wave { at, charge, stage: 0, echo: 1.0, breach: 0.0, hole: vec![], began: self.time, near: vec![], loose: vec![] });
        self.blast_smoke(at, charge);
        self.dig(at, charge);
        // It shoves the thrower as well.
        let from = self.player.body.feet + v3(0.0, 1.0, 0.0) - at;
        let push = blast::shove(charge, from.length()) * 0.6 / 85.0;
        self.player.body.shove(v3(from.x, 0.0, from.z).unit() * (push.min(4.0) * 85.0), self.player.going.mass);
        // The shell flies apart in all directions.
        let quick = blast::fragment_speed(charge, shell, self.grenade.filling);
        let mut luck = Chance::new(self.time ^ 0x5eed);
        let count = self.grenade.fragments;
        // Everybody near enough to be hit: a line from the feet to the top of the head.
        let people: Vec<(V3, f64)> = if self.folk.all.is_empty() { vec![self.player.body.feet] } else { self.folk.all.iter().map(|f| f.body.feet).collect() }
            .into_iter().map(|f| (f, ((f - at).length()))).filter(|f| f.1 < FOLLOWED)
            // Nobody behind a wall: the one in five that hit the wall are enough there.
            .filter(|f| f.1 < 1.0 || [0.25, 0.9, 1.5].iter().any(|h| {
                let (from, to) = (at + v3(0.0, 0.15, 0.0), f.0 + v3(0.0, *h, 0.0));
                let far = (to - from).length();
                self.scene.look(from, (to - from) * (1.0 / far), far - 0.35).is_none()
            })).collect();
        let aimed = |way: V3| people.iter().any(|&(feet, _)| {
            let to = feet - at;
            let along = (v3(to.x, 0.0, to.z).dot(v3(way.x, 0.0, way.z)) / (way.x * way.x + way.z * way.z).max(1e-6)).max(0.0);
            let p = way * along - to;
            p.x * p.x + p.z * p.z < 0.45 && p.y > -0.3 && p.y < 2.2
        });
        for i in 0..count {
            // Evenly over a ball, with some disorder.
            let up = 1.0 - 2.0 * (i as f64 + luck.next()) / count as f64;
            let (s, c) = sin_cos(2.399_963 * i as f64 + 0.5 * luck.next());
            let flat = (1.0 - up * up).max(0.0).sqrt();
            let way = v3(flat * c, up, flat * s);
            let turn = v3(luck.next() - 0.5, luck.next() - 0.5, luck.next() - 0.5);
            if i % 5 != 0 && !aimed(way) {
                continue;
            }
            let t = Tumbler {
                at: at + way * 0.03,
                speed: way * (quick * (0.8 + 0.3 * luck.next())) + speed,
                axis: (way + turn * 2.0).unit(),
                turn: turn * 8000.0,
            };
            self.launch(self.grenade.fragment, t, true);
            if let Some(b) = self.bullets.last_mut() {
                b.spare = i % 5 != 0;
            }
        }
    }

    /// The hole in the ground under an explosion. What stood on it loses its hold.
    fn dig(&mut self, at: V3, charge: f64) {
        let land = self.scene.land(at.x, at.z).unwrap_or(self.soil);
        let kind = self.scene.stuff[land.0].crater.unwrap_or(craters::PLAIN);
        let under = self.scene.stuff[self.soil.0].crater.unwrap_or(craters::PLAIN);
        if self.scene.look(at, v3(0.0, -1.0, 0.0), at.y).is_some_and(|l| l.0 < at.y - 0.02) {
            return;
        }
        let Some(c) = self.scene.craters.dig(at.x, at.z, at.y, charge, kind, under) else { return };
        self.events.push(Event { what: Happening::Crater, at: v3(c.x, c.from, c.z), way: v3(c.radius, c.deep, 0.0), size: Craters::volume(&c) * 1e6, stuff: land, solid: None });
        self.dust(land, at, v3(0.0, 1.0, 0.0), Craters::volume(&c) * 0.02);
        let (low, high) = (v3(c.x - c.radius, -0.5, c.z - c.radius), v3(c.x + c.radius, 0.1, c.z + c.radius));
        self.loose.scenery_changed(low - v3(0.5, 0.0, 0.5), high + v3(0.5, 1.0, 0.5));
        let mut near = vec![];
        self.scene.in_box(low, high, &mut near);
        for i in near {
            let s = &mut self.scene.solids[i as usize];
            // More than half of its foot hangs over the hole.
            let (x, z) = ((s.low.x + s.high.x) * 0.5, (s.low.z + s.high.z) * 0.5);
            if s.grounded && (x - c.x).powi(2) + (z - c.z).powi(2) < (0.8 * c.radius).powi(2) {
                s.grounded = false;
                self.blows.push(Blow { solid: SolidId(i as usize), at: ZERO, push: v3(0.0, -1.0, 0.0), shatter: false, lost: None });
            }
        }
    }

    /// Things that the pressure waves reach now. A few at a time.
    pub(crate) fn follow_waves(&mut self) {
        // Joules and boxes are looked at in this order, so it always goes the same.
        const MOST: usize = 9;
        const LOOKS: usize = 220;
        let mut left = LOOKS;
        for mut w in std::mem::take(&mut self.waves) {
            // First the big things, each in a millisecond of its own.
            w.stage = (w.stage + 1).min(7);
            match w.stage {
                1 => self.pressure(&mut w),
                2..=4 => {
                    self.gather(&mut w);
                    self.learn_fuel(w.at, FIREBALL);
                }
                5 => {
                    // The fireball is short: it lights petrol, and singes what is thin.
                    self.scorch(w.at, FIREBALL);
                    self.light_petrol(w.at, 1.6);
                    self.blow_fire_out();
                }
                6 => {
                    self.blow_cloth(w.at, w.charge, w.echo);
                    self.blow_flakes(w.at, w.charge);
                }
                _ => {}
            }
            if w.stage <= 6 {
                w.began = self.time;
                self.waves.push(w);
                continue;
            }
            let mut hits = 0;
            while hits < MOST && left > 0 {
                match w.near.last() {
                    Some((far, _)) if self.time >= w.began + (far / 0.40) as u64 * TICK => {}
                    _ => break,
                }
                let Some((_, id)) = w.near.pop() else { break };
                left -= 1;
                hits += self.press_on(&w, id) as usize;
            }
            for _ in 0..MOST {
                if w.loose.last().map_or(true, |(far, _)| self.time < w.began + (far / 0.40) as u64 * TICK) {
                    break;
                }
                let Some((_, body)) = w.loose.pop() else { break };
                self.push_body(&w, body);
            }
            if !w.near.is_empty() || !w.loose.is_empty() {
                self.waves.push(w);
            }
        }
    }

    /// The pressure wave: tears out brick close by, breaks joints and panes, and
    /// throws loose things. What stands behind something else gets less.
    fn pressure(&mut self, w: &mut Wave) {
        let (at, charge) = (w.at, w.charge);
        let breach = blast::breach(charge);
        // Walls, floor and ceiling throw the pressure back into the room. In the
        // open only the ground does, and that is in the numbers already.
        let sides = [v3(1.0, 0.0, 0.0), v3(-1.0, 0.0, 0.0), v3(0.0, 0.0, 1.0), v3(0.0, 0.0, -1.0), v3(0.0, 1.0, 0.0)];
        let closed = sides.iter().filter(|w| self.scene.look(at + v3(0.0, 1.0, 0.0), **w, 5.0).is_some()).count();
        let echo = 1.0 + 0.35 * closed.saturating_sub(1) as f64;
        for who in 0..self.folk.all.len() {
            let head = self.on_body(who, 2, self.folk.all[who].plan.parts[2].joint);
            let far = (head - at).length();
            if (REACH..DEAFENS).contains(&far) {
                let way = (head - at) * (1.0 / far);
                let wall = self.scene.look(at + way * 0.02 + v3(0.0, 0.3, 0.0), way, far - 0.3).is_some();
                let heard = self.folk.all[who].vitals.hearing;
                let f = &mut self.folk.all[who];
                f.vitals.blast(&f.plan, echo * blast::pressure(charge, far) * if wall { 0.3 } else { 1.0 });
                if self.folk.all[who].vitals.hearing < heard - 0.2 {
                    self.say(who, crate::folk::Shout::Deaf);
                }
            }
        }
        let mut loose: Vec<(f64, usize)> = self.loose.bodies.iter().enumerate().filter(|(_, b)| b.alive)
            .map(|(i, b)| ((b.at - at).length(), i)).filter(|b| b.0 < REACH).collect();
        loose.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.cmp(&a.1)));
        (w.echo, w.breach, w.hole, w.loose) = (echo, breach, ball(at, breach), loose);
    }

    /// Finds what the wave will reach, a third of the neighbourhood at a time.
    fn gather(&self, w: &mut Wave) {
        let part = (w.stage - 2) as f64;
        let (low, high) = (w.at - v3(REACH, REACH, REACH), w.at + v3(REACH, REACH, REACH));
        let (a, b) = (low.x + part * REACH * 2.0 / 3.0, low.x + (part + 1.0) * REACH * 2.0 / 3.0);
        let mut near = vec![];
        self.scene.in_box(v3(a, low.y, low.z), v3(b, high.y, high.z), &mut near);
        for i in near {
            let s = &self.scene.solids[i as usize];
            // What lies in two parts counts for the first.
            if s.low.x >= a || part == 0.0 {
                w.near.push(((w.at.max(s.low).min(s.high) - w.at).length(), SolidId(i as usize)));
            }
        }
        if w.stage == 4 {
            // Nearest last: the wave takes them from the end.
            w.near.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(b.1.cmp(&a.1)));
        }
    }

    /// The wave gets to one solid. True: that had to do something.
    fn press_on(&mut self, w: &Wave, id: SolidId) -> bool {
        let Wave { at, charge, echo, breach, ref hole, .. } = *w;
        {
            if self.scene.solids[id.0].gone || self.scene.solids[id.0].body.is_some() {
                return false;
            }
            let s = &self.scene.solids[id.0];
            let (low, high, o) = (s.low, s.high, s.at);
            let close = at.max(low).min(high);
            let far = (close - at).length();
            let size = high - low;
            let pane = self.scene.stuff_of(id).tension > 0.0 && size.x.min(size.y).min(size.z) < 0.02;
            // The side that faces the blast.
            let way = (close - at).unit();
            let way = if far < 1e-6 { ((low + high) * 0.5 - at).unit() } else { way };
            let face = size.y * size.z * way.x.abs() + size.x * size.z * way.y.abs() + size.x * size.y * way.z.abs();
            self.buckle(id, at, charge, way, far);
            let mass = self.scene.mass(id);
            let mut push = blast::shove(charge, far.max(0.05)) * echo * face.min(3.0);
            let brittle = self.scene.stuff_of(id).tension > 0.0;
            // Only what could break its joints, or break itself, matters.
            let give = if brittle { GIVE.0 } else { GIVE.1 };
            let holds: f64 = self.scene.solids[id.0].links.iter().map(|l| l.strength).sum();
            let least = if pane { 0.5 * mass } else { (0.6 * holds * mass * give).sqrt().max(0.25 * mass) };
            let torn = far < breach && brittle && !pane;
            if push < least && !torn {
                return false;
            }
            // In the shadow of something else it is much weaker.
            let to = close - at;
            if let Some((d, other)) = self.scene.look(at, to.unit(), to.length()) {
                if other != id && d < far - 0.02 {
                    push *= 0.15;
                }
            }
            if push < least {
                return false;
            }
            if torn {
                let mut pieces = self.scene.pieces(id).to_vec();
                let mut bits: Vec<Piece> = vec![];
                let mine: Tool = hole.iter().map(|(n, l)| (*n, l - n.dot(o))).collect();
                if pierce::cut_out(&mut pieces, &mine, 1e-8, &mut bits).is_some() {
                    self.scene.reshape(id, pieces);
                    self.touch_up(id);
                    let mut luck = Chance::new(id.0 as u64);
                    self.throw_chips(id, bits, -way, 4000.0, &mut luck);
                }
            }
            let shatter = pane && push / mass.max(0.01) > 0.5;
            self.blows.push(Blow { solid: id, at: close - o, push: way * push, shatter, lost: None });
        }
        true
    }

    /// The wave gets to something loose and throws it.
    fn push_body(&mut self, w: &Wave, i: usize) {
        let Wave { at, charge, echo, .. } = *w;
        {
            let b = &self.loose.bodies[i];
            let far = (b.at - at).length();
            if !b.alive || b.parts.len() > 64 {
                return;
            }
            let way = (b.at - at).unit();
            let blocked = self.scene.look(at + way * 0.02, way, (far - b.reach).max(0.0)).is_some();
            let push = echo * blast::shove(charge, (far - b.reach).max(0.05)) * PI * 0.4 * b.reach * b.reach * if blocked { 0.15 } else { 1.0 };
            let push = push.min(b.mass * 26.0);
            let hurt = self.scene.solids[b.parts[0] as usize].owner.filter(|_| b.group != 0);
            if let Some(o) = hurt.filter(|o| o.main) {
                let near = (far - b.reach * 0.5).max(0.05);
                self.blast_part(o.who, o.part, echo * blast::pressure(charge, near) * if blocked { 0.3 } else { 1.0 });
            }
            let b = &self.loose.bodies[i];
            if let Some(o) = hurt.filter(|o| o.part == 1) {
                let kpa = echo * blast::pressure(charge, (far - b.reach * 0.5).max(0.05)) * if blocked { 0.3 } else { 1.0 };
                let f = &mut self.folk.all[o.who];
                f.vitals.blast(&f.plan, kpa);
                let v = &mut f.vitals;
                // Dirt in the face.
                v.smeared = (v.smeared + (kpa - 20.0).max(0.0) / 160.0).min(1.0);
                self.folk.all[o.who].resolve.bear((kpa / 90.0).min(0.8));
            }
            if push / self.loose.bodies[i].mass < 0.1 {
                return;
            }
            let b = &self.loose.bodies[i];
            let lift = v3(0.0, 0.25 * push, 0.0);
            // Slightly off its middle, because nothing is hit evenly.
            let spot = b.at + side(way) * (0.15 * b.reach) + v3(0.0, -0.1 * b.reach, 0.0);
            let breaks = b.parts.len() > 1 || self.scene.stuff_of(SolidId(b.parts[0] as usize)).tension > 0.0;
            if breaks && push / b.mass > 1.5 {
                for p in b.parts.clone() {
                    let id = SolidId(p as usize);
                    let s = &self.scene.solids[p as usize];
                    if s.liquid_of.is_some() || s.gone {
                        continue;
                    }
                    let thin = (s.high - s.low).array().into_iter().fold(f64::MAX, f64::min) < 0.02;
                    let shatter = thin && self.scene.stuff_of(id).tension > 0.0 && push / self.loose.bodies[i].mass > 3.0;
                    let share = self.scene.mass(id) / self.loose.bodies[i].mass;
                    let (o, l, h) = (self.scene.solids[p as usize].at, self.scene.solids[p as usize].low, self.scene.solids[p as usize].high);
                    let turned = self.loose.bodies[i].way_to_built(way);
                    self.blows.push(Blow { solid: id, at: (l + h) * 0.5 - o, push: turned * (push * share), shatter, lost: None });
                }
                self.loose.bodies[i].wake();
            } else {
                self.loose.bodies[i].push(spot, way * push + lift);
            }
        }
    }
}

impl World {
    /// Thin metal gives way to the pressure in a row of dents.
    fn buckle(&mut self, id: SolidId, from: V3, charge: f64, way: V3, far: f64) {
        let m = self.scene.stuff_of(id);
        let (metal, density, strength) = (m.tension <= 0.0 && m.toughness > 1e9, m.density, m.toughness / 12.0);
        let s = &self.scene.solids[id.0];
        let (low, high, o) = (s.low, s.high, s.at);
        let size = high - low;
        if !metal || far > 4.0 || size.length() < 0.35 || s.wall_of.is_some() || self.scene.pieces(id).len() > 60 {
            return;
        }
        // The biggest side, and how thick the sheet is there.
        let pieces = self.scene.pieces(id);
        let Some((flat, on)) = pieces.iter().flat_map(|p| &p.shape.faces).filter(|f| f.normal.dot(way) < -0.25)
            .map(|f| (f.normal, f.corners[0])).min_by(|a, b| a.0.dot(way).total_cmp(&b.0.dot(way))) else { return };
        let thick = pieces.iter().map(|p| {
            let (l, h) = p.shape.faces.iter().flat_map(|f| &f.corners).fold((f64::MAX, f64::MIN), |(l, h), c| (l.min(c.dot(flat)), h.max(c.dot(flat))));
            h - l
        }).fold(f64::MAX, f64::min);
        if thick > 0.0016 {
            return;
        }
        let mut pieces = pieces.to_vec();
        let mut luck = Chance::new(id.0 as u64 ^ self.time);
        let (u, v) = (side(flat), flat.cross(side(flat)));
        let mut dented = false;
        for k in 0..14 {
            let r = [0.17, 0.13, 0.09][k % 3];
            let spot = v3(low.x + size.x * luck.next(), low.y + size.y * luck.next(), low.z + size.z * luck.next()) - o;
            let spot = spot + flat * (on - spot).dot(flat);
            let away = spot + o - from;
            let push = blast::shove(charge, away.length()) * -away.unit().dot(flat);
            let deep = blast::buckle(push, thick, density, strength).min(0.45);
            if deep < 0.02 {
                continue;
            }
            let turn = luck.next() * 3.0;
            let punch = pierce::Punch {
                at: spot, way: -flat, facing: flat, along: u + v * (turn - 1.5), wide: r * 0.5, narrow: r * 0.35, thick,
                dent: r * 0.5, deep: deep * 2.0, open: false, bare: false,
            };
            dented |= pierce::punch(&mut pieces, &punch);
        }
        if dented {
            self.scene.reshape(id, pieces);
            self.touch_up(id);
        }
    }
}

/// The body of a grenade: a ball with a neck.
pub fn grenade_shape(radius: f64) -> Vec<Piece> {
    let mut all = vec![];
    all.extend(Shape::from_sides(&ball(ZERO, radius)).map(Piece::new));
    all.push(Piece::new(Shape::cuboid(v3(-0.011, radius * 0.9, -0.011), v3(0.011, radius + 0.022, 0.011))));
    for f in all.iter_mut().flat_map(|p| &mut p.change().faces) {
        f.raw = false;
    }
    all
}
