//! Moving on foot by forces: weight, tired muscles, slippery ground, things and
//! people that are pushed, falls, and climbing over whatever is in the way.

use crate::{folk::UP, scene::SolidId, world::World};
use mechanics::{climb::{level, Climb, Climbing, Limbs}, effort::Effort, flight::GRAVITY, space::{v3, V3, ZERO}, walker::{Legs, Walker}};

/// The gear the normal speeds below are meant for.
const USUAL: f64 = 92.0;
/// Hardest push of the feet (N), of a jump (N s), and of two arms on an edge (N).
const PUSH: f64 = 1012.0;
const SPRING: f64 = 276.0;
const ARM: f64 = 620.0;
const LEG: f64 = 1400.0;
/// How well boots hold on a dry road, on dug up soil and in something spilled.
const ROAD: f64 = 1.15;
const SOIL: f64 = 0.75;
const WET: f64 = 0.35;
const RADIUS: f64 = 0.28;
/// The longest step that saves somebody from falling (m).
const REACH: f64 = 0.85;
/// Metabolism of moving a kilogram for a metre, as work (J).
const STRIDE: f64 = 0.85;

/// Why a climb did not work. Nobody knows before they try.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fail {
    Tired,
    Hurt,
    Heavy,
    High,
}

/// What somebody on foot carries along from moment to moment.
#[derive(Clone, Copy, Debug)]
pub struct Going {
    pub effort: Effort,
    /// With everything that is carried (kg), and the body alone.
    pub mass: f64,
    pub body: f64,
    pub climb: Option<Climb>,
    pub failed: Option<Fail>,
    /// A leap aside: which way, and until when.
    pub leap: (V3, u64),
    /// What the legs can do here, and how low the roof keeps the head.
    pub legs: Legs,
    pub roof: f64,
}

impl Default for Going {
    fn default() -> Going {
        Going { effort: Effort::new(18e3), mass: USUAL, body: mechanics::makeup::USUAL, climb: None, failed: None, leap: (ZERO, 0), legs: Legs::of(PUSH, SPRING, USUAL, ROAD), roof: 0.0 }
    }
}

impl Going {
    /// How much slower or faster than usual this weight and these muscles run.
    pub fn quick(&self) -> f64 {
        (USUAL / self.mass).sqrt() * self.effort.strength()
    }
}

/// Who runs into an enemy on purpose puts a shoulder into it: the arms and legs
/// push on for a moment after the bodies met. `hit` is how fast they met.
pub(crate) fn shoulder(body: &Walker, hit: f64, other: &mut Walker, mass: f64) {
    const THRUST: f64 = 110.0;
    if hit > 2.5 {
        let way = v3(other.feet.x - body.feet.x, 0.0, other.feet.z - body.feet.z).unit();
        other.shove(way * THRUST, mass);
    }
}

impl World {
    /// Body, weapons, magazines, grenades and armour.
    pub(crate) fn weigh_gear(&self, who: usize) -> f64 {
        let f = &self.folk.all[who];
        let arms: f64 = f.arms.iter().map(|a| {
            let g = &self.guns[a.gun];
            let round = g.rounds.get(a.load).map_or(0.0, |r| self.rounds[r.0].bodies[0].mass);
            // A cartridge weighs about twice its bullet, a magazine 0.25 kg.
            g.hold.mass + (a.rounds + a.spares * g.magazine) as f64 * round * 2.0 + a.spares as f64 * 0.25
        }).sum();
        let worn: f64 = f.solids.iter().map(|&s| &self.scene.solids[s.0])
            .filter(|s| !s.gone && s.owner.is_some_and(|o| !o.flesh && o.who == who)).filter(|s| s.name.ends_with("armour"))
            .filter_map(|s| s.weight.as_ref()).map(|w| w.mass).sum();
        f.going.body + arms + worn + f.mind.grenades as f64 * 0.6
    }

    /// How well the ground holds here, and how it slopes.
    pub(crate) fn footing(&self, feet: V3) -> (f64, V3) {
        let mut hold = ROAD;
        let mut tilt = ZERO;
        if !self.scene.craters.all.is_empty() && feet.y < 0.6 {
            let at = |dx: f64, dz: f64| self.scene.craters.floor(feet.x + dx, feet.z + dz);
            let (gx, gz) = ((at(0.1, 0.0) - at(-0.1, 0.0)) / 0.2, (at(0.0, 0.1) - at(0.0, -0.1)) / 0.2);
            if gx != 0.0 || gz != 0.0 {
                hold = SOIL;
                let steep = 1.0 + gx * gx + gz * gz;
                tilt = v3(-gx, 0.0, -gz) * (GRAVITY / steep);
            }
        }
        if feet.y < 0.1 && self.flood.deep(self.flood.index(feet.x, feet.z)) > 3e-4 {
            hold = hold.min(WET);
        }
        (hold, tilt)
    }

    pub(crate) fn legs(&self, g: &Going, feet: V3, able: f64) -> (Legs, V3) {
        let (hold, tilt) = self.footing(feet);
        let s = g.effort.strength() * able.max(0.15);
        (Legs::of(PUSH * s, SPRING * s, g.mass, hold), tilt)
    }

    /// The highest thing under the soles that is not higher than a stair.
    pub(crate) fn support(&self, feet: V3, near: &mut Vec<SolidId>) -> f64 {
        const SOLE: f64 = 0.10;
        let mut top = self.scene.craters.floor(feet.x, feet.z);
        let mut take = |l: V3, h: V3| {
            if h.y > top && h.y < feet.y + 0.3 && h.x - l.x > 0.06 && h.z - l.z > 0.06
                && feet.x + SOLE > l.x && feet.x - SOLE < h.x && feet.z + SOLE > l.z && feet.z - SOLE < h.z {
                top = h.y;
            }
        };
        let c = feet + UP * 0.12;
        self.scene.near(c, c, 0.2, near);
        for id in near.iter().filter(|id| self.scene.solids[id.0].liquid_of.is_none()) {
            let (l, h) = self.scene.bounds(*id);
            take(l, h);
        }
        for b in self.loose.bodies.iter().filter(|b| b.alive && b.asleep && b.group == 0 && b.mass > 12.0) {
            take(b.low, b.high);
        }
        top
    }

    /// Walls are in the way. Loose things are pushed, and push back.
    pub(crate) fn keep_feet(&mut self, body: &mut Walker, top: f64, g: &Going, lies: Option<V3>) {
        let climbs = g.climb.is_some();
        let (radius, stair) = if climbs { (0.2, 0.06) } else { (RADIUS, 0.3) };
        let feet = body.feet;
        let mut near = vec![];
        // Who lies down is long: head and legs must not end up in a wall either.
        if let Some(ahead) = lies {
            for along in [0.8, 0.4, -0.72] {
                let off = ahead * along;
                let c = body.feet + off + UP * 0.25;
                self.scene.near(c, c, 0.2, &mut near);
                body.feet += off;
                for id in near.iter().filter(|id| self.scene.solids[id.0].liquid_of.is_none()) {
                    let (l, h) = self.scene.bounds(*id);
                    if h.y > feet.y + 0.1 && l.y < feet.y + 0.35 {
                        body.keep_out(l, h, 0.17);
                    }
                }
                body.feet = body.feet - off;
            }
        }
        let mut kicked = None;
        // The head bends out of the way of what is just above it.
        let over = [0.35, 0.8, 1.3, 1.7].into_iter().rev().find(|y| *y <= top).unwrap_or(0.35);
        let side = v3(radius, 0.0, radius);
        near.clear();
        if top >= 0.35 {
            self.scene.around(feet - side + UP * 0.30, feet + side + UP * (over + 0.05), &mut near);
        }
        // Twice: out of one wall can be into the next.
        for _ in 0..2 {
            for id in &near {
                let (l, h) = self.scene.bounds(*id);
                if h.y > feet.y + stair && l.y < feet.y + top && self.scene.solids[id.0].liquid_of.is_none() {
                    let before = body.speed;
                    body.keep_out(l, h, radius);
                    let lost = body.speed - before;
                    if lost.length() > 0.4 && self.scene.solids[id.0].item > 0 && kicked.is_none() {
                        kicked = Some((*id, lost * -g.mass, v3(feet.x, l.y.max(feet.y + 0.35).min(feet.y + over), feet.z)));
                    }
                }
            }
        }
        if let Some((id, push, at)) = kicked {
            self.shift(id, push, at);
        }
        for b in self.loose.bodies.iter_mut().filter(|b| b.alive && !b.led && b.mass > 0.3) {
            if b.high.y < body.feet.y + 0.12 || b.low.y > body.feet.y + top {
                continue;
            }
            let Some((out, far)) = body.overlap(b.low, b.high, radius) else { continue };
            // A body on the ground or something low is stepped over, and only nudged.
            let over = b.group != 0 || b.high.y < body.feet.y + 0.3;
            let share = b.mass / (b.mass + g.mass);
            if !over {
                body.feet += out * (far * if b.mass > 12.0 { 1.0 } else { share });
            }
            let closing = -(body.speed - b.speed).dot(out);
            if closing > 0.05 {
                let push = closing * g.mass * share;
                // A foot in passing pushes with the force of a leg, and for a moment only.
                let push = if over { push.min(150.0 * crate::folk::POSE_TICK as f64 * 1e-6) } else { push };
                body.speed += out * (push / g.mass);
                let at = v3(b.at.x, (body.feet.y + 0.9).clamp(b.low.y, b.high.y.min(b.at.y + 0.1).max(b.low.y)), b.at.z);
                b.push(at, out * -push);
            }
        }
    }

    /// Somebody walked into a thing that only stands there, like a chair or a box:
    /// it is not part of the scenery any more, and moves as its weight lets it.
    fn shift(&mut self, id: SolidId, push: V3, at: V3) {
        const LIGHT: f64 = 60.0;
        let item = self.scene.solids[id.0].item;
        let all: Vec<SolidId> = (0..self.scene.solids.len()).map(SolidId)
            .filter(|s| { let s = &self.scene.solids[s.0]; s.item == item && !s.gone && s.body.is_none() }).collect();
        let held = all.iter().any(|s| self.scene.solids[s.0].links.iter().any(|l| {
            let o = &self.scene.solids[l.to.0];
            o.item != item && !o.gone
        }));
        if held || all.iter().any(|&s| self.scene.solids[s.0].liquid_of.is_some()) || all.iter().map(|&s| self.scene.mass(s)).sum::<f64>() > LIGHT {
            return;
        }
        // What stood on it must look for another place.
        let (low, high) = all.iter().fold((v3(1e9, 1e9, 1e9), v3(-1e9, -1e9, -1e9)), |(l, h), s| {
            let (a, b) = self.scene.bounds(*s);
            (l.min(a), h.max(b))
        });
        let mut over = vec![];
        self.scene.in_box(low, high + UP * 0.03, &mut over);
        over.sort();
        let over: Vec<SolidId> = over.into_iter().map(|i| SolidId(i as usize)).filter(|s| ![0, item].contains(&self.scene.solids[s.0].item)).collect();
        if let Some(n) = self.come_loose(all, None) {
            let b = &mut self.loose.bodies[n];
            b.push(v3(b.at.x, at.y.clamp(b.low.y, b.at.y), b.at.z), push);
        }
        self.let_go(&over, None);
    }

    /// Something low enough ahead to get over, and room to pass above it.
    /// Panes in the way are knocked out. None: there is nothing, or no way over.
    pub(crate) fn find_edge(&mut self, feet: V3, way: V3, speed: f64) -> Option<Climb> {
        let way = level(way);
        // Walls seldom stand askew: straight over them, when the look is about that way.
        let (ax, az) = (way.x.abs(), way.z.abs());
        let over = if ax > 0.82 { v3(way.x.signum(), 0.0, 0.0) } else if az > 0.82 { v3(0.0, 0.0, way.z.signum()) } else { way };
        let aside = v3(-over.z, 0.0, over.x);
        let far = (1.1 + 0.32 * speed).min(2.6);
        let mut best: Option<(f64, Climb, Vec<SolidId>)> = None;
        for off in [0.0, 0.12, -0.12, 0.24, -0.24, 0.36, -0.36, 0.5, -0.5] {
            let from = |y: f64, a: f64| feet + aside * (off + a) + UP * y;
            // The lowest height with nothing in the way for a crouched body.
            let mut wall: Option<(f64, SolidId)> = None;
            let mut top = None;
            for i in 0..22 {
                let y = 0.38 + i as f64 * 0.1;
                match self.look_over(from(y, 0.0), over, far, &mut vec![]) {
                    Some(hit) => wall = Some(hit),
                    None if wall.is_some() => {
                        top = Some(y);
                        break;
                    }
                    None => {}
                }
            }
            let (Some((d, id)), Some(y)) = (wall, top) else { continue };
            let high = self.scene.bounds(id).1.y - feet.y;
            let high = if (high - y).abs() < 0.13 { high } else { y };
            let mut panes = vec![];
            let room = [0.12, 0.45, 0.8].iter().all(|up| [-0.17, 0.0, 0.17].iter().all(|a| self.look_over(from(high + up, *a), over, d + 0.45, &mut panes).is_none()));
            if !room {
                continue;
            }
            // How wide is it at the top?
            let mut deep = 0.1;
            while deep < 1.2 && self.scene.look(from(high + 0.1, 0.0) + over * (d + deep), UP * -1.0, 0.25).is_some() {
                deep += 0.1;
            }
            let edge = from(high, 0.0) + over * d;
            if best.as_ref().map_or(true, |b| off.abs() < b.0) {
                best = Some((off.abs(), Climb::new(edge, over, deep), panes));
            }
            break;
        }
        let (_, mut climb, mut panes) = best?;
        panes.sort();
        panes.dedup();
        if !panes.is_empty() {
            // The butt of the rifle goes first.
            climb.time = -0.25;
        }
        for id in panes {
            let s = &self.scene.solids[id.0];
            let at = (s.low + s.high) * 0.5 - s.at;
            self.blows.push(crate::fall::Blow { solid: id, at, push: over * 40.0, shatter: true, lost: None });
        }
        Some(climb)
    }

    /// The first thing on a line that is not a pane of glass.
    fn look_over(&self, from: V3, way: V3, far: f64, panes: &mut Vec<SolidId>) -> Option<(f64, SolidId)> {
        let mut gone = 0.0;
        for _ in 0..6 {
            let (d, id) = self.scene.look(from + way * gone, way, far - gone)?;
            let m = self.scene.stuff_of(id);
            if m.tension <= 0.0 || m.look[3] >= 1.0 {
                return Some((gone + d, id));
            }
            panes.push(id);
            gone += d + 0.02;
            if gone >= far {
                return None;
            }
        }
        None
    }

    /// Arms and legs at work on an edge. Gives the wanted speed and how far the legs
    /// are pulled up, or nothing when there is no climbing going on.
    pub(crate) fn climb_on(&mut self, who: Option<usize>, body: &mut Walker, g: &mut Going, low: f64, dt: f64) -> Option<(V3, f64, bool)> {
        let c = g.climb.as_mut()?;
        let (arms, legs) = who.map_or(([1.0; 2], [1.0; 2]), |w| (self.folk.all[w].vitals.arms, self.folk.all[w].vitals.legs));
        let s = g.effort.strength();
        let limbs = Limbs { arms: ARM * s * (arms[0] + arms[1]), legs: LEG * s * legs[0].max(legs[1]) };
        let shoulder = body.feet.y + 1.43 * (1.0 - 0.32 * low);
        let (how, work) = c.step(body, g.mass, &limbs, shoulder, dt);
        // Arms turn food into work worse than legs, and tire sooner.
        g.effort.spend(work * 2.5);
        let (waits, jump) = (c.time <= 0.0, std::mem::take(&mut c.jump));
        let (holds, over, on_top, high, held) = (c.holds, c.over, c.on_top, c.edge.y - body.feet.y, c.held);
        if let (true, Some(w)) = (holds, who) {
            // Weight on a wounded arm: that is how one finds out.
            let v = &mut self.folk.all[w].vitals;
            let hurt = (1.0 - arms[0]).max(1.0 - arms[1]);
            if hurt > 0.15 {
                v.agony = (v.agony + hurt * 2.0 * dt).min(1.2);
            }
        }
        match how {
            Climbing::Going => {}
            Climbing::Over => g.climb = None,
            Climbing::Slipped => {
                let weak = arms[0].min(arms[1]).min(legs[0].max(legs[1]));
                g.failed = Some(if !held && high > 1.0 { Fail::High } else if weak < 0.75 { Fail::Hurt } else if s < 0.9 { Fail::Tired } else if g.mass > 115.0 { Fail::Heavy } else { Fail::High });
                g.climb = None;
            }
        }
        Some((if on_top { over * 2.2 } else if waits { over * 3.0 } else { ZERO }, if waits || jump { 0.0 } else { 1.35 }, jump))
    }

    /// What moving costs: running with a load, and holding oneself low.
    pub(crate) fn tire(&self, who: Option<usize>, body: &Walker, g: &mut Going, low: f64, dt: f64) {
        let supply = who.map_or(1.0, |w| {
            let (v, plan) = (&self.folk.all[w].vitals, &self.folk.all[w].plan);
            (v.pressure(plan) * v.oxygen * v.ails.breath).clamp(0.0, 1.0)
        });
        let pace = v3(body.speed.x, 0.0, body.speed.z).length();
        let moves = if body.grounded { g.mass * pace * STRIDE } else { 0.0 };
        g.effort.spend((moves + 60.0 * low.min(1.3)) * dt);
        g.effort.rest(supply, dt);
    }

    /// Too hard a push for the legs to catch.
    pub(crate) fn topples(&self, who: usize) -> bool {
        let f = &self.folk.all[who];
        let legs = f.vitals.carry();
        let able = legs[0].min(legs[1]) * (1.0 - 0.4 * f.vitals.ails.reels) * if f.vitals.stunned > 0.3 { 0.6 } else { 1.0 };
        f.down < 0.5 && f.body.grounded && f.body.unsteady(0.92 - 0.42 * f.low.min(1.3)) > REACH * (0.4 + 0.6 * able)
    }

    /// How low somebody must stay here because of what is above the head.
    pub(crate) fn roof(&self, feet: V3) -> f64 {
        let free = self.scene.look(feet + UP * 0.95, UP, 0.85).map_or(1.8, |l| l.0 + 0.95);
        ((1.0 - free / 1.78) / 0.32).clamp(0.0, 1.3)
    }
}

