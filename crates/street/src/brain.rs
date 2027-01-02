//! What fighters see, know, plan and do. Nobody has a script: each one looks at
//! what it knows, and the planner in `mechanics::tactics` finds the actions. A
//! side shares what its people see, as long as they can still speak.

use crate::{folk::{Shout, UP}, world::{World, TICK}};
use mechanics::{chance::Chance, flight::GRAVITY, math::{angle_of, exp, sin_cos, PI}, roads::Roads, space::{v3, V3, ZERO}, tactics::{plan, throw_angle, Action, Facts}};

/// The map of the city: squares this wide.
const CELL: f64 = 0.3;
const HALF_BODY: f64 = 0.27;
const STANDING: f64 = 1.55;
const FAR_SIGHT: f64 = 75.0;

const HIDDEN: Facts = 1;
const SEES: Facts = 2;
const LOADED: Facts = 4;
const PINS: Facts = 8;
const DUG_IN: Facts = 16;
const GRENADE: Facts = 32;
const KNOWN: Facts = 64;
const WON: Facts = 256;
const BEHIND: Facts = 512;
const FRESH: Facts = 1024;
const MOVED: Facts = 2048;

/// How well somebody was trained, and how much they have been through.
#[derive(Clone, Debug)]
pub struct Skill {
    pub name: String,
    /// Aiming error once they have settled on the target (radians).
    pub aim: f64,
    /// Seconds until they answer to what they see.
    pub react: f64,
    /// Chance to keep the head down when bullets pass, against a trained soldier.
    pub fear: f64,
    /// Goes around, throws grenades and helps others: how often it is thought of.
    pub cunning: f64,
    /// What a body does by itself after a wound: 1 takes cover, answers, binds the
    /// wound and keeps quiet; 0 drops everything, screams and holds it.
    pub training: f64,
    /// How strong and how enduring people with this training are, against the average.
    pub strength: f64,
    pub stamina: f64,
    /// Temper: how gladly they go forward, help others, and how long they keep firing.
    pub rush: f64,
    pub help: f64,
    pub burst: f64,
}

/// A temper changes what training gave.
#[derive(Clone, Debug)]
pub struct Temper {
    pub name: String,
    pub aim: f64,
    pub react: f64,
    pub fear: f64,
    pub rush: f64,
    pub help: f64,
    pub burst: f64,
}

impl Skill {
    /// One person with this training and this temper. Everyone is a little different.
    pub fn person(&self, t: &Temper, luck: &mut Chance) -> Skill {
        let mut vary = |much: f64| exp(much * luck.bell().clamp(-2.0, 2.0));
        Skill {
            aim: self.aim * t.aim * vary(0.18), react: self.react * t.react * vary(0.12), fear: self.fear * t.fear * vary(0.15),
            cunning: (self.cunning * vary(0.15)).min(1.0), training: (self.training * vary(0.15)).min(1.0), rush: t.rush * vary(0.1), help: t.help, burst: t.burst, ..self.clone()
        }
    }
}

/// A place to hide, and from where to shoot.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub at: [f64; 2],
    /// Shooting over it, or from this place beside it.
    pub over: bool,
    pub out: [f64; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Wait,
    /// Walk the path to a place to hide.
    Go,
    Shoot,
    Suppress,
    Dress,
    Help(usize),
    Throw,
    Flee,
    Grab(usize),
    /// To the grenade, and back with it.
    Toss,
}

#[derive(Clone, Debug)]
pub struct Mind {
    pub act: Act,
    /// Names of the actions of the last plan, for the curious.
    pub plan: Vec<&'static str>,
    pub path: Vec<[f64; 2]>,
    pub spot: Option<Spot>,
    /// Since when this place is held.
    pub here: u64,
    pub target: Option<usize>,
    pub sees: bool,
    pub since: u64,
    pub think_at: u64,
    /// Leaning out now, and until when.
    pub out: bool,
    /// Nailed down, but the weapon is held out and fires all the same.
    pub blindly: bool,
    pub turn_at: u64,
    pub aim_at: V3,
    pub error: f64,
    pub burst: u32,
    pub shoot_at: u64,
    /// Keeps the head down until then.
    pub pinned: u64,
    pub grenades: u32,
    pub flanks: bool,
    pub stuck: f64,
    /// Climbing failed; not again before this moment.
    pub grounded: u64,
    pub seen_from: u64,
    /// How fast the target moves, as well as these eyes can tell.
    pub drift: V3,
    /// Not seen for a while, and it was said.
    pub lost: bool,
    /// When the last way back was taken.
    pub back_at: u64,
    pub said: u64,
    /// Wants to pull the trigger as soon as it can.
    pub fires: bool,
}

impl Mind {
    pub fn new(who: usize, grenades: u32) -> Mind {
        Mind {
            act: Act::Wait, plan: vec![], path: vec![], spot: None, here: 0, target: None, sees: false, since: 0, think_at: (who as u64 * 37 % 200) * TICK, out: false, blindly: false,
            turn_at: 0, aim_at: ZERO, error: 0.08, burst: 0, shoot_at: 0, pinned: 0, grenades, flanks: false, stuck: 0.0, grounded: 0, seen_from: 0, drift: ZERO, lost: true, back_at: 0, said: 0, fires: false,
        }
    }
}

/// What one side knows about one person of the other.
#[derive(Clone, Copy, Debug, Default)]
pub struct Known {
    pub at: V3,
    pub time: u64,
    /// Since when they are in the same place.
    pub since: u64,
}

fn flat(p: V3) -> [f64; 2] {
    [p.x, p.z]
}

pub(crate) fn gap(a: [f64; 2], b: [f64; 2]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

fn turned(from: f64, to: f64) -> f64 {
    let t = 2.0 * PI;
    let d = (to - from) / t;
    (d - (d + 0.5).floor()) * t
}

impl World {
    /// Draws the map that people find their way with.
    pub(crate) fn chart(&mut self) {
        let mut r = Roads::new([-36.0, -20.0], CELL, [240, 160]);
        let mut tall = vec![0.0f32; r.walls.len()];
        // Low enough to get over, and nothing that bends or breaks.
        let mut most = vec![0.0f32; r.walls.len()];
        for s in &self.scene.solids {
            if s.gone || s.body.is_some() || s.liquid_of.is_some() || s.high.y < 0.35 || s.low.y > 1.6 {
                continue;
            }
            let m = &self.scene.stuff[self.scene.forms[s.form.0].stuff.0];
            let firm = !m.name.contains("steel") && !m.name.contains("glass");
            let place = |v: f64, k: usize| (((v - r.low[k]) / CELL).floor().max(0.0) as usize).min(r.size[k] - 1);
            for z in place(s.low.z - HALF_BODY, 1)..=place(s.high.z + HALF_BODY, 1) {
                for x in place(s.low.x - HALF_BODY, 0)..=place(s.high.x + HALF_BODY, 0) {
                    let i = z * r.size[0] + x;
                    let m = r.middle(i);
                    let (dx, dz) = ((s.low.x - m[0]).max(m[0] - s.high.x).max(0.0), (s.low.z - m[1]).max(m[1] - s.high.z).max(0.0));
                    if dx * dx + dz * dz < HALF_BODY * HALF_BODY {
                        r.walls[i] = 1.0;
                        most[i] = most[i].max(if firm { s.high.y as f32 } else { 9.0 });
                    }
                    if dx < CELL * 0.5 && dz < CELL * 0.5 && s.low.y < 0.9 {
                        tall[i] = tall[i].max(s.high.y as f32);
                    }
                }
            }
        }
        r.over = most.iter().map(|&m| if m > 0.0 && m < 1.3 { 2.5 } else if m > 0.0 && m < 2.05 { 6.0 } else { 0.0 }).collect();
        // The edge of the map is the edge of the world.
        for i in 0..r.walls.len() {
            let (x, z) = (i % r.size[0], i / r.size[0]);
            if x == 0 || z == 0 || x + 1 == r.size[0] || z + 1 == r.size[1] {
                (r.walls[i], r.over[i]) = (9.0, 0.0);
            }
        }
        (self.folk.map, self.folk.tall, self.folk.charted) = (r, tall, true);
    }

    /// Would somebody at one height see somebody at another over what is on the map?
    pub(crate) fn over_map(&self, a: [f64; 2], ha: f64, b: [f64; 2], hb: f64) -> bool {
        let n = (gap(a, b) / (CELL * 0.8)).ceil().max(1.0);
        // Not the squares they stand in themselves.
        (1..n as usize).all(|k| {
            let t = k as f64 / n;
            let i = self.folk.map.at(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t);
            i.map_or(true, |i| (self.folk.tall[i] as f64) < ha + (hb - ha) * t)
        })
    }

    /// Is this a place to hide from a threat, and how could one shoot from it?
    pub(crate) fn hides(&self, at: [f64; 2], threat: [f64; 2]) -> Option<Spot> {
        if self.over_map(threat, STANDING, at, 0.75) {
            return None;
        }
        if self.over_map(threat, 1.3, at, STANDING - 0.05) {
            return Some(Spot { at, over: true, out: at });
        }
        let d = gap(at, threat).max(0.1);
        let side = [-(threat[1] - at[1]) / d, (threat[0] - at[0]) / d];
        for far in [0.35, 0.6, 0.85] {
            for s in [1.0, -1.0] {
                let out = [at[0] + side[0] * far * s, at[1] + side[1] * far * s];
                if self.folk.map.at(out[0], out[1]).is_some_and(|i| self.folk.map.free(i)) && self.over_map(threat, 1.3, out, STANDING - 0.1) {
                    return Some(Spot { at, over: false, out });
                }
            }
        }
        None
    }

    /// The best place to hide within reach. `from` is where to look, `ideal` how
    /// far from the threat it should be, `aside` prefers places on its flank.
    fn find_cover(&self, who: usize, from: [f64; 2], reach: f64, threat: [f64; 2], ideal: f64, aside: bool) -> Option<Spot> {
        let map = &self.folk.map;
        let me = flat(self.folk.all[who].body.feet);
        let line = [(me[0] - threat[0]) / gap(me, threat).max(0.1), (me[1] - threat[1]) / gap(me, threat).max(0.1)];
        let taken: Vec<[f64; 2]> = self.folk.all.iter().enumerate().filter(|(i, f)| *i != who && !f.limp)
            .map(|(_, f)| f.mind.spot.map_or(flat(f.body.feet), |s| s.at)).collect();
        let n = (reach / CELL) as i64;
        let mut list: Vec<(f64, usize)> = vec![];
        for dz in -n..=n {
            for dx in -n..=n {
                let Some(i) = map.at(from[0] + dx as f64 * CELL, from[1] + dz as f64 * CELL).filter(|&i| map.free(i)) else { continue };
                // Only beside something.
                if !map.around(i).any(|(j, _)| self.folk.tall[j] > 0.7 || !map.free(j)) {
                    continue;
                }
                let p = map.middle(i);
                if taken.iter().any(|t| gap(*t, p) < 0.9) {
                    continue;
                }
                let far = gap(p, threat);
                if far < 4.0 {
                    continue;
                }
                // On the way forward the old place is no answer.
                if ideal < gap(me, threat) - 3.0 && (far > gap(me, threat) - 3.0 || gap(p, me) < 4.0) && !aside || aside && gap(p, me) < 4.0 {
                    continue;
                }
                let mut score = gap(p, me) + 0.6 * (far - ideal).abs();
                if aside {
                    let c = ((p[0] - threat[0]) * line[0] + (p[1] - threat[1]) * line[1]) / far.max(0.1);
                    score += 14.0 * c.max(0.0);
                }
                list.push((score, i));
            }
        }
        list.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        list.into_iter().take(150).find_map(|(_, i)| self.hides(map.middle(i), threat))
    }

    /// Sends somebody somewhere, around walls and out of sight where possible.
    fn send(&mut self, who: usize, to: [f64; 2]) -> bool {
        let f = &self.folk.all[who];
        let foes: Vec<[f64; 2]> = self.folk.known[1 - f.side as usize].iter().enumerate()
            .filter(|(i, k)| k.time > 0 && self.time < k.time + 6_000_000 && self.folk.all[*i].vitals.awake).map(|(_, k)| flat(k.at)).take(2).collect();
        // Who can see a place is looked up once per block of four by four squares.
        let map = &self.folk.map;
        let wide = map.size[0] / 4 + 1;
        let seen = std::cell::RefCell::new(vec![f32::NAN; wide * (map.size[1] / 4 + 1)]);
        // Nobody climbs who is on the belly, or just found out that it does not work.
        let climbs = self.time >= f.mind.grounded && f.vitals.can_stand();
        let way = map.way(flat(f.body.feet), to, |i| {
            if !climbs && !map.free(i) {
                return 1e6;
            }
            let (x, z) = (i % map.size[0] / 4, i / map.size[0] / 4);
            let known = seen.borrow()[z * wide + x];
            if !known.is_nan() {
                return known as f64;
            }
            let p = [map.low[0] + (x as f64 * 4.0 + 2.0) * map.cell, map.low[1] + (z as f64 * 4.0 + 2.0) * map.cell];
            let cost = foes.iter().filter(|e| gap(**e, p) < 40.0 && self.over_map(**e, STANDING, p, 1.0)).count() as f64 * 0.8;
            seen.borrow_mut()[z * wide + x] = cost as f32;
            cost
        });
        let ok = way.is_some();
        self.folk.all[who].mind.path = way.unwrap_or_default();
        ok
    }

    /// Can this person see that one: which part, and where?
    fn spots(&self, who: usize, other: usize) -> Option<V3> {
        let (f, o) = (&self.folk.all[who], &self.folk.all[other]);
        let eye = self.on_body(who, 2, v3(0.0, 1.66, -0.10));
        for part in [1, 2, 0] {
            let p = &self.folk.plan.parts[part];
            let to = self.on_body(other, part, (p.joint + p.end) * 0.5);
            let far = (to - eye).length();
            if far > FAR_SIGHT * f.vitals.sight * (1.0 - f.vitals.smeared) || self.smoky(eye, to) {
                return None;
            }
            let way = (to - eye).unit();
            let (mut from, mut left) = (eye, far + 0.1);
            for _ in 0..3 {
                match self.look_past(from, way, left, who as u32 + 1) {
                    None => return Some(to),
                    Some((d, id)) => {
                        let s = &self.scene.solids[id.0];
                        if s.owner.is_some_and(|o| o.who == other) {
                            return Some(to);
                        }
                        // Glass can be looked through.
                        if self.scene.stuff_of(id).look[3] > 0.7 {
                            break;
                        }
                        from += way * (d + 0.02);
                        left -= d + 0.02;
                    }
                }
            }
            if o.down > 0.5 {
                break;
            }
        }
        None
    }

    /// Too much smoke or dust between two places to see through.
    pub(crate) fn smoky(&self, a: V3, b: V3) -> bool {
        let h = &self.air.haze;
        if h.busy.is_none() || !self.foggy() {
            return false;
        }
        let far = (b - a).length();
        let n = (far / 0.5).ceil() as usize;
        let mut dark = 0.0;
        for k in 0..n {
            if let Some(c) = h.place((a + (b - a) * (k as f64 / n as f64)).array()) {
                let i = h.index(c);
                dark += (h.carried[0][i] * 8000.0 + h.carried[1][i] * 900.0 + h.carried[2][i] * 500.0) as f64 * 0.5;
            }
        }
        dark > 2.3
    }

    pub(crate) fn say(&mut self, who: usize, what: Shout) {
        let f = &mut self.folk.all[who];
        // Pain does not wait for its turn.
        let pain = matches!(what, Shout::Hit | Shout::Arm | Shout::Leg | Shout::Belly | Shout::Eyes | Shout::Chest | Shout::Neck | Shout::Back | Shout::Limb);
        if self.time < f.mind.said + if what == Shout::Limb { 0 } else if pain { 700_000 } else { 1_800_000 } || !f.vitals.awake {
            return;
        }
        f.mind.said = self.time;
        self.folk.shouts.push((who, what));
    }

    /// A shot was fired: whoever it passes closely keeps the head down, and
    /// everybody who hears it knows about where it came from.
    pub(crate) fn heed(&mut self, by: usize, from: V3, way: V3) {
        let side = self.folk.all[by].side;
        let now = self.time;
        for i in 0..self.folk.all.len() {
            let f = &self.folk.all[i];
            if f.side == side || f.limp {
                continue;
            }
            let to = f.body.feet + UP * (1.2 - 0.5 * f.low) - from;
            let along = to.dot(way);
            if to.length() < 70.0 * f.vitals.hears() {
                let mut luck = Chance::new(now ^ (i as u64) << 32 ^ by as u64);
                let k = &mut self.folk.known[side as usize][by];
                if now > k.time + 1_500_000 {
                    let off = to.length() * 0.08;
                    let at = from + v3(luck.bell() * off, 0.0, luck.bell() * off);
                    let since = if (k.at - at).length() < 6.0 { k.since } else { now };
                    *k = Known { at, time: now, since };
                }
            }
            if along <= 0.0 {
                continue;
            }
            let miss = (to - way * along).length();
            let skill = &f.skill;
            // Half of them duck at six metres, nine in ten within one.
            let chance = exp(-miss * 0.1155) * 0.35 * skill.fear;
            let mut luck = Chance::new(now.wrapping_mul(31) ^ i as u64);
            if miss < 1.5 {
                self.folk.all[i].resolve.bear(0.02);
                if i > 0 && luck.next() < 0.6 {
                    self.folk.all[i].flinch(1.0 - miss / 2.5);
                }
                if i > 0 && luck.next() < 0.18 {
                    self.say(i, Shout::Curse);
                }
            }
            if miss < 9.0 && luck.next() < chance {
                let m = &mut self.folk.all[i].mind;
                m.pinned = (m.pinned + 600_000).clamp(now + 1_800_000, now + 6_000_000);
                if i > 0 && luck.next() < 0.1 {
                    self.say(i, Shout::Pinned);
                }
            }
        }
    }

    /// Runs behind something, away from there.
    pub(crate) fn run_from(&mut self, who: usize, from: V3) {
        let me = self.folk.all[who].body.feet;
        let spot = self.find_cover(who, flat(me), 12.0, flat(from), 25.0, false);
        let away = (me - from).unit();
        let to = spot.map_or([(me.x + away.x * 8.0).clamp(-34.0, 34.0), (me.z + away.z * 8.0).clamp(-18.0, 26.0)], |s| s.at);
        self.send(who, to);
    }

    /// Looks around, remembers, and makes a plan.
    pub(crate) fn think(&mut self, who: usize) {
        let now = self.time;
        let f = &self.folk.all[who];
        let skill = f.skill.clone();
        self.folk.all[who].mind.think_at = now + (180.0 * f.vitals.slowness().min(4.0)) as u64 * TICK;
        let mut luck = Chance::new(now ^ (who as u64) << 40);
        let f = &self.folk.all[who];
        let (side, me) = (f.side as usize, f.body.feet);
        // The two nearest that could be seen, and the one looked at before.
        let mut foes: Vec<(f64, usize)> = (0..self.folk.all.len()).filter(|&i| self.folk.all[i].side as usize != side && self.folk.all[i].vitals.awake)
            .map(|i| ((self.folk.all[i].body.feet - me).length(), i)).collect();
        foes.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let old = f.mind.target;
        let (sy, cy) = sin_cos(f.yaw);
        let turn = (now / 180_000) as usize % foes.len().max(1);
        let mut looks: Vec<usize> = foes.iter().take(2).map(|f| f.1).collect();
        looks.extend(foes.get(turn).map(|f| f.1));
        looks.extend(old.filter(|&o| self.folk.all[o].vitals.awake));
        looks.sort();
        looks.dedup();
        let mut best: Option<(f64, usize, V3)> = None;
        for i in looks {
            let to = self.folk.all[i].body.feet - me;
            let far = to.length();
            // Eyes look forward; right beside somebody one notices more.
            if far > 4.0 && (to.x * -sy + to.z * -cy) / far < -0.1 {
                continue;
            }
            let Some(at) = self.spots(who, i) else { continue };
            let k = &mut self.folk.known[1 - side][i];
            let since = if (k.at - at).length() > 2.5 { now } else { k.since };
            if now > k.time + 8_000_000 {
                self.say(who, Shout::Contact);
            }
            self.folk.known[1 - side][i] = Known { at, time: now, since };
            let mut score = far + if self.folk.all[i].limp { 60.0 } else { 0.0 };
            if self.folk.all[i].mind.target == Some(who) {
                score *= 0.7;
            }
            if best.map_or(true, |b| score < b.0) {
                best = Some((score, i, at));
            }
        }
        let sees = best.is_some();
        // Boots that run are heard around a corner. Who walks or creeps is not.
        let (ears, old) = (self.folk.all[who].vitals.hears(), self.folk.all[who].mind.target);
        for &(far, i) in foes.iter().take_while(|f| f.0 < 15.0 * ears) {
            let o = &self.folk.all[i];
            let k = self.folk.known[1 - side][i];
            if o.body.speed.length() > 3.6 && o.body.grounded && now > k.time + 700_000 {
                let off = 0.12 * far;
                let at = o.body.feet + v3(luck.bell() * off, 1.1, luck.bell() * off);
                self.folk.known[1 - side][i] = Known { at, time: now, since: now };
            }
        }
        let target = best.map(|b| b.1).or_else(|| {
            let k = &self.folk.known[1 - side];
            // Deaf ears don't hear where the others say they are.
            (0..k.len()).filter(|&i| k[i].time > 0 && (ears > 0.2 || old == Some(i)) && now < k[i].time + 25_000_000 && self.folk.all[i].side as usize != side && self.folk.all[i].vitals.awake)
                .min_by(|&a, &b| ((k[a].at - me).length() - k[a].time as f64 * 2e-6).total_cmp(&((k[b].at - me).length() - k[b].time as f64 * 2e-6)))
        });
        let known = target.map(|t| self.folk.known[1 - side][t]);
        let m = &mut self.folk.all[who].mind;
        if sees && !m.sees || target != m.target {
            m.since = now;
            m.error = m.error.max(skill.aim * 5.0);
        }
        if sees {
            (m.seen_from, m.lost) = (now, false);
        }
        let gone = !sees && !m.lost && now > m.seen_from + 3_500_000;
        m.lost |= gone;
        (m.sees, m.target) = (sees, target);
        if let Some(k) = known {
            m.aim_at = if sees { best.unwrap().2 } else { k.at };
        }
        // Between two looks the aim goes on with the target. Without practice it trails behind.
        let goes = target.filter(|_| sees).map_or(ZERO, |t| self.folk.all[t].body.speed);
        let m = &mut self.folk.all[who].mind;
        m.drift = goes * (0.55 + 0.45 * skill.training);
        if gone && known.is_some() && luck.next() < 0.4 {
            self.say(who, Shout::Lost);
        }

        // Something that is about to go off nearby comes before anything else.
        let danger = self.fuses.iter().map(|f| self.loose.bodies[f.body].at).find(|b| (*b - me).length() < 6.0);
        if let Some(b) = danger {
            let act = self.folk.all[who].mind.act;
            if self.folk.all[who].toss.is_some() {
                return;
            }
            if !matches!(act, Act::Flee | Act::Toss) {
                self.say(who, Shout::Grenade);
                if let Some(at) = self.dares_toss(who, luck.next()) {
                    self.folk.all[who].mind.path = vec![flat(at)];
                    let m = &mut self.folk.all[who].mind;
                    (m.act, m.spot) = (Act::Toss, None);
                    if m.target.is_none() {
                        // Just away from the others: to where the enemy comes from.
                        m.aim_at = me + v3(if side == 0 { 14.0 } else { -14.0 }, 0.0, 0.0);
                    }
                    return;
                }
                // Too late for the hands, perhaps not for a foot. Then away from it.
                if self.dares_kick(who, luck.next()) {
                    self.start_kick(who);
                }
                let from = flat(b);
                let spot = self.find_cover(who, flat(me), 8.0, from, 8.0, false);
                let away = (me - b).unit();
                let to = spot.map_or([me.x + away.x * 7.0, me.z + away.z * 7.0], |s| s.at);
                self.send(who, to);
                let m = &mut self.folk.all[who].mind;
                (m.act, m.spot) = (Act::Flee, None);
            }
            return;
        }
        let f = &self.folk.all[who];
        if !f.armed {
            // Without a weapon: get one.
            let near = self.folk.lying.iter().enumerate().filter(|(_, a)| self.loose.bodies[a.body].alive && !a.arm.broken && a.arm.rounds > 0)
                .map(|(i, a)| ((self.loose.bodies[a.body].at - me).length(), i)).min_by(|a, b| a.0.total_cmp(&b.0));
            if let (Some((far, i)), true) = (near, f.vitals.arms[0].max(f.vitals.arms[1]) > 0.3) {
                if far < 25.0 && f.mind.act != Act::Grab(i) {
                    self.send(who, flat(self.loose.bodies[self.folk.lying[i].body].at));
                    self.folk.all[who].mind.act = Act::Grab(i);
                }
                return;
            }
            // Nothing to fight with, or no hand that could hold it: out of sight.
            if f.mind.act != Act::Flee && now > f.mind.here + 12_000_000 {
                let from = known.map_or(me + v3(if side == 0 { 10.0 } else { -10.0 }, 0.0, 0.0), |k| k.at);
                let m = &mut self.folk.all[who].mind;
                (m.act, m.spot, m.here) = (Act::Flee, None, now);
                self.run_from(who, from);
            }
            return;
        }
        let hot = known.is_some_and(|k| now < k.time + 4_000_000);
        let threat = known.map(|k| flat(k.at));
        let f = &self.folk.all[who];
        let hidden = f.mind.spot.is_some_and(|s| gap(s.at, flat(me)) < 0.9 && threat.map_or(true, |t| !self.over_map(t, STANDING, s.at, 0.75)));
        // Wounds: bind them when nobody shoots, or at once when it runs fast.
        let (losing, _) = f.vitals.losing(&self.folk.plan);
        let hands = f.vitals.arms[0].max(f.vitals.arms[1]) > 0.3;
        let helped = self.helped(who).is_some();
        if helped && !hidden && f.mind.act != Act::Go {
            // Somebody is at the wound, and this is no place for it: behind something
            // first, slowly enough for the helper.
            let from = threat.unwrap_or([me.x + if side == 0 { 20.0 } else { -20.0 }, me.z]);
            if let Some(s) = self.find_cover(who, flat(me), 14.0, from, gap(from, flat(me)), false).filter(|s| gap(s.at, flat(me)) > 0.5) {
                if self.send(who, s.at) {
                    let m = &mut self.folk.all[who].mind;
                    (m.spot, m.act, m.out, m.here) = (Some(s), Act::Go, false, now);
                    return;
                }
            }
        }
        let f = &self.folk.all[who];
        if !helped && hands && losing > 0.06 && f.vitals.worst().is_some() && (hidden || !hot || losing > 0.7) {
            self.folk.all[who].mind.act = Act::Dress;
            return;
        }
        if !helped && hands && !f.limp && !sees && now > f.mind.pinned && luck.next() < 0.5 * skill.cunning * skill.help {
            let need = self.folk.all.iter().enumerate().filter(|(i, o)| {
                *i != who && o.side as usize == side && o.vitals.alive && o.vitals.losing(&self.folk.plan).0 > 0.08 && o.vitals.worst().is_some()
                    && (o.body.feet - me).length() < 18.0 && !self.folk.all.iter().any(|h| h.mind.act == Act::Help(*i))
            }).min_by(|a, b| (a.1.body.feet - me).length().total_cmp(&(b.1.body.feet - me).length())).map(|n| n.0);
            if let Some(n) = need {
                let to = flat(self.on_body(n, 0, v3(0.0, 1.0, 0.0)));
                if self.send(who, to) {
                    self.say(who, Shout::Helping);
                    let m = &mut self.folk.all[who].mind;
                    (m.act, m.spot) = (Act::Help(n), None);
                    return;
                }
            }
        }
        // Hurt, or alone against several: back to a place further away, as long as the legs
        // carry it. Who is trained does it in time and says so.
        let f = &self.folk.all[who];
        if let (Some(t), true) = (threat, hot && (f.mind.back_at == 0 || now > f.mind.back_at + 20_000_000) && !matches!(f.mind.act, Act::Help(_)) && f.vitals.pace() > 0.35) {
            let near = |s: usize, far: f64| self.folk.all.iter().enumerate().filter(|(i, o)| *i != who && o.side as usize == s && !o.limp && o.vitals.awake && (o.body.feet - me).length() < far).count();
            let against = (0..self.folk.all.len()).filter(|&i| self.folk.known[1 - side][i].time + 4_000_000 > now && self.folk.known[1 - side][i].time > 0 && (self.folk.known[1 - side][i].at - me).length() < 25.0).count();
            let hurt = f.vitals.felt() + 2.0 * (1.0 - f.vitals.oxygen) + 1.5 * (1.0 - f.vitals.vigor());
            let alone = against >= 2 && near(side, 13.0) == 0;
            let far = gap(t, flat(me));
            if (hurt > 0.4 || alone) && far < 34.0 && luck.next() < 0.25 + 0.5 * skill.cunning {
                self.folk.all[who].mind.back_at = now;
                let from = [me.x + (me.x - t[0]) / far.max(1.0) * 7.0, me.z + (me.z - t[1]) / far.max(1.0) * 7.0];
                if let Some(s) = self.find_cover(who, from, 9.0, t, far + 9.0, false).filter(|s| gap(s.at, t) > far + 1.5) {
                    if self.send(who, s.at) {
                        let m = &mut self.folk.all[who].mind;
                        (m.spot, m.act, m.out, m.here, m.flanks) = (Some(s), Act::Go, false, now, false);
                        self.say(who, Shout::FallBack);
                        return;
                    }
                }
            }
        }
        // Out of rounds with the enemy close: the pistol is quicker than a magazine.
        let f = &self.folk.all[who];
        let useful = |a: &crate::kit::Arm| !a.broken && !a.jammed && a.rounds > 0;
        let close = threat.is_some_and(|t| gap(t, flat(me)) < 14.0);
        if f.busy.is_none() && f.arms.len() > 1 {
            let (now, other) = (f.arms[f.held], f.arms[1 - f.held.min(1)]);
            let empty = now.broken || now.rounds == 0 && now.spares == 0;
            if !useful(&now) && useful(&other) && (empty || close && sees) || f.held == 1 && !close && !f.arms[0].broken && (f.arms[0].spares > 0 || f.arms[0].rounds > 0) {
                self.swap(who, 1 - f.held.min(1));
            }
        }
        let f = &self.folk.all[who];
        let loaded = f.arms.get(f.held).is_some_and(useful);
        let m = &self.folk.all[who].mind;
        if matches!(m.act, Act::Help(_)) || m.act == Act::Go && !m.path.is_empty() {
            return;
        }

        // Facts, and what each action costs in this situation.
        let far = threat.map_or(99.0, |t| gap(t, flat(me)));
        let pinned = now < m.pinned;
        let mates = |want: fn(&Mind) -> bool| self.folk.all.iter().enumerate().filter(|(i, o)| *i != who && o.side as usize == side && !o.limp && o.mind.target == target && want(&o.mind)).count();
        let covered = mates(|m| m.sees) > 0;
        let around = mates(|m| m.flanks);
        let dug = known.is_some_and(|k| now > k.since + 5_000_000);
        let mut facts = 0;
        for (on, bit) in [(hidden, HIDDEN), (sees, SEES), (loaded, LOADED), (covered, PINS), (dug, DUG_IN), (m.grenades > 0, GRENADE), (known.is_some(), KNOWN), (sees || hot && now < m.seen_from + 5_000_000, FRESH), (m.flanks && hidden, BEHIND)] {
            facts |= if on { bit } else { 0 };
        }
        // Shooting from the same place for long brings nothing: somebody has to move
        // while the others keep shooting.
        let ideal = if self.guns[f.gun].reach < 0.7 { 13.0 } else { 20.0 };
        let stayed = now.saturating_sub(m.here) as f64 * 1e-6;
        let bored = ((stayed - 5.0) / 7.0).clamp(0.0, 1.0) * (0.4 + skill.cunning) * skill.rush * if far > ideal { 9.0 } else { 3.0 };
        let moving = self.folk.all.iter().enumerate().filter(|(i, o)| *i != who && o.side as usize == side && !o.limp && o.mind.act == Act::Go && !o.mind.path.is_empty()).count();
        let crowded = if moving > 2 { 6.0 } else { 0.0 };
        if helped && (hidden || threat.is_none()) {
            // Safe enough: hold still for the one who binds the wound.
            let m = &mut self.folk.all[who].mind;
            (m.act, m.here) = (if sees && loaded { Act::Shoot } else { Act::Wait }, now);
            return;
        }
        let wounded = f.vitals.felt() + 2.0 * (1.0 - f.vitals.oxygen);
        // Training is to go on with a wound that does not stop anybody.
        let wounded = wounded * (1.4 - 0.7 * skill.training);
        let risk = 2.0 / skill.rush + 4.0 * wounded + if pinned { 9.0 } else { 0.0 };
        let a = |name, needs, forbids, gives, ends, cost| Action { name, needs, forbids, gives, ends, cost };
        let actions = [
            a("shoot from cover", HIDDEN | LOADED | FRESH, 0, WON, 0, 2.0 + bored + if pinned { 3.0 } else { 0.0 }),
            a("shoot from the new place", MOVED | HIDDEN | LOADED | FRESH, 0, WON, 0, 1.5),
            a("shoot now", SEES | LOADED, HIDDEN, WON, 0, 1.0 + risk * if far < 12.0 { 0.6 } else { 1.6 }),
            a("reload", 0, LOADED, LOADED, 0, if hidden { 1.0 } else { 4.0 }),
            a("take cover", KNOWN, HIDDEN, HIDDEN, SEES, 2.5),
            a("go around", KNOWN | PINS, BEHIND, HIDDEN | BEHIND | FRESH | MOVED, SEES, crowded + 5.0 / skill.rush.sqrt() - 3.0 * skill.cunning + 4.0 * around as f64 + 2.0 * wounded),
            a("shoot from the side", BEHIND | LOADED | FRESH, 0, WON, 0, 0.5 + bored),
            a("throw a grenade", GRENADE | DUG_IN | KNOWN, 0, WON, 0, if (9.0..26.0).contains(&far) && !self.friend_near(side, threat) { 5.5 - 3.0 * skill.cunning } else { 99.0 }),
            a("keep them down", FRESH | LOADED, 0, WON, 0, if around > 0 && hot { 5.0 } else { 14.0 }),
            a("move up", KNOWN, 0, HIDDEN | FRESH | MOVED, 0, crowded + if !hot { 1.5 } else if covered && !pinned { 3.5 / skill.rush } else { 8.0 / skill.rush } + 4.0 * wounded),
            a("search", 0, KNOWN, KNOWN | FRESH | HIDDEN, 0, 3.0),
        ];
        let Some(steps) = plan(facts, WON, &actions) else { return };
        let first = steps.first().map_or("", |s| actions[*s].name);
        self.folk.all[who].mind.plan = steps.iter().map(|s| actions[*s].name).collect();
        match first {
            "shoot from cover" | "shoot now" | "shoot from the side" => self.folk.all[who].mind.act = Act::Shoot,
            "keep them down" => {
                self.folk.all[who].mind.act = Act::Suppress;
                if luck.next() < 0.2 {
                    self.say(who, Shout::Covering);
                }
            }
            "reload" => self.reload(who),
            "throw a grenade" => self.folk.all[who].mind.act = Act::Throw,
            "take cover" | "go around" | "move up" => {
                let t = threat.unwrap();
                let aside = first == "go around";
                let up = first == "move up";
                let from = if up || aside { let k = (0.35f64).min(9.0 / far.max(1.0)); [me.x + (t[0] - me.x) * k, me.z + (t[1] - me.z) * k] } else { flat(me) };
                let spot = self.find_cover(who, from, if aside { 15.0 } else { 13.0 }, t, if aside { 9.0 } else if up { (far - 8.0).max(9.0) } else { ideal }, aside);
                let m = &mut self.folk.all[who].mind;
                m.flanks = aside && spot.is_some();
                match spot {
                    Some(s) => {
                        (m.spot, m.act, m.out, m.here) = (Some(s), Act::Go, false, now);
                        if !self.send(who, s.at) {
                            let m = &mut self.folk.all[who].mind;
                            (m.spot, m.act) = (None, Act::Shoot);
                        } else if aside {
                            self.say(who, Shout::Flank);
                        } else if up && luck.next() < 0.5 {
                            self.say(who, Shout::Advance);
                        }
                    }
                    None => m.act = if sees { Act::Shoot } else { Act::Suppress },
                }
            }
            _ => {
                // Nothing known: walk towards the other side of the map.
                let to = if side == 0 { 26.0 } else { -28.0 };
                let goal = [me.x + (to - me.x) * 0.35 + 5.0 * luck.bell(), (me.z + 5.0 * luck.bell()).clamp(-2.0, 13.5)];
                if self.send(who, goal) {
                    let m = &mut self.folk.all[who].mind;
                    (m.act, m.spot) = (Act::Go, None);
                }
            }
        }
    }

    /// Who binds the wounds of this one now.
    pub(crate) fn helped(&self, who: usize) -> Option<usize> {
        self.folk.all.iter().position(|f| f.aids.is_some_and(|a| a.0 == who)).filter(|&h| h != who)
    }

    fn friend_near(&self, side: usize, at: Option<[f64; 2]>) -> bool {
        at.is_some_and(|t| self.folk.all.iter().any(|f| f.side as usize == side && f.vitals.alive && gap(flat(f.body.feet), t) < 8.0))
    }

    /// Carries out what was decided, a small step on.
    pub(crate) fn act(&mut self, who: usize, dt: f64) {
        let now = self.time;
        let mut luck = Chance::new(now.wrapping_mul(7) ^ (who as u64) << 44);
        let f = &self.folk.all[who];
        let skill = f.skill.clone();
        let mut m = f.mind.clone();
        let f_crawl = f.vitals.crawl();
        let (feet, pace, slow) = (f.body.feet, f.vitals.pace(), f.vitals.slowness());
        let crawls = f.down > 0.5;
        let frozen = f.resolve.broken.is_some();
        let fading = f.vitals.ails.clear < 0.35;
        // Nerves that give way pull the trigger as well: long, wild bursts.
        let panic = (f.resolve.strain / f.resolve.nerve - 0.55).max(0.0) * (1.0 - skill.training);
        let (mut wish, mut low, mut fires) = (ZERO, 0.0f64, false);
        let mut goes_to = None;
        if f.busy.is_none() && f.arms.get(f.held).is_some_and(|a| a.rounds == 0 || a.jammed) {
            self.reload(who);
            m.said = self.folk.all[who].mind.said;
        }
        let helped = self.helped(who).is_some();
        let busy = self.folk.all[who].busy.is_some();
        let ready = self.ready(who);
        // Bullets close by: down, unless on the way somewhere.
        let pinned = now < m.pinned;
        let mut aids = self.folk.all[who].aids;
        self.folk.all[who].blind.to = None;
        m.blindly &= pinned;
        match m.act {
            Act::Go | Act::Flee | Act::Help(_) | Act::Grab(_) => {
                match m.path.first().copied() {
                    Some(p) => {
                        goes_to = Some((p, if m.act == Act::Go && !m.sees && !pinned && m.target.is_none() { 2.6 } else { 4.8 }));
                        if gap(p, flat(feet)) < 0.35 {
                            m.path.remove(0);
                        }
                        fires = m.sees && ready && !matches!(m.act, Act::Flee | Act::Grab(_));
                    }
                    None => match m.act {
                        Act::Help(o) => {
                            low = 1.0;
                            // The other one may be on the way to a safer place.
                            let to = flat(self.on_body(o, 0, v3(0.0, 1.0, 0.0)));
                            if gap(to, flat(feet)) > 0.95 && !self.folk.all[o].limp {
                                (goes_to, low) = (Some((to, 2.0)), 0.3);
                            }
                            if aids.is_none() {
                                if self.folk.all[o].vitals.worst().is_some() && self.folk.all[o].vitals.alive {
                                    aids = Some((o, 4.0 * slow * self.folk.all[who].weary() * (1.5 - 0.5 * skill.training)));
                                } else {
                                    m.act = Act::Wait;
                                }
                            }
                        }
                        Act::Grab(i) => {
                            self.folk.all[who].mind = m.clone();
                            self.pick_up(who, i);
                            m = self.folk.all[who].mind.clone();
                            m.act = Act::Wait;
                        }
                        _ => m.act = Act::Wait,
                    },
                }
            }
            Act::Toss => {
                let near = self.live_grenade(feet, crate::toss::REACH * 0.8).is_some();
                if self.folk.all[who].toss.is_some() {
                    low = 1.0;
                } else if near {
                    self.start_toss(who);
                    m.path.clear();
                    low = 1.0;
                } else if let Some(p) = m.path.first().copied() {
                    goes_to = Some((p, 4.8));
                    if gap(p, flat(feet)) < 0.3 {
                        m.path.clear();
                    }
                } else {
                    // Gone, or too late: think of something else.
                    m.act = Act::Wait;
                }
            }
            Act::Dress => {
                low = 1.0;
                if aids.is_none() {
                    if self.folk.all[who].vitals.worst().is_some() {
                        aids = Some((who, 4.5 * slow * self.folk.all[who].weary() * (1.5 - 0.5 * skill.training)));
                    } else {
                        m.act = Act::Wait;
                    }
                }
            }
            Act::Throw => {
                if m.turn_at == 0 {
                    m.turn_at = now + (500.0 * slow) as u64 * TICK;
                }
                if now >= m.turn_at {
                    m.turn_at = 0;
                    m.act = Act::Wait;
                    let far = gap(flat(m.aim_at), flat(feet));
                    let most = self.grenade.throw * self.folk.all[who].throws();
                    if throw_angle(most, far * 0.88, -1.4, GRAVITY).is_some() {
                        self.folk.all[who].mind = m.clone();
                        self.take_out(who, m.aim_at, false);
                        m = self.folk.all[who].mind.clone();
                        self.folk.all[who].mind = m.clone();
                        self.say(who, Shout::Throwing);
                        m = self.folk.all[who].mind.clone();
                    }
                }
            }
            Act::Shoot | Act::Suppress => {
                if let Some(s) = m.spot {
                    // Out, some shots, and back behind it.
                    if now >= m.turn_at || m.out && pinned {
                        m.out = !m.out && !pinned && !busy;
                        // Who is not trained shoots all the same, without looking.
                        m.blindly = pinned && !busy && luck.next() < 0.5 - 0.35 * skill.training;
                        let calm = 1.0 + 0.5 * (slow - 1.0);
                        m.turn_at = now + ((if m.out { 1300.0 + 700.0 * (1.0 - skill.training) } else { 550.0 }) * (0.6 + 0.8 * luck.next()) * calm) as u64 * TICK;
                    }
                    let to = if m.out { s.out } else { s.at };
                    goes_to = (gap(to, flat(feet)) > 0.08).then_some((to, 2.2));
                    low = if m.out && s.over || !s.over { 0.0 } else { 1.7 };
                    let (yaw, now_low) = (self.folk.all[who].yaw, self.folk.all[who].low);
                    let blind = m.blindly && self.hold_blind(who, feet, yaw, now_low, &s, self.wall_at([feet.x, feet.z])).is_some();
                    fires = (m.out || blind) && ready && self.folk.all[who].blind.ready();
                } else {
                    low = if m.sees && !busy { 0.6 } else { 1.0 };
                    fires = ready;
                }
                if !m.sees && m.act == Act::Shoot && now > m.seen_from + 2_500_000 {
                    fires = false;
                    m.act = Act::Wait;
                }
            }
            Act::Wait if frozen => low = 1.25,
            // Hardly there any more: slides down where they stand.
            Act::Wait if fading => low = 1.5,
            Act::Wait => low = if m.spot.is_some_and(|s| s.over) { 1.7 } else if pinned || busy { 1.0 } else { 0.0 },
        }
        if aids.is_some() && !matches!(m.act, Act::Dress | Act::Help(_)) {
            aids = None;
        }
        // Over what is in the way, when the path leads there.
        let climbs = self.folk.all[who].going.climb.is_some();
        if let Some(why) = self.folk.all[who].going.failed.take() {
            // It did not work. That is known only now.
            m.grounded = now + if why == crate::feet::Fail::Tired { 15_000_000 } else { 60_000_000 };
            m.path.clear();
        }
        let free = |w: &World, p: [f64; 2]| w.folk.map.at(p[0], p[1]).is_some_and(|i| w.folk.map.free(i));
        if let (Some((p, _)), false) = (goes_to, climbs) {
            let to = v3(p[0] - feet.x, 0.0, p[1] - feet.z);
            if !free(self, p) && free(self, flat(feet)) && to.length() < 1.0 && self.folk.all[who].body.grounded && !crawls {
                let speed = self.folk.all[who].body.speed;
                match self.find_edge(feet, to, speed.dot(to.unit()).max(0.0)) {
                    Some(c) => {
                        self.folk.all[who].going.climb = Some(c);
                        while m.path.len() > 1 && !free(self, m.path[0]) {
                            m.path.remove(0);
                        }
                    }
                    None => {
                        m.grounded = now + 20_000_000;
                        m.path.clear();
                        goes_to = None;
                    }
                }
            }
        }
        fires &= !climbs;
        if let Some((p, speed)) = goes_to {
            let to = v3(p[0] - feet.x, 0.0, p[1] - feet.z);
            let far = to.length();
            let speed = if helped { f64::min(speed, 1.5) } else { speed };
            wish = to.unit() * (speed * if crawls { 0.18 * f_crawl } else { pace }).min(far * 6.0);
            // Not getting anywhere: think again.
            let f = &self.folk.all[who];
            m.stuck = if !climbs && f.body.speed.length() < 0.25 * wish.length() { m.stuck + dt } else { 0.0 };
            if m.stuck > 0.8 {
                m.stuck = 0.0;
                m.path.clear();
                m.spot = None;
                m.act = Act::Wait;
            }
        }
        // An open belly does not let anybody stand up straight.
        low = low.max(0.55 * self.folk.all[who].vitals.ails.guts);
        wish = self.reel(who, wish);
        // A hand or a foot that has to get somewhere takes the body along.
        if let Some((w, l)) = self.lunge(who) {
            (wish, low) = (w, low.max(l));
        }
        // Eyes and barrel go where the target is, or where the way leads.
        let f = &self.folk.all[who];
        let height = 1.43 * f.height();
        let shoulder = feet + UP * height;
        let known = m.target.is_some() && (m.sees || now < m.seen_from + 9_000_000 || matches!(m.act, Act::Suppress | Act::Shoot | Act::Throw));
        let goal = if known {
            m.aim_at - shoulder
        } else if wish.length() > 0.3 {
            wish
        } else {
            // Nobody in sight: look around.
            let (s, c) = sin_cos(0.75 * sin_cos(now as f64 * 0.7e-6 + who as f64 * 2.1).0 + 0.35 * sin_cos(now as f64 * 1.9e-6 + who as f64).0);
            v3(if f.side == 0 { c } else { -c }, 0.0, s)
        };
        let l = (goal.x * goal.x + goal.z * goal.z).sqrt().max(1e-6);
        let yaw = angle_of(-goal.x / l, -goal.z / l);
        let g = goal.length().max(1e-6);
        // The weapon hangs lower as long as there is nobody to point it at.
        let pitch = if known || pinned { angle_of(goal.y / g, l / g) } else { -0.5 };
        // Turning a heavy or tired body takes longer.
        let heavy = (slow * self.folk.all[who].weary()).max(1.0);
        let quick = 9.0 / heavy * dt;
        let unseen = self.unseen(who);
        let f = &mut self.folk.all[who];
        let dy = turned(f.yaw, yaw);
        // A body has weight: who is new to it turns too far and comes back.
        let w = 11.0 / heavy;
        f.yaw_rate += (w * w * dy - 2.0 * (0.5 + 0.45 * skill.training) * w * f.yaw_rate) * dt;
        f.yaw_rate = f.yaw_rate.clamp(-7.5, 7.5);
        f.yaw += f.yaw_rate * dt;
        f.pitch += (pitch - f.pitch) * quick.min(1.0);
        // The aim settles while the target is in sight, and never quite.
        // Somebody who runs across is hard to follow, most of all without practice.
        let moves = if m.sees { let d = (m.aim_at - feet).unit(); let v = m.drift; (v - d * v.dot(d)).length() } else { 0.0 };
        m.aim_at += m.drift * if m.sees { dt } else { 0.0 };
        let settled = 0.004 * (1.5 - skill.training) * moves + skill.aim * (1.0 + 2.5 * panic) * f.unsettled() * f.vitals.shaking() * (1.0 + 0.8 * (1.0 - f.going.effort.fresh())) * (1.0 + 0.4 * f.body.speed.length()) * if f.down > 0.5 { 0.8 } else { 1.0 - 0.2 * f.low };
        let k = (dt / (0.45 * slow)).min(1.0);
        m.error += (if m.sees { settled } else { settled * 3.0 } - m.error) * k;
        let reacted = now > m.since + (skill.react * slow * f.startled((m.aim_at - feet).length()) * 1e6) as u64;
        let t = now as f64 * 1e-6 + who as f64 * 7.0;
        let wave = |a: f64, b: f64| 0.8 * sin_cos(a * t).0 + 0.6 * sin_cos(b * t + who as f64).0;
        let ((up, aside, back), (strays, wide)) = (f.recoil.tool(), f.strays((f.yaw, f.pitch)));
        let (y, p) = (f.yaw + m.error * wave(1.9, 4.3) - aside - wide - unseen.1, f.pitch + m.error * 0.7 * wave(2.3, 5.1) + up + strays + unseen.0 + f.tuck.1);
        let ((sy, cy), (sp, cp)) = (sin_cos(y), sin_cos(p));
        f.barrel = v3(-sy * cp, sp, -cy * cp);
        let (sy, cy) = sin_cos(f.yaw);
        f.shoulder = f.stock(shoulder + v3(cy, 0.0, -sy) * 0.17 + f.blind.at) - UP * (f.tuck.0 * 0.3);
        // One stance changes into the other like a body with weight does.
        f.low_wish = low;
        f.aids = aids;
        // Shots come in short bursts.
        let on_it = dy.abs() < 0.12 && (m.sees || m.blindly || m.act == Act::Suppress || now < m.seen_from + 700_000);
        let mut shoots = false;
        let grasp = f.grasp(self.guns[f.gun].single);
        if fires && ready && reacted && on_it && f.tuck.1 < 0.3 && f.across.0 < 0.15 && now >= m.shoot_at && aids.is_none() && f.down_rate.abs() < 0.8 {
            if m.burst == 0 {
                let far = (m.aim_at - feet).length();
                // With one hand the second round goes into the sky.
                m.burst = if grasp < 0.5 { 1 } else if far > 35.0 { 2 } else { 3 } + (luck.next() * if grasp < 0.5 { 1.5 } else { 4.0 * skill.burst + 22.0 * panic }) as u32;
            }
            m.burst -= 1;
            m.shoot_at = now + self.guns[f.gun].cycle + if m.burst == 0 { ((180.0 + 350.0 * luck.next()) * slow) as u64 * TICK } else { 0 };
            shoots = true;
        }
        let (gun, load, barrel, muzzle) = (f.gun, f.load, f.barrel, f.shoulder + f.barrel * (self.guns[f.gun].reach - back - f.tuck.0));
        m.fires = fires && reacted && on_it;
        f.mind = m;
        // Who panics does not look who stands there.
        if shoots && (panic > 0.45 || !self.friend_in_line(who, muzzle, barrel)) && self.use_round(who) {
            let kicks = self.let_fly(Some(who), muzzle, barrel, gun, load);
            self.folk.all[who].kicks.extend(kicks);
        }
        self.walk(who, wish, dt);
    }

    fn friend_in_line(&self, who: usize, from: V3, way: V3) -> bool {
        let f = &self.folk.all[who];
        let far = (f.mind.aim_at - from).length();
        self.folk.all.iter().enumerate().any(|(i, o)| {
            let to = o.body.feet + UP * 1.1 - from;
            let along = to.dot(way);
            i != who && o.side == f.side && !o.limp && along > 0.0 && along < far + 2.0 && (to - way * along).length() < 0.55
        })
    }
}
