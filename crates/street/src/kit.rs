//! What fighters carry: magazines, hot barrels, jams, weapons that get hit, and
//! weapons that lie on the ground.

use crate::{folk::{Shout, UP}, scene::SolidId, world::{Event, Fate, Happening, World, TICK}};
use mechanics::{chance::Chance, loose::Body, math::exp, pierce::Piece, carve::Shape, space::{v3, Turn, V3, ZERO}, vitals::between};

const AIR_WARMTH: f64 = 20.0;
/// A barrel loses its heat this slowly (seconds).
const COOLS: f64 = 240.0;
/// Above this many degrees rounds start to stick, and at the second one often.
const TOO_HOT: (f64, f64) = (190.0, 330.0);
const RELOAD: f64 = 2.6;
const CLEAR: f64 = 1.7;
const SWAP: f64 = 0.7;

/// One weapon in somebody's hands or holster.
#[derive(Clone, Copy, Debug)]
pub struct Arm {
    pub gun: usize,
    pub load: usize,
    /// Rounds in the magazine now, and full magazines left.
    pub rounds: u32,
    pub spares: u32,
    /// Degrees of the barrel.
    pub warm: f64,
    pub jammed: bool,
    /// Shot to pieces: it will never fire again.
    pub broken: bool,
}

/// A weapon on the ground.
#[derive(Clone, Copy, Debug)]
pub struct Lying {
    pub body: usize,
    pub arm: Arm,
}

/// What the hands are busy with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Busy {
    Reload,
    Clear,
    Swap(usize),
}

impl World {
    /// Weapons as things on the ground: a few plain blocks.
    pub(crate) fn weapon_forms(&mut self) -> Result<(), String> {
        let steel = self.scene.stuff_id("dark steel")?;
        for g in &self.guns {
            let r = g.reach;
            let long = (r * 0.95).min(0.88);
            let blocks = [
                (v3(-0.012, -0.012, -0.5 * long), v3(0.012, 0.012, -0.05 * long)),
                (v3(-0.02, -0.035, -0.05 * long), v3(0.02, 0.025, 0.28 * long)),
                (v3(-0.015, -0.17, 0.02 * long), v3(0.015, -0.035, 0.02 * long + 0.055)),
                (v3(-0.018, -0.05, 0.28 * long), v3(0.018, 0.015, 0.5 * long)),
            ];
            let mut p: Vec<Piece> = blocks.into_iter().map(|(a, b)| Piece::new(Shape::cuboid(a, b))).collect();
            p.iter_mut().flat_map(|p| &mut p.change().faces).for_each(|f| f.raw = false);
            let form = self.scene.add_form(steel, p);
            self.folk.lying_forms.push(form);
        }
        Ok(())
    }

    pub fn held(&self, who: usize) -> Option<&Arm> {
        let f = self.folk.all.get(who)?;
        f.arms.get(f.held)
    }

    /// Can this one pull the trigger now?
    pub fn ready(&self, who: usize) -> bool {
        let f = &self.folk.all[who];
        f.armed && f.resolve.broken.is_none() && self.held(who).is_some_and(|a| a.rounds > 0 && !a.jammed && !a.broken) && f.busy.is_none() && f.going.climb.is_none() && f.aids.is_none() && f.toss.is_none() && f.clutch <= 0.0 && !f.limp && f.vitals.awake
            && (f.holds(0) || f.holds(1))
    }

    /// One round out of the magazine. False: it did not fire.
    pub fn use_round(&mut self, who: usize) -> bool {
        let f = &mut self.folk.all[who];
        let Some(a) = f.arms.get_mut(f.held) else { return false };
        if a.rounds == 0 || a.jammed || a.broken {
            return false;
        }
        a.rounds -= 1;
        let g = &self.guns[a.gun];
        a.warm += g.heat;
        let hot = ((a.warm - TOO_HOT.0) / (TOO_HOT.1 - TOO_HOT.0)).clamp(0.0, 1.5);
        let mut luck = Chance::new(self.time ^ (who as u64) << 48 ^ 0x4a);
        if luck.next() < g.jams + 0.12 * hot * hot {
            // This one still leaves; the next one sticks.
            a.jammed = true;
            self.events.push(Event { what: Happening::Jammed, at: f.shoulder, way: f.barrel, size: a.warm, stuff: self.soil, solid: None });
        }
        true
    }

    /// Changes the magazine, or clears the weapon when it is jammed.
    pub fn reload(&mut self, who: usize) {
        let Some(&a) = self.held(who) else { return };
        let full = self.guns[a.gun].magazine;
        let f = &mut self.folk.all[who];
        if f.busy.is_some() || !f.vitals.awake || a.broken || !f.armed {
            return;
        }
        // One hand takes three times as long, and pain slows everything.
        let hands = 1.0 + 2.0 * (1.0 - f.vitals.arms[0].min(f.vitals.arms[1]));
        // New magazines go in crooked or fall when the hands shake.
        let fumbles = who > 0 && Chance::new(self.time ^ (who as u64) << 23).next() < 0.3 * f.clumsy().min(2.0);
        let slow = f.heavy() * hands * if fumbles { 1.6 } else { 1.0 };
        if a.jammed {
            f.busy = Some((Busy::Clear, CLEAR * slow));
        } else if a.rounds < full && a.spares > 0 {
            f.busy = Some((Busy::Reload, RELOAD * slow));
            if who > 0 {
                self.say(who, Shout::Reload);
            }
        } else {
            return;
        }
        self.events.push(Event { what: Happening::Handled, at: self.folk.all[who].shoulder, way: UP, size: who as f64, stuff: self.soil, solid: None });
    }

    /// The other weapon: from hand to holster and back.
    pub fn swap(&mut self, who: usize, to: usize) {
        let f = &mut self.folk.all[who];
        if to < f.arms.len() && to != f.held && f.vitals.awake && f.armed {
            f.busy = Some((Busy::Swap(to), SWAP * f.heavy()));
        }
    }

    /// A weapon is held by hands, and only while they work. Without both of them it
    /// falls. When the hand at the grip fails, the other one may still have it.
    fn mind_hands(&mut self, who: usize) {
        let f = &mut self.folk.all[who];
        if !f.vitals.awake || f.cramp > self.time {
            return;
        }
        let holds = [f.holds(0), f.holds(1)];
        if holds[f.hand] || !f.armed {
            // A hand that works again, or a new weapon in the better one.
            if f.armed && f.hand == 0 && holds[1] {
                f.hand = 1;
            }
            f.armed = !f.arms.is_empty() && (holds[0] || holds[1]);
            return;
        }
        let other = 1 - f.hand;
        let long = !self.guns[f.gun].single;
        let keeps = holds[other] && long && Chance::new(self.time ^ (who as u64) << 20).next() < 0.45;
        f.hand = other;
        if !keeps {
            self.drop_weapon(who);
            let f = &mut self.folk.all[who];
            if f.armed {
                f.busy = Some((Busy::Swap(f.held), SWAP * f.heavy()));
            }
        }
    }

    /// Something makes all muscles of this body pull at once. Whoever had a finger on
    /// the trigger may hold it, with this chance.
    pub(crate) fn clench(&mut self, who: usize, chance: f64) {
        let now = self.time;
        let f = &mut self.folk.all[who];
        let mut luck = Chance::new(now ^ (who as u64) << 36 ^ 0xc1);
        let ready = if who == 0 { self.player.trigger || now < self.player.ready_at + 1_200_000 } else { f.mind.fires || now < f.mind.shoot_at + 1_200_000 && f.mind.shoot_at > 0 };
        if chance <= 0.0 || !f.armed || !ready || f.cramp > now || luck.next() > chance {
            return;
        }
        f.busy = None;
        f.cramp = now + ((0.4 + 2.2 * luck.next()) * 1e6) as u64;
        f.mind.shoot_at = now + 30 * TICK;
    }

    /// The weapon fires until the cramp is over or the magazine empty, wherever the
    /// arm points while the body falls. Its kick throws the arm about.
    pub(crate) fn fire_cramped(&mut self, who: usize) {
        let now = self.time;
        let f = &self.folk.all[who];
        if f.cramp == 0 {
            return;
        }
        let (gun, load, limp) = (f.gun, f.load, f.limp);
        let g = &self.guns[gun];
        let (reach, cycle, grip, sidearm) = (g.reach, g.cycle, g.grips.0, g.single);
        let arm = 5 + f.hand;
        let gone = !f.vitals.there[arm] || f.arms.is_empty();
        if gone || now >= f.cramp || f.arms.get(f.held).is_some_and(|a| a.rounds == 0 || a.jammed || a.broken) {
            let f = &mut self.folk.all[who];
            f.cramp = 0;
            f.mind.shoot_at = now;
            if !gone && !(f.vitals.awake && (f.holds(0) || f.holds(1))) {
                self.drop_weapon(who);
            }
            return;
        }
        if limp {
            // It points where the forearm does.
            let p = &self.folk.plan.parts[arm];
            let (hand, elbow) = (self.on_body(who, arm, p.end), self.on_body(who, arm, p.joint));
            let way = (hand - elbow).unit();
            let up = mechanics::space::side(way).cross(way);
            let up = if up.y < 0.0 { up * -1.0 } else { up };
            let f = &mut self.folk.all[who];
            f.barrel = way;
            f.shoulder = hand - way * (grip.0 + reach) - up * grip.1;
        }
        let f = &self.folk.all[who];
        if now < f.mind.shoot_at {
            return;
        }
        // A single shot needs the finger to let go in between. A cramp does not, but
        // half of the time the finger twitches, at any moment.
        let single = sidearm || who == 0 && !self.player.automatic;
        let mut luck = Chance::new(now ^ (who as u64) << 36 ^ 0x5e);
        let (barrel, muzzle) = (f.barrel, f.shoulder + f.barrel * reach);
        self.folk.all[who].mind.shoot_at = if !single { now + cycle } else if luck.next() < 0.5 { u64::MAX / 2 } else { now + cycle + (luck.next() * 800.0) as u64 * TICK };
        if !self.use_round(who) {
            return;
        }
        let kicks = self.let_fly(Some(who), muzzle, barrel, gun, load);
        let f = &mut self.folk.all[who];
        if limp {
            let push: f64 = kicks.iter().map(|k| k.1).sum();
            if let Some(b) = self.scene.solids[f.mains[arm].0].body {
                self.loose.bodies[b].push(muzzle - barrel * (reach * 0.8), barrel * -push);
            }
        } else if who > 0 {
            f.kicks.extend(kicks);
        } else {
            self.player.kicks.extend(kicks);
        }
    }

    /// Hands, heat, and what is finished.
    pub(crate) fn handle(&mut self, who: usize, dt: f64) {
        self.mind_hands(who);
        let f = &mut self.folk.all[who];
        for a in &mut f.arms {
            a.warm += (AIR_WARMTH - a.warm) * (dt / COOLS);
        }
        let Some((what, left)) = &mut f.busy else { return };
        *left -= dt;
        if *left > 0.0 {
            return;
        }
        let what = *what;
        f.busy = None;
        match (what, f.arms.get_mut(f.held)) {
            (Busy::Reload, Some(a)) => {
                a.rounds = self.guns[a.gun].magazine;
                a.spares -= 1;
            }
            (Busy::Clear, Some(a)) => {
                a.jammed = false;
                a.rounds = a.rounds.saturating_sub(1);
            }
            (Busy::Swap(n), _) => f.held = n,
            _ => {}
        }
        self.show_arm(who);
    }

    /// Everything that follows from which weapon is in the hands.
    pub(crate) fn show_arm(&mut self, who: usize) {
        let f = &mut self.folk.all[who];
        f.held = f.held.min(f.arms.len().saturating_sub(1));
        f.armed = !f.arms.is_empty() && (f.holds(0) || f.holds(1));
        if let Some(a) = f.arms.get(f.held) {
            (f.gun, f.load) = (a.gun, a.load);
        }
        if who == 0 {
            self.gun = f.gun;
            self.guns[f.gun].loaded = f.load;
        }
    }

    /// The weapon falls out of the hands.
    pub(crate) fn drop_weapon(&mut self, who: usize) {
        let f = &mut self.folk.all[who];
        if f.arms.is_empty() {
            return;
        }
        let arm = f.arms.remove(f.held);
        f.busy = None;
        let (at, way, speed) = (f.shoulder + f.barrel * 0.35, f.barrel, f.body.speed);
        f.held = 0;
        self.show_arm(who);
        let id = self.scene.add("weapon", self.folk.lying_forms[arm.gun], ZERO);
        self.scene.solids[id.0].grounded = false;
        let w = self.scene.weigh(id);
        let mut b = Body::new(vec![id.0 as u32], w, &self.scene);
        b.keep = true;
        b.put(at, speed + v3(0.0, 0.4, 0.0), v3(way.z, 0.6, -way.x) * 2.0);
        b.turn = Turn::about(UP, mechanics::math::angle_of(-way.x, -way.z));
        b.table = b.turn.table();
        let n = self.loose.add(b);
        self.scene.solids[id.0].body = Some(n);
        self.moved_to.push((n, id));
        self.touch_up(id);
        self.folk.lying.push(Lying { body: n, arm });
        self.events.push(Event { what: Happening::Dropped, at, way, size: arm.gun as f64, stuff: self.soil, solid: None });
    }

    /// The nearest weapon on the ground that still works and has rounds.
    pub fn lying_near(&self, at: V3, reach: f64) -> Option<usize> {
        self.folk.lying.iter().enumerate().filter(|(_, l)| self.loose.bodies[l.body].alive && !l.arm.broken)
            .map(|(i, l)| ((self.loose.bodies[l.body].at - at).length(), i)).filter(|l| l.0 < reach)
            .min_by(|a, b| a.0.total_cmp(&b.0)).map(|l| l.1)
    }

    /// Takes a weapon off the ground. The same sort: only its magazines.
    pub fn pick_up(&mut self, who: usize, lying: usize) {
        let l = self.folk.lying[lying];
        let feet = self.folk.all[who].body.feet;
        if !self.loose.bodies[l.body].alive || (self.loose.bodies[l.body].at - feet).length() > 2.2 {
            return;
        }
        let have = self.folk.all[who].arms.iter().position(|a| a.gun == l.arm.gun && !a.broken);
        if let Some(n) = have {
            self.folk.all[who].arms[n].spares += l.arm.spares + (l.arm.rounds > 5) as u32;
        } else {
            // Two weapons at most: a broken one goes first, then the one in the hands.
            let f = &mut self.folk.all[who];
            if let Some(b) = f.arms.iter().position(|a| a.broken) {
                f.held = b;
            }
            if f.arms.len() > 1 || f.arms.iter().any(|a| a.broken) {
                self.drop_weapon(who);
            }
            let f = &mut self.folk.all[who];
            f.arms.insert(0, l.arm);
            f.held = 0;
            f.busy = Some((Busy::Swap(0), SWAP));
        }
        self.show_arm(who);
        self.loose.bodies[l.body].alive = false;
        for p in self.loose.bodies[l.body].parts.clone() {
            self.vanish(SolidId(p as usize));
        }
        self.events.push(Event { what: Happening::Handled, at: feet + UP, way: UP, size: who as f64, stuff: self.soil, solid: None });
    }

    /// Bullets and fragments that cross a weapon in somebody's hands damage it.
    pub(crate) fn hit_weapons(&mut self) {
        for n in 0..self.live.len() {
            let i = self.live[n];
            let b = &self.bullets[i];
            if b.fate != Fate::Flying {
                continue;
            }
            let joules = self.energy(b);
            if joules < 60.0 {
                continue;
            }
            let (from, to, by) = (b.t.at - b.t.speed * (TICK as f64 * 1e-6), b.t.at, b.by);
            for who in 0..self.folk.all.len() {
                let f = &self.folk.all[who];
                if by == Some(who) || !f.armed || (f.shoulder - to).length() > 2.5 {
                    continue;
                }
                let reach = self.guns[f.gun].reach;
                let (a, z) = (f.shoulder + f.barrel * (reach * 0.15), f.shoulder + f.barrel * reach);
                if between(from, to, a, z) > 0.026 {
                    continue;
                }
                let f = &mut self.folk.all[who];
                let Some(arm) = f.arms.get_mut(f.held) else { continue };
                arm.jammed = true;
                arm.broken |= joules > 350.0;
                let broken = arm.broken;
                let (at, way) = (f.shoulder + f.barrel * (reach * 0.5), -self.bullets[i].t.speed.unit());
                let t = &mut self.bullets[i].t;
                t.speed = t.speed * 0.55 + UP * (0.1 * t.speed.length());
                self.bullets[i].upset = true;
                self.events.push(Event { what: Happening::Clang, at, way, size: if broken { 1.0 } else { 0.0 }, stuff: self.soil, solid: None });
                break;
            }
        }
    }

    /// Glow of a barrel, 0 to 1: only very hot ones.
    pub fn glow(&self, who: usize) -> f64 {
        self.held(who).map_or(0.0, |a| 1.0 - exp(-(a.warm - 300.0).max(0.0) / 200.0))
    }
}
