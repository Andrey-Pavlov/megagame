//! Picking up a live grenade and throwing it away again, or kicking it, or trying to.
//! The fuse burns on all the time. The hand has to get there by its muscles and close
//! around it; a kick is the real foot that hits it, and where it meets it decides where
//! it goes. A grenade of one's own is thrown by the same arm: held back while one aims,
//! put away again, or cooked, which nobody can undo.

use crate::{folk::{Shout, UP}, world::World};
use mechanics::{chance::Chance, flight::GRAVITY, math::sin_cos, space::{v3, Turn, V3, ZERO}, tactics::throw_angle};

/// How far somebody can bend and step for it (m).
pub(crate) const REACH: f64 = 1.45;
/// The body has to come this close before the hand gets there.
pub(crate) const BENT: f64 = 0.42;
/// The other foot stands this far from what is kicked.
const BESIDE: f64 = 0.26;
/// Seconds the fingers need to close around it, and the arm to swing, for a fresh person.
const GRIP: f64 = 0.20;
const SWING: f64 = 0.42;
/// Seconds to take one out and pull the pin.
const DRAW: f64 = 0.55;
/// How far off a calm, fresh throw goes: sideways and up (radians), and in speed.
const OFF: f64 = 0.022;
const UNEVEN: f64 = 0.035;
/// The palm is this close when the fingers can close (m).
const CLOSE: f64 = 0.17;
/// Nobody keeps reaching for longer than this.
const PATIENCE: f64 = 3.0;
/// A hurried kick: the leg goes back, then forward (s), and what of it hits (kg).
const BACK: f64 = 0.17;
const FORTH: f64 = 0.24;
const FOOT: f64 = 2.5;
/// How far away something can lie for a kick (m), and how far off the foot comes (m).
pub(crate) const KICK: f64 = 1.15;
const ASKEW: f64 = 0.022;

#[derive(Clone, Copy, Debug)]
pub struct Toss {
    /// The grenade, as a loose body.
    pub body: usize,
    /// Seconds since it began, and since the fingers touched it or the swing began.
    pub seconds: f64,
    pub part: f64,
    /// It is in the hand now.
    pub held: bool,
    pub hand: usize,
    /// Where it should go.
    pub goal: V3,
    /// One's own: the lever is still held, so nothing burns yet.
    pub safe: bool,
    /// The arm waits behind the shoulder, and since how long (s).
    pub waits: bool,
    pub steady: f64,
    /// The lever goes as soon as the pin is out.
    pub cook: bool,
}

/// A leg that swings at something on the ground.
#[derive(Clone, Copy, Debug)]
pub struct Kick {
    pub leg: usize,
    pub seconds: f64,
    /// Seconds to bring the leg back, and to swing it.
    pub back: f64,
    pub forth: f64,
    pub way: V3,
    /// What is aimed at, and by how much that fails.
    pub at: Option<usize>,
    pub miss: V3,
    /// Where the foot was a moment ago.
    pub was: Option<V3>,
    /// The leg comes forward, and it met something.
    pub swings: bool,
    pub hit: bool,
}

impl World {
    /// The burning grenade within reach of this one, and the seconds it has left.
    pub fn live_grenade(&self, at: V3, reach: f64) -> Option<(usize, f64)> {
        self.fuses.iter().filter(|f| !self.folk.all.iter().any(|o| o.toss.is_some_and(|t| t.body == f.body)))
            .map(|f| ((self.loose.bodies[f.body].at - at).length(), f))
            .filter(|f| f.0 < reach).min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, f)| (f.body, f.ends.saturating_sub(self.time) as f64 * 1e-6))
    }

    /// Seconds this one needs from now until the grenade leaves the hand.
    pub(crate) fn toss_time(&self, who: usize) -> f64 {
        (0.45 + GRIP + SWING) * self.folk.all[who].heavy()
    }

    /// Tries to pick it up. False: nothing in reach, or no hand for it.
    pub(crate) fn start_toss(&mut self, who: usize) -> bool {
        let f = &self.folk.all[who];
        if f.toss.is_some() {
            return true;
        }
        // The hand that does not hold the grip, if it works.
        let Some(hand) = [1 - f.hand, f.hand].into_iter().find(|&k| f.holds(k)) else { return false };
        if !f.vitals.awake || f.limp || f.resolve.broken.is_some() || f.rising.is_some() || f.kick.is_some() {
            return false;
        }
        let Some((body, _)) = self.live_grenade(f.body.feet, REACH) else { return false };
        // Whoever reaches for it takes care not to push it away first.
        let b = &mut self.loose.bodies[body];
        if b.group == 0 {
            b.group = who as u32 + 1;
        }
        let f = &mut self.folk.all[who];
        (f.busy, f.aids) = (None, None);
        f.toss = Some(Toss { body, seconds: 0.0, part: 0.0, held: false, hand, goal: ZERO, safe: false, waits: false, steady: 0.0, cook: false });
        true
    }

    /// Where the body has to go to get its hand or its foot on it, and how low.
    pub(crate) fn lunge(&self, who: usize) -> Option<(V3, f64)> {
        let f = &self.folk.all[who];
        let (body, near, low, top) = match (f.toss.filter(|t| !t.held), f.kick) {
            (Some(t), _) => (t.body, BENT, 1.8, 2.6),
            (_, Some(k)) if !k.hit => (k.at?, BESIDE, 0.35, 3.4),
            _ => return None,
        };
        let to = self.loose.bodies[body].at - f.body.feet;
        let to = v3(to.x, 0.0, to.z);
        let way = if to.length() > near { to.unit() * ((to.length() - near) * 7.0).min(top) * f.vitals.pace() } else { ZERO };
        Some((way, low))
    }

    pub(crate) fn toss_on(&mut self, who: usize, dt: f64) {
        let Some(mut t) = self.folk.all[who].toss else { return };
        let f = &self.folk.all[who];
        let gone = !t.safe && !self.fuses.iter().any(|x| x.body == t.body);
        let able = f.vitals.awake && !f.limp && f.holds(t.hand);
        let at = self.loose.bodies[t.body].at;
        t.seconds += dt;
        if gone || !able || !t.held && ((at - f.body.feet).length() > REACH + 0.5 || t.seconds > PATIENCE) {
            if t.held && self.loose.bodies[t.body].alive {
                // It falls out of the hand, and the lever flies off.
                self.loose.bodies[t.body].release();
                if t.safe && t.part > 0.0 {
                    self.light(t.body);
                }
            }
            self.folk.all[who].toss = None;
            return;
        }
        let arm = 5 + t.hand;
        let palm = self.on_body(who, arm, self.folk.all[who].plan.parts[arm].end);
        let (heavy, feet) = (f.heavy(), f.body.feet);
        if !t.held {
            // Only fingers that are there can close.
            t.part = if (palm - at).length() < CLOSE { t.part + dt / heavy } else { 0.0 };
            if t.part > GRIP {
                let mut luck = Chance::new(self.time ^ (who as u64) << 30 ^ 0x70);
                let slips = luck.next() < 0.04 * f.vitals.shaking() * f.unsettled();
                t.part = 0.0;
                if slips {
                    // Out of the fingers again.
                    let b = &mut self.loose.bodies[t.body];
                    b.push(b.at, v3(luck.bell(), 0.8, luck.bell()) * (0.5 * b.mass));
                } else {
                    t.held = true;
                    t.goal = if who == 0 { f.body.feet + self.view().look * 12.0 } else { self.way_out(who) };
                    let b = &mut self.loose.bodies[t.body];
                    // It no longer gets in the way of the arm that throws it.
                    (b.led, b.group) = (true, who as u32 + 1);
                }
            }
            self.folk.all[who].toss = Some(t);
            return;
        }
        self.loose.bodies[t.body].lead(palm, Turn::NONE, dt);
        t.part += dt / heavy;
        if t.safe && t.cook && t.part > 0.0 {
            self.light(t.body);
            t.safe = false;
        }
        if t.waits {
            t.part = t.part.min(0.45 * SWING);
            t.steady += dt;
        }
        if who == 0 && t.part < 0.5 * SWING && self.time % 48_000 == 0 {
            t.goal = self.aim_arc(palm);
        }
        // It leaves the hand when the arm has come over the shoulder to the front.
        let way = (t.goal - feet).cross(UP).cross(UP).unit() * -1.0;
        let top = self.on_body(who, 3 + t.hand, self.folk.all[who].plan.parts[3 + t.hand].joint);
        let over = t.part > 0.55 * SWING && (palm - top).dot(way) > 0.20 && palm.y > top.y - 0.15;
        if !over && t.part < 1.6 * SWING {
            self.folk.all[who].toss = Some(t);
            return;
        }
        self.folk.all[who].toss = None;
        if t.safe {
            self.light(t.body);
        }
        let speed = if who == 0 { self.player_throw(palm, t.goal, t.steady) } else { self.aim_throw(who, t.goal) };
        // Not through a wall that the hand is in.
        let to = palm - top;
        let palm = self.look_past(top, to.unit(), to.length() + 0.05, who as u32 + 1).map_or(palm, |l| top + to.unit() * (l.0 - 0.07).max(0.0));
        let b = &mut self.loose.bodies[t.body];
        b.led = false;
        b.put(palm, speed, speed.unit().cross(UP).unit() * -9.0);
        b.wake();
        if who > 0 {
            self.say(who, Shout::Throwing);
        }
    }

    /// Where the hand should be while it throws: back over the shoulder, then to the front.
    pub(crate) fn throwing_hand(t: &Toss, feet: V3, top: V3) -> V3 {
        let way = (t.goal - feet).cross(UP).cross(UP).unit() * -1.0;
        if t.part < 0.5 * SWING {
            top + UP * 0.30 - way * 0.38
        } else {
            top + UP * 0.28 + way * 0.52
        }
    }

    /// Swings a leg at whatever lies in front. False: these legs can't.
    pub(crate) fn start_kick(&mut self, who: usize) -> bool {
        let f = &self.folk.all[who];
        if f.kick.is_some() {
            return true;
        }
        let ready = f.vitals.awake && !f.limp && f.rising.is_none() && f.toss.is_none() && f.resolve.broken.is_none() && f.down < 0.2 && f.body.grounded;
        let (sy, cy) = sin_cos(f.yaw);
        let (ahead, right) = (v3(-sy, 0.0, -cy), v3(cy, 0.0, -sy));
        // What lies nearest in front, a live grenade before anything else.
        let feet = f.body.feet;
        let found = self.loose.bodies.iter().enumerate().filter(|(_, b)| b.alive && !b.led && b.at.y < feet.y + 0.5 && b.at.y > feet.y - 0.3 && b.mass > 0.05)
            .filter_map(|(i, b)| {
                let to = v3(b.at.x - feet.x, 0.0, b.at.z - feet.z);
                let live = self.fuses.iter().any(|x| x.body == i);
                (to.length() < KICK && to.dot(ahead) > 0.35 * to.length()).then_some((!live, to.length(), i))
                    .filter(|f| !f.0 || b.group != who as u32 + 1)
            }).min_by(|a, b| (a.0, a.1).partial_cmp(&(b.0, b.1)).unwrap()).map(|f| f.2);
        let to = found.map_or(ahead, |i| {
            let to = self.loose.bodies[i].at - feet;
            v3(to.x, 0.0, to.z).unit()
        });
        // One leg kicks, and the other one carries everything.
        let near = usize::from(to.dot(right) >= 0.0);
        let Some(leg) = [near, 1 - near].into_iter().find(|&k| f.vitals.legs[k] > 0.35 && f.vitals.legs[1 - k] > 0.5) else { return false };
        if !ready {
            return false;
        }
        if let Some(b) = found.map(|i| &mut self.loose.bodies[i]).filter(|b| b.group == 0) {
            // Only the boot counts, not every knock of the leg on the way.
            b.group = who as u32 + 1;
        }
        let f = &self.folk.all[who];
        let mut luck = Chance::new(self.time ^ (who as u64) << 36 ^ 0x1eb);
        let askew = ASKEW * f.vitals.shaking() * f.unsettled();
        let heavy = f.heavy();
        let kick = Kick {
            leg, seconds: 0.0, back: BACK * heavy, forth: FORTH * heavy, way: to, at: found,
            miss: v3(luck.bell(), 0.6 * luck.bell() - 0.5, luck.bell()) * askew, was: None, swings: false, hit: false,
        };
        let f = &mut self.folk.all[who];
        (f.busy, f.aids, f.kick) = (None, None, Some(kick));
        f.going.effort.spend(120.0);
        true
    }

    /// Where the kicking foot should be now, seen from the feet.
    pub(crate) fn kicking_foot(&self, k: &Kick, feet: V3) -> V3 {
        let level = k.at.map_or(0.10, |i| self.loose.bodies[i].at.y - feet.y).clamp(0.05, 0.5);
        if !k.swings {
            feet - k.way * 0.42 + UP * 0.32
        } else if k.hit {
            feet + k.way * 0.75 + UP * 0.45
        } else {
            // Through it, not up to it.
            let at = k.at.map_or(feet + k.way * 0.6 + UP * level, |i| self.loose.bodies[i].at + k.miss);
            at + k.way * 0.12 + UP * 0.01
        }
    }

    pub(crate) fn kick_on(&mut self, who: usize, dt: f64) {
        let Some(mut k) = self.folk.all[who].kick else { return };
        let f = &self.folk.all[who];
        k.seconds += dt;
        if !k.swings {
            // Next to it first, with the leg already back.
            let far = k.at.map_or(0.0, |i| {
                let to = self.loose.bodies[i].at - f.body.feet;
                v3(to.x, 0.0, to.z).length()
            });
            if k.seconds > k.back && (far < BESIDE + 0.16 || k.seconds > k.back + 0.45) {
                (k.swings, k.seconds) = (true, 0.0);
            }
        }
        if k.swings && k.seconds > k.forth * 1.5 || f.limp || !f.vitals.awake {
            self.folk.all[who].kick = None;
            return;
        }
        let shin = 9 + k.leg;
        // Kicks go with the toe cap.
        let foot = if self.folk.plan.parts.len() > 11 + k.leg { 11 + k.leg } else { shin };
        let toe = self.on_body(who, foot, self.folk.all[who].plan.parts[foot].end);
        let quick = k.was.map_or(ZERO, |w| (toe - w) * (1.0 / dt));
        if k.swings && !k.hit && quick.dot(k.way) > 0.5 {
            let was = k.was.unwrap_or(toe);
            let met = (0..self.loose.bodies.len()).filter(|&i| {
                let b = &self.loose.bodies[i];
                b.alive && !b.led && (b.group != who as u32 + 1 || k.at == Some(i)) && b.mass > 0.05 && (b.at - toe).length() < b.reach + 0.5
            }).find_map(|i| {
                let b = &self.loose.bodies[i];
                // The nearest the foot came to it on its way.
                let way = toe - was;
                let t = ((b.at - was).dot(way) / way.dot(way).max(1e-9)).clamp(0.0, 1.0);
                let at = was + way * t;
                let edge = at.max(b.low).min(b.high);
                ((edge - at).length() < 0.075).then_some((i, at, edge))
            });
            if let Some((i, at, edge)) = met {
                k.hit = true;
                let b = &mut self.loose.bodies[i];
                // Off the side of the boot it goes to the side. The ground holds it up.
                let out = b.at + k.miss * 1.5 - at;
                let out = out.unit();
                // The boot is broad and flat in front, so most of it goes forward.
                let out = (v3(out.x, (out.y * 0.5).max(0.03), out.z) * 0.55 + k.way).unit();
                let hits = (quick - b.speed).dot(out).max(0.0);
                let push = 1.35 * hits * FOOT * b.mass / (FOOT + b.mass);
                b.push(edge, out * push);
                let f = &mut self.folk.all[who];
                f.muscles.hit(&f.frame, shin, at, out * -push);
            }
        }
        k.was = Some(toe);
        self.folk.all[who].kick = Some(k);
    }

    /// The lever flies off and the fuse burns. No two burn equally long.
    pub(crate) fn light(&mut self, body: usize) {
        let burns = self.grenade.fuse + self.grenade.spread * Chance::new(self.time ^ 0xf05e ^ (body as u64) << 20).next();
        self.fuses.push(crate::arms::Fuse { body, lit: self.time, ends: self.time + (burns * 1e3) as u64 * crate::world::TICK });
    }

    /// Takes one of one's own. `waits`: the arm stays back until it is told to throw.
    pub(crate) fn take_out(&mut self, who: usize, goal: V3, waits: bool) -> bool {
        let f = &self.folk.all[who];
        let Some(hand) = [1 - f.hand, f.hand].into_iter().find(|&k| f.holds(k)) else { return false };
        if f.mind.grenades == 0 || !f.vitals.awake || f.limp || f.resolve.broken.is_some() || f.toss.is_some() || f.kick.is_some() {
            return false;
        }
        let arm = 5 + hand;
        let palm = self.on_body(who, arm, self.folk.all[who].plan.parts[arm].end);
        let body = self.new_grenade(palm);
        let b = &mut self.loose.bodies[body];
        (b.led, b.group) = (true, who as u32 + 1);
        let f = &mut self.folk.all[who];
        f.mind.grenades -= 1;
        (f.busy, f.aids) = (None, None);
        f.toss = Some(Toss { body, seconds: 0.0, part: -DRAW, held: true, hand, goal, safe: true, waits, steady: 0.0, cook: false });
        true
    }

    /// The pin goes back in, as long as the lever was never let go, also when the arm
    /// already swings. Who still reaches for a burning one leaves it where it is.
    pub(crate) fn put_away(&mut self, who: usize) {
        let Some(t) = self.folk.all[who].toss.filter(|t| t.safe || !t.held) else { return };
        if !t.held {
            self.folk.all[who].toss = None;
            return;
        }
        let b = &mut self.loose.bodies[t.body];
        b.alive = false;
        for p in b.parts.clone() {
            self.vanish(crate::scene::SolidId(p as usize));
        }
        let f = &mut self.folk.all[who];
        f.toss = None;
        f.mind.grenades += 1;
        if who == 0 {
            self.arc.clear();
        }
    }

    /// The grenade key: 1 pressed, 0 let go, 2 lets the lever go, 3 puts it away.
    pub(crate) fn grenade_key(&mut self, what: u8) {
        if self.folk.all.is_empty() {
            if what == 1 {
                self.throw();
            }
            return;
        }
        match what {
            1 => {
                if !self.start_toss(0) {
                    self.take_out(0, self.player.body.feet, true);
                }
            }
            3 => self.put_away(0),
            _ => {
                if let Some(t) = self.folk.all[0].toss.as_mut() {
                    (t.waits, t.cook) = (t.waits && what != 0, t.cook || what == 2);
                }
            }
        }
    }

    /// The flat way through the air from here to there, or as far as the arm can.
    pub fn arc(from: V3, goal: V3, most: f64) -> V3 {
        let to = goal - from;
        let far = (to.x * to.x + to.z * to.z).sqrt().max(0.3);
        let way = v3(to.x / far, 0.0, to.z / far);
        // The least speed that gets there, and a bit more: then it flies flat.
        let need = (GRAVITY * (to.y + (to.y * to.y + far * far).sqrt())).sqrt() * 1.15;
        let quick = need.max(4.0).min(most);
        let (s, c) = sin_cos(throw_angle(quick, far, to.y, GRAVITY).unwrap_or(0.75));
        (way * c + UP * s) * quick
    }

    /// Follows a throw through the air until it touches something. True: it got there.
    fn fly(&self, from: V3, speed: V3, goal: V3, trail: &mut Vec<V3>) -> bool {
        trail.clear();
        trail.push(from);
        let (mut at, mut speed) = (from, speed);
        let step = 0.07;
        for _ in 0..50 {
            let next = at + speed * step - UP * (0.5 * GRAVITY * step * step);
            let way = next - at;
            let far = way.length();
            if let Some((d, _)) = self.look_past(at, way * (1.0 / far), far + 0.05, 1) {
                trail.push(at + way * ((d - 0.05).max(0.0) / far));
                return (trail[trail.len() - 1] - goal).length() < 0.45;
            }
            if next.y < 0.03 {
                trail.push(at + way * ((at.y - 0.03) / (at.y - next.y).max(1e-6)));
                return (trail[trail.len() - 1] - goal).length() < 0.45;
            }
            trail.push(next);
            if (next - goal).dot(way) > 0.0 && (next - goal).length() < 1.2 {
                // Past it: the rest is what comes after, such as the room behind a window.
                let mut more = vec![];
                if trail.len() < 40 {
                    self.fly_on(next, speed - UP * (GRAVITY * step), &mut more);
                }
                trail.extend(more);
                return true;
            }
            at = next;
            speed -= UP * (GRAVITY * step);
        }
        false
    }

    fn fly_on(&self, mut at: V3, mut speed: V3, trail: &mut Vec<V3>) {
        let step = 0.07;
        for _ in 0..25 {
            let way = speed * step - UP * (0.5 * GRAVITY * step * step);
            let far = way.length();
            let hit = self.look_past(at, way * (1.0 / far), far + 0.05, 1).map(|l| (l.0 - 0.05).max(0.0));
            let floor = if at.y + way.y < 0.03 { Some(far * (at.y - 0.03).max(0.0) / (-way.y).max(1e-6)) } else { None };
            if let Some(d) = hit.into_iter().chain(floor).reduce(f64::min) {
                trail.push(at + way * (d / far));
                return;
            }
            at += way;
            trail.push(at);
            speed -= UP * (GRAVITY * step);
        }
    }

    /// Where the player's throw goes: to what is looked at. Through a window the arc has
    /// to pass the opening, so it aims at the last point of the look that it can reach.
    fn aim_arc(&mut self, from: V3) -> V3 {
        let v = self.view();
        let look = v.look;
        let most = self.grenade.throw * self.folk.all[0].throws();
        let back = (from - v.camera).dot(look).max(0.0) + 1.5;
        // Nobody throws further than this.
        let reach = back + most * most / GRAVITY;
        let mut far = ((v.target - v.camera).dot(look) - 0.05).clamp(back, reach);
        // Looking in under a roof, through a window or a door: it has to go in there, and
        // not over the top to what can be seen through the other side.
        let roof = |d: f64| self.look_past(v.camera + look * d, UP, 9.0, 1).is_some();
        if !roof(back) {
            let mut d = back + 0.6;
            while d < far {
                if roof(d) {
                    far = d + 0.5;
                    break;
                }
                d += 0.6;
            }
        }
        let (mut best, mut trail) = (v.camera + look * far, vec![]);
        let mut first = None;
        let mut d = far;
        while d >= back {
            let goal = v.camera + look * d;
            if self.fly(from, World::arc(from, goal, most) + self.player.body.speed, goal, &mut trail) {
                (best, first) = (goal, None);
                break;
            }
            if first.is_none() {
                first = Some(trail.clone());
            }
            d = if d > back { (d * 0.87).max(back) } else { 0.0 };
        }
        self.arc = first.unwrap_or(trail);
        best
    }

    /// The player's throw, with everything that makes it miss: nerves, shaking hands,
    /// tired arms, running, and no time to aim.
    fn player_throw(&mut self, from: V3, goal: V3, steady: f64) -> V3 {
        self.arc.clear();
        let f = &self.folk.all[0];
        let speed = World::arc(from, goal, self.grenade.throw * f.throws());
        let hasty = 1.0 + 1.2 * (1.0 - steady / 0.8).max(0.0);
        let miss = hasty * f.unsettled() * f.vitals.shaking() * (1.0 + 0.8 * (1.0 - f.going.effort.fresh())) * (1.0 + 0.25 * f.body.speed.length());
        let mut luck = Chance::new(self.time ^ 0xa1b2);
        let aside = speed.cross(UP).unit();
        let over = aside.cross(speed).unit();
        let quick = speed.length();
        (speed.unit() + aside * (OFF * miss * luck.bell()) + over * (OFF * miss * luck.bell())).unit() * (quick * (1.0 + UNEVEN * miss * luck.bell())) + self.player.body.speed
    }

    /// Throws so that it lands there, as far as the arm is strong enough.
    pub(crate) fn aim_throw(&self, who: usize, goal: V3) -> V3 {
        let f = &self.folk.all[who];
        let mut luck = Chance::new(self.time.wrapping_mul(7) ^ (who as u64) << 44);
        let to = goal - f.body.feet;
        let far = (to.x * to.x + to.z * to.z).sqrt().max(0.5);
        let most = self.grenade.throw * f.throws();
        // It rolls on a little, so it is thrown short.
        let reach = far * 0.88;
        let up = throw_angle(most, reach, -1.4, GRAVITY).unwrap_or(0.75).max(0.35);
        let (s, c) = sin_cos(up);
        let need = (GRAVITY * reach * reach / (2.0 * c * c * (reach * s / c + 1.4))).max(1.0).sqrt();
        let way = v3(to.x / far, 0.0, to.z / far);
        let miss = f.skill.aim * 6.0;
        let way = (way + v3(-way.z, 0.0, way.x) * (miss * luck.bell())).unit();
        (way * c + UP * s) * (need.min(most) * (1.0 + miss * 0.5 * luck.bell()))
    }

    /// Where to throw something that is about to go off: at the enemy if nothing is in the
    /// way, else the nearest open direction without comrades.
    fn way_out(&self, who: usize) -> V3 {
        let f = &self.folk.all[who];
        let me = f.body.feet;
        let to = f.mind.aim_at - me;
        let far = (to.x * to.x + to.z * to.z).sqrt().max(0.1);
        let way = v3(to.x / far, 0.0, to.z / far);
        let goal = |a: f64, far: f64| {
            let (s, c) = sin_cos(a);
            me + v3(way.x * c - way.z * s, 0.0, way.x * s + way.z * c) * far
        };
        for a in [0.0, 0.4, -0.4, 0.8, -0.8, 1.3, -1.3, 1.9, -1.9, 2.5, -2.5, 3.1] {
            let to = goal(a, far.max(12.0));
            let friends = self.folk.all.iter().enumerate().any(|(i, o)| i != who && o.side == f.side && o.vitals.awake && (o.body.feet - to).length() < 7.0);
            let eye = me + UP * (1.75 - 0.5 * f.low);
            let up = ((to - eye).unit() + UP * 0.6).unit();
            if !friends && self.look_past(eye, up, 7.0, who as u32 + 1).is_none() {
                return to;
            }
        }
        goal(0.0, far.max(12.0))
    }

    /// No time to pick it up, but it lies right there: is a kick any good?
    pub(crate) fn dares_kick(&self, who: usize, luck: f64) -> bool {
        let f = &self.folk.all[who];
        let Some((body, left)) = self.live_grenade(f.body.feet, KICK * 0.95) else { return false };
        let to = self.loose.bodies[body].at - f.body.feet;
        let to = v3(to.x, 0.0, to.z).unit();
        let (sy, cy) = sin_cos(f.yaw);
        let friends = self.folk.all.iter().enumerate().any(|(i, o)| {
            let d = o.body.feet - f.body.feet;
            i != who && o.side == f.side && o.vitals.awake && d.length() < 9.0 && d.unit().dot(to) > 0.8
        });
        let bold = 0.25 + 0.6 * f.skill.cunning / f.skill.fear.max(0.5).sqrt();
        to.dot(v3(-sy, 0.0, -cy)) > 0.4 && !friends && luck < bold && left * (0.7 + 0.6 * luck) > 0.5 * f.heavy()
    }

    /// A grenade lies near an enemy of the player: is there time to throw it back?
    /// Gives where it lies.
    pub(crate) fn dares_toss(&self, who: usize, luck: f64) -> Option<V3> {
        let f = &self.folk.all[who];
        let (body, left) = self.live_grenade(f.body.feet, 3.5)?;
        let at = self.loose.bodies[body].at;
        let b = &self.loose.bodies[body];
        let far = ((at - f.body.feet).length() - REACH * 0.7).max(0.0);
        // Nobody knows how long the fuse is. They guess, and may be wrong.
        let guess = left * (0.7 + 0.6 * luck);
        let bold = 0.15 + 0.6 * f.skill.cunning / f.skill.fear.max(0.5).sqrt();
        let time = far / (4.0 * f.going.quick()) + self.toss_time(who);
        (luck * 3.7 % 1.0 < bold && time < guess && b.speed.length() < 3.0 && (f.holds(0) || f.holds(1)) && f.vitals.can_stand()).then_some(at)
    }
}
