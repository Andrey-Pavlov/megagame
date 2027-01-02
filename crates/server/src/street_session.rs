//! The street scene as lines of text. The list is in protocol/messages.txt.

use crate::{crowd::Crowd, Scene};
use crate::pack::triangles;
use mechanics::{skin::skin, space::{V3, ZERO}};
use std::fmt::Write;
use street::feet::Fail;
use street::{scene::BulletId, world::{Fate, Happening, FLY}, Command, World};

pub const FILES: [&str; 6] = ["materials", "ammo", "weapons", "holds", "street_car", "street_house"];

/// The same street with the city around it, and people in it.
pub const BATTLE: [&str; 4] = ["city", "body", "folk", "battle"];

/// Never catch up more than this. The rest is dropped: slower, not bigger steps.
const MOST_SECONDS: f64 = 0.05;
/// So much real time one step stands for at the most, in seconds.
const SMOOTH: f64 = 0.01;
/// New shapes per picture: at most this many, and only as long as they are small.
const SHAPES_PER_PICTURE: usize = 20;
const PIECES_PER_PICTURE: usize = 300;
/// For every so many pieces that a solid has, its shape waits one picture longer.
const PIECES_PER_WAIT: usize = 40;
/// Seconds of work after which the biggest shapes and the smoke wait for the next picture.
const HEAVY: f64 = 0.006;
/// Share of a picture's time that may go into work before the picture goes
/// first, and the limits of that in seconds.
const WORK_SHARE: f64 = 0.55;
const MOST_WORK: [f64; 2] = [0.005, 0.03];
const MOST_STEPS: u32 = 5_000;
const BETWEEN: f64 = 15.0;
/// After the followed bullet stopped, this many times slower for so many seconds.
const AFTERMATH: f64 = 20.0;
const LINGER: f64 = 1.6;
/// Bullets that hit something and are slower than this (m/s) get less slow motion.
const FAST: f64 = 450.0;
/// The camera stays this many real seconds on a bullet after its first hit, and so many on
/// one that hits nothing: with something ahead, and on its way into the sky.
const AFTER_HIT: f64 = 1.4;
const NO_HIT: [f64; 2] = [12.0, 2.5];
/// On a long way a followed bullet may cross the screen this fast (m/s), but it slows down
/// gently so many metres before whatever it is going to hit.
const CRUISE: f64 = 25.0;
const ARRIVES: f64 = 2.5;
/// Time is never slower than this while the player handles a grenade or kicks.
const HANDS: f64 = 4.0;
/// So many real seconds of slowed time in a row, and how quickly they come back.
const FOCUS: f64 = 5.0;
const REST: f64 = 0.4;
/// Without any left, danger slows time only this much.
const TIRED: f64 = 2.5;
/// Leaks and tanks are reported this often, in microseconds of the scene.
const REPORT: u64 = 100_000;

pub struct StreetSession {
    texts: Vec<String>,
    pub world: World,
    slower: f64,
    owed: f64,
    started: bool,
    /// When recording a film, the screen says how much time passes.
    film: bool,
    film_time: f64,
    hits: usize,
    events: usize,
    trails: Vec<usize>,
    /// Bullets whose end the screen knows.
    ended: Vec<bool>,
    /// Bullets that may still have news.
    first: usize,
    /// How many pictures there were, and when something full of holes was last shown.
    picture: u64,
    /// Working out this picture took long, and for how many in a row: then what can be
    /// shown a moment later waits.
    busy: bool,
    waited: u32,
    shown: std::collections::HashMap<usize, u64>,
    /// Solids and loose bodies the screen has heard of.
    solids: usize,
    bodies: Vec<Told>,
    leaks: Vec<String>,
    tanks: Vec<String>,
    reported: u64,
    me: String,
    muscles: String,
    /// Climbs that failed, and whether the last one is counted.
    failures: (usize, bool),
    holds: String,
    /// Which moment of the air the screen has, and whether it held anything.
    hazed: u64,
    hazy: bool,
    /// Holes in each cloth that the screen knows.
    holes: Vec<usize>,
    draped: u64,
    /// When the flames were last told, and whether there were any.
    lit: (u64, bool),
    crowd: Crowd,
    craters: usize,
    /// How much slower time is because of danger. Goes back gently.
    alarm: f64,
    /// Seconds of such slow time that are left. They come back by themselves.
    /// How much slower while the player's own bullet flies, 1 is off; and how long
    /// the slow look at the result still lasts.
    follow: f64,
    linger: f64,
    /// Seconds spent with the same bullet.
    watched: f64,
    /// Real seconds since it hit something for the first time, and how far ahead the next
    /// thing is, if there is any.
    since_hit: Option<f64>,
    ahead: Option<f64>,
    /// The camera has left this one.
    left: Option<BulletId>,
    /// The bullet that was told last.
    mine: Option<BulletId>,
    focus: f64,
}

/// What the screen knows about a loose body.
#[derive(Clone, Copy, PartialEq)]
enum Told {
    Moving,
    Asleep,
    Gone,
}

struct P(V3);

impl std::fmt::Display for P {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{:.5} {:.5} {:.5}", self.0.x, self.0.y, self.0.z)
    }
}

fn build(t: &[String]) -> Result<World, String> {
    if t.len() == FILES.len() {
        return World::new(&t[0], &t[1], &t[2], &t[3], &t[4], &t[5]);
    }
    let mut w = World::with_city(&t[0], &t[1], &t[2], &t[3], &t[4], &t[5], &t[6])?;
    w.populate(&t[7], &format!("{}\n{}", t[8], t[9]))?;
    Ok(w)
}

/// Shape of a bullet: how blunt, how flat on one side, which side, how flared.
fn looks(b: &street::world::Bullet, kind: &street::world::Round) -> String {
    let part = |joules: f64| mechanics::dent::share(joules, kind.opening);
    let (flank, base, s) = (part(b.dent.flank), part(b.dent.base), b.dent.side);
    format!("{} {flank:.2} {base:.2} {:.2} {:.2} {:.2}", b.stage, s.x, s.y, s.z)
}

/// A part of a body in more pieces than this is drawn as it is.
const RAGS: usize = 90;

/// How often the flat sides of this are divided to look round.
fn roundness(s: &street::scene::Solid) -> usize {
    match s.owner {
        Some(o) if o.part == 2 && !s.name.ends_with("bone") => 2,
        Some(_) if !s.name.ends_with("bone") => 1,
        _ => 0,
    }
}

impl StreetSession {
    pub fn new(texts: Vec<String>) -> Result<StreetSession, String> {
        let world = build(&texts)?;
        let crowd = Crowd::new(&world);
        Ok(StreetSession {
            texts, world, slower: 1.0, owed: 0.0, started: false, film: false, film_time: 0.0, hits: 0, events: 0, trails: vec![], ended: vec![],
            first: 0, picture: 0, busy: false, waited: 0, shown: Default::default(), solids: 0, bodies: vec![], leaks: vec![], tanks: vec![], reported: 0, me: String::new(), muscles: String::new(), failures: (0, false), holds: String::new(), hazed: 0, hazy: false, holes: vec![], draped: 0, lit: (0, false), crowd, craters: 0, alarm: 1.0, focus: FOCUS, follow: 1.0, linger: 0.0, watched: 0.0, since_hit: None, ahead: None, left: None, mine: None,
        })
    }

    pub fn pace(&self) -> f64 {
        self.shown_pace().max(self.alarm)
    }

    /// The bullet that the camera is on.
    fn followed(&self) -> Option<BulletId> {
        self.world.own_bullet().filter(|b| self.follow > 1.0 && self.left != Some(*b))
    }

    /// Once per picture: where the followed bullet goes, and whether that was enough of it.
    fn watch(&mut self, seconds: f64) {
        let Some(id) = self.followed() else {
            (self.watched, self.since_hit, self.ahead) = (0.0, None, None);
            return;
        };
        if self.mine != Some(id) {
            (self.watched, self.since_hit) = (0.0, None);
        }
        let b = &self.world.bullets[id.0];
        self.watched += seconds;
        self.since_hit = self.since_hit.map(|s| s + seconds).or(b.has_hit().then_some(0.0));
        let way = b.t.speed.unit();
        let ground = if way.y < -1e-3 { b.t.at.y / -way.y } else { f64::MAX };
        let far = self.world.look_past(b.t.at, way, 300.0, 1).map_or(f64::MAX, |l| l.0).min(ground);
        self.ahead = (far < 300.0).then_some(far);
        if self.since_hit.is_some_and(|s| s > AFTER_HIT) || self.since_hit.is_none() && self.watched > NO_HIT[usize::from(self.ahead.is_none())] {
            self.left = Some(id);
        }
    }

    fn shown_pace(&self) -> f64 {
        if self.world.folk.all.first().is_some_and(|f| f.toss.is_some() || f.kick.is_some()) {
            // Hands and feet are far slower than bullets: in the slow motion for those
            // they would seem to stand still.
            return self.slower.min(HANDS);
        }
        if self.follow > 1.0 && !self.world.waits_to_fire() {
            // The camera is on the player's own bullet, and after it on what it did.
            if let Some(b) = self.followed() {
                let t = &self.world.bullets[b.0].t;
                let (speed, went) = (t.speed.length(), (t.at - self.world.bullets[b.0].start).length());
                let pace = if self.since_hit.is_some() {
                    // A spent bullet is slow by itself, and nobody wants to wait for it.
                    (self.follow * (speed / FAST).min(1.0)).max(AFTERMATH.min(self.follow))
                } else {
                    let most = (CRUISE * self.follow / speed.max(1.0)).max(1.0);
                    self.follow / (self.ahead.unwrap_or(f64::MAX).min(went) / ARRIVES).clamp(1.0, most)
                };
                return pace.max(self.slower);
            }
            if self.linger > 0.0 {
                return self.follow.min(AFTERMATH).max(self.slower);
            }
        }
        if !self.crowd.limbs.is_empty() {
            // Somewhere there is always a bullet in the air.
            self.slower
        } else if !self.world.shooting() || self.world.waits_to_fire() {
            // Who clicks again has seen enough: time runs on until the gun fires.
            1.0
        } else if self.world.close() {
            self.slower
        } else {
            (self.slower / BETWEEN).max(1.0)
        }
    }

    fn describe(&mut self, out: &mut String) {
        let s = &self.world.scene;
        for (i, m) in s.stuff.iter().enumerate() {
            let [r, g, b, a] = m.look;
            let _ = writeln!(out, "stuff {i} {} {r} {g} {b} {a}", m.name.replace(' ', "_"));
        }
        for l in &s.lands {
            let ([a, b], [c, d], [r, g, blue]) = (l.low, l.high, l.colour);
            let _ = writeln!(out, "land {a} {b} {c} {d} {r} {g} {blue} {}", l.slabs);
        }
        // People are round, heads most of all.
        let mut round = vec![0; s.forms.len()];
        for o in s.solids.iter() {
            round[o.form.0] = roundness(o).max(round[o.form.0]);
        }
        for (i, f) in s.forms.iter().enumerate() {
            let _ = write!(out, "form {i} {}", f.stuff.0);
            triangles(&skin(&f.pieces), round[i], ZERO, out);
            out.push('\n');
        }
        for (i, o) in s.solids.iter().enumerate() {
            if o.liquid_of.is_none() {
                let _ = writeln!(out, "solid {i} {} {} {} {}", o.form.0, o.name.replace(' ', "_"), P(o.at), if o.owner.is_some() { 2 } else { s.walled_in(street::scene::SolidId(i)) as u8 });
            }
        }
        for r in self.world.rounds.iter().filter(|r| r.muzzle_speed > 0.0) {
            for (k, line) in r.outlines.iter().enumerate() {
                let _ = write!(out, "shape {} {k}", r.name.replace(' ', "_"));
                for (x, w) in line {
                    let _ = write!(out, " {x:.5}:{w:.5}");
                }
                out.push('\n');
            }
        }
        let a = &self.world.air.haze;
        let _ = writeln!(out, "airbox {} {} {} {} {} {} {}", a.low[0], a.low[1], a.low[2], a.cell, a.size[0], a.size[1], a.size[2]);
        let f = &self.world.flood;
        let _ = writeln!(out, "floodbox {} {} {} {} {}", f.low[0], f.low[1], f.cell, f.size[0], f.size[1]);
        for (i, d) in self.world.drapes.iter().enumerate() {
            let c = &d.cloth;
            let (l, h) = c.bounds();
            let _ = write!(out, "cloth {i} {} {} {:.3} {:.3} ", c.size[0], c.size[1], (h.x - l.x).max(h.z - l.z), h.y - l.y);
            crate::pack::base64(&c.whole.iter().map(|w| *w as u8).collect::<Vec<_>>(), out);
            let _ = writeln!(out, " {}", d.stuff.0);
        }
        self.holes = self.world.drapes.iter().map(|d| d.holes.len()).collect();
        self.world.drapes.iter_mut().for_each(|d| d.pictured = false);
        self.crowd.describe(&self.world, out);
        out.push_str("ready\n");
        self.solids = s.solids.len();
    }

    fn remesh(&mut self, out: &mut String) {
        // Halves of broken solids come first, so that everything later is known.
        for (i, o) in self.world.scene.solids.iter().enumerate().skip(self.solids) {
            let _ = writeln!(out, "solid {i} {} {} {} 0", o.form.0, o.name.replace(' ', "_"), P(o.at));
        }
        self.solids = self.world.scene.solids.len();
        let mut last = None;
        for (body, solid) in std::mem::take(&mut self.world.moved_to) {
            if self.bodies.len() <= body && last.take().is_some() {
                out.push('\n');
            }
            while self.bodies.len() <= body {
                let b = &self.world.loose.bodies[self.bodies.len()];
                let _ = writeln!(out, "loose {} {}", self.bodies.len(), P(b.middle));
                if self.crowd.is_limb(self.bodies.len()) {
                    // Sent with all others of the same person.
                    self.bodies.push(Told::Asleep);
                    continue;
                }
                self.bodies.push(Told::Moving);
            }
            if self.world.scene.solids[solid.0].liquid_of.is_none() {
                if last != Some(body) {
                    let _ = write!(out, "{}join {body}", if last.is_some() { "\n" } else { "" });
                    last = Some(body);
                }
                let _ = write!(out, " {}", solid.0);
            }
        }
        if last.is_some() {
            out.push('\n');
        }
        for (i, told) in self.bodies.iter_mut().enumerate() {
            let b = &self.world.loose.bodies[i];
            if self.crowd.is_limb(i) {
                continue;
            }
            let now = if !b.alive { Told::Gone } else if b.asleep { Told::Asleep } else { Told::Moving };
            if now == Told::Gone && *told != now {
                let _ = writeln!(out, "drop {i}");
            } else if now == Told::Moving || now != *told {
                let t = b.turn;
                let _ = writeln!(out, "pose {i} {:.4} {:.4} {:.4} {:.4} {:.4} {:.4} {:.4} {}", b.at.x, b.at.y, b.at.z,
                    t.v.x, t.v.y, t.v.z, t.w, b.asleep as u8);
            }
            *told = now;
        }
        // A few per picture: nobody sees the difference, and no picture has to wait.
        // Something full of holes is shown less often: one hole more is hard to see.
        self.picture += 1;
        let (mut now, mut later, mut size) = (vec![], vec![], 0);
        for id in std::mem::take(&mut self.world.changed) {
            let many = self.world.scene.pieces(id).len();
            let full = now.len() >= SHAPES_PER_PICTURE || !now.is_empty() && size + many > PIECES_PER_PICTURE;
            let wait = (many / PIECES_PER_WAIT) as u64;
            if full || self.busy && many > PIECES_PER_WAIT || wait > 0 && self.shown.get(&id.0).is_some_and(|n| self.picture < n + wait) {
                later.push(id);
                continue;
            }
            size += many;
            if wait > 0 {
                self.shown.insert(id.0, self.picture);
            }
            now.push(id);
        }
        self.world.changed = later;
        for id in now {
            let s = &self.world.scene;
            if s.solids[id.0].gone {
                let _ = writeln!(out, "gone {}", id.0);
                continue;
            }
            let _ = write!(out, "mesh {}", id.0);
            // What is torn to rags has no round sides left.
            let round = if s.pieces(id).len() > RAGS { 0 } else { roundness(&s.solids[id.0]).min(1) };
            triangles(&skin(s.pieces(id)), round, s.solids[id.0].at, out);
            out.push('\n');
        }
    }

    /// What hangs in the air, only where there is something.
    fn haze(&mut self, out: &mut String) {
        // How much light a kilogram of soot, dust or steam stops, in square metres.
        const STOPS: [f32; 3] = [8000.0, 900.0, 500.0];
        // One byte each: 255 stands for eight times "dark after a metre".
        const MOST: f32 = 8.0;
        if !self.world.foggy() {
            if std::mem::take(&mut self.hazy) {
                out.push_str("air 0 0 0 0 0 0 -\n");
            }
            return;
        }
        // Half as often as it is worked out, except while a blast moves it.
        let now = self.world.time / street::air::AIR_TICK;
        let now = if self.world.air.haze.gusty() { now } else { now / 2 * 2 };
        if now == self.hazed || self.busy {
            return;
        }
        self.hazed = now;
        let h = &self.world.air.haze;
        let Some((a, b)) = h.busy else {
            if std::mem::take(&mut self.hazy) {
                out.push_str("air 0 0 0 0 0 0 -\n");
            }
            return;
        };
        self.hazy = true;
        let mut bytes = Vec::with_capacity((b[0] - a[0] + 1) * (b[1] - a[1] + 1) * (b[2] - a[2] + 1) * 3);
        for y in a[1]..=b[1] {
            for z in a[2]..=b[2] {
                for x in a[0]..=b[0] {
                    let i = h.index([x, y, z]);
                    bytes.extend((0..3).map(|k| ((h.carried[k][i] * STOPS[k] / MOST).min(1.0).sqrt() * 255.0) as u8));
                }
            }
        }
        let _ = write!(out, "air {} {} {} {} {} {} ", a[0], a[1], a[2], b[0] - a[0] + 1, b[1] - a[1] + 1, b[2] - a[2] + 1);
        crate::pack::base64(&bytes, out);
        out.push('\n');
    }

    /// The whole flight of every flake that is new.
    fn flakes(&mut self, out: &mut String) {
        let all = &mut self.world.flakes;
        if all.fresh.is_empty() {
            return;
        }
        let mut list: Vec<f32> = vec![];
        for i in std::mem::take(&mut all.fresh) {
            let f = &all.all[i];
            let (c, q) = (&f.chunk, f.chunk.turn);
            list.extend([i as f64, c.stuff as f64, f.began, c.size.x, c.size.y, c.size.z, q.v.x, q.v.y, q.v.z, q.w, f.spin.x, f.spin.y, f.spin.z, f.arcs.len() as f64].map(|v| v as f32));
            for a in &f.arcs {
                list.extend([a.begins, a.at.x, a.at.y, a.at.z, a.speed.x, a.speed.y, a.speed.z].map(|v| v as f32));
            }
        }
        let bytes: Vec<u8> = list.iter().flat_map(|v| v.to_le_bytes()).collect();
        out.push_str("flakes ");
        crate::pack::base64(&bytes, out);
        out.push('\n');
    }

    fn cloth(&mut self, out: &mut String) {
        let now = self.world.time;
        let soon = now >= self.draped + 40_000 || now < self.draped;
        for (i, d) in self.world.drapes.iter_mut().enumerate() {
            if !d.cloth.lost.is_empty() {
                let _ = write!(out, "tear {i}");
                for s in d.cloth.lost.drain(..) {
                    let _ = write!(out, " {s}");
                }
                out.push('\n');
            }
            for (s, u, v, r) in &d.holes[self.holes[i]..] {
                let _ = writeln!(out, "hole {i} {s} {u:.3} {v:.3} {r:.4}");
            }
            self.holes[i] = d.holes.len();
            if soon && !std::mem::replace(&mut d.pictured, true) {
                self.draped = now;
                let bytes: Vec<u8> = d.cloth.at.iter().flat_map(|p| p.array()).flat_map(|v| (v as f32).to_le_bytes()).collect();
                let _ = write!(out, "drape {i} ");
                crate::pack::base64(&bytes, out);
                out.push('\n');
            }
        }
    }

    /// Where it burns and how strongly, and what has gone black.
    fn fire(&mut self, out: &mut String) {
        // More flames than this look the same and only cost time.
        const MOST: usize = 240;
        for (id, much) in std::mem::take(&mut self.world.fire.blackened) {
            if !self.world.scene.solids[id.0].gone {
                let _ = writeln!(out, "char {} {much}", id.0);
            }
        }
        let now = self.world.time / street::fire::FIRE_TICK;
        let places = &self.world.fire.flames.places;
        if now == self.lit.0 || places.is_empty() && !self.lit.1 {
            return;
        }
        self.lit = (now, !places.is_empty());
        let mut strong: Vec<usize> = (0..places.len()).filter(|&i| places[i].1 > 300.0).collect();
        strong.sort_by(|&a, &b| places[b].1.total_cmp(&places[a].1).then(a.cmp(&b)));
        strong.truncate(MOST);
        out.push_str("fires");
        for i in strong {
            let ([x, y, z], watts) = places[i];
            // Moving air makes flames lean.
            let h = &self.world.air.haze;
            let (v, g) = (h.moves([x, y + 0.3, z]), h.gust([x, y + 0.3, z]));
            let lean = |k: usize| {
                let steady = v[k] * 0.15;
                (steady / (1.0 + 2.5 * steady.abs()) + g[k] * 0.3).clamp(-1.6, 1.6)
            };
            let _ = write!(out, " {x:.2} {y:.2} {z:.2} {:.1} {:.2} {:.2}", watts / 1000.0, lean(0), lean(2));
        }
        out.push('\n');
    }

    fn report(&mut self, out: &mut String) {
        self.remesh(out);
        for (old, now) in self.crowd.follow(&self.world, out) {
            (self.bodies[old], self.bodies[now]) = (Told::Moving, Told::Asleep);
        }
        self.flakes(out);
        self.cloth(out);
        self.fire(out);
        self.haze(out);
        self.crowd.report(&mut self.world, self.focus / FOCUS, out);
        for c in &self.world.scene.craters.all[self.craters..] {
            let soil = self.world.soil;
            let stuff = if c.through { soil } else { self.world.scene.land(c.x, c.z).unwrap_or(soil) };
            let _ = writeln!(out, "crater {:.3} {:.3} {:.3} {:.3} {:.3} {}", c.x, c.z, c.radius, c.deep, c.from, stuff.0);
        }
        self.craters = self.world.scene.craters.all.len();
        let mut shifted = std::mem::take(&mut self.world.shifted);
        shifted.sort();
        shifted.dedup();
        let w = &self.world;
        let (v, r) = (w.view(), w.player.recoil.body());
        let me = format!("me {} {:.3} {:.3} {} {} {} {} {:.3} {:.5} {:.5} {:.3}\n", P(w.player.body.feet), w.player.low,
            w.player.body.speed.length(), P(v.camera), P(v.shoulder), P(v.barrel), P(v.muzzle), v.reach, r.0 * 0.5, r.1 * 0.5, w.player.scoped);
        let g = &w.player.going;
        if g.failed.is_some() && !self.failures.1 {
            self.failures.0 += 1;
        }
        self.failures.1 = g.failed.is_some();
        let why = match g.failed { None => "none", Some(Fail::Tired) => "tired", Some(Fail::Hurt) => "hurt", Some(Fail::Heavy) => "heavy", Some(Fail::High) => "high" };
        let muscles = format!("muscles {:.2} {:.0} {} {} {why}\n", g.effort.fresh(), g.mass, g.climb.is_some() as u8, self.failures.0);
        if muscles != self.muscles {
            *out += &muscles;
            self.muscles = muscles;
        }
        let holds = format!("holds {} {} {} {} {} {:.5} {}\n", w.gun, w.rifle().name.replace(' ', "_"),
            w.round().map_or("beam".into(), |r| r.name.replace(' ', "_")), w.beam.is_some() as u8, w.rifle().scope,
            w.round().map_or(0.0, |r| r.rise), if w.rifle().bolt { "bolt" } else if w.rifle().single { "single" } else { "automatic" });
        if holds != self.holds {
            *out += &holds;
            self.holds = holds;
        }
        if me != self.me {
            *out += &me;
            self.me = me;
        }
        let e = &w.engine;
        let _ = writeln!(out, "now {:.6} {} {} {} {:.1} {:.7} {:.7}", w.time as f64 * 1e-6, self.pace(),
            w.shooting() as u8, e.running as u8, e.heat, e.steam, e.smoke);
        if self.left.is_some() && self.left == self.mine {
            self.mine = None;
            let _ = writeln!(out, "mine -1");
        }
        if let Some(b) = w.own_bullet().filter(|b| self.mine != Some(*b) && self.left != Some(*b)) {
            self.mine = Some(b);
            let _ = writeln!(out, "mine {}", b.0);
        }
        self.trails.resize(w.bullets.len(), 0);
        self.ended.resize(w.bullets.len(), false);
        for i in self.first..w.bullets.len() {
            let b = &w.bullets[i];
            if b.fate != Fate::Flying && std::mem::replace(&mut self.ended[i], true) {
                continue;
            }
            let fate = match b.fate { Fate::Flying => "flying", Fate::Stuck => "stuck", Fate::Gone => "gone" };
            // Pieces of a grenade are too quick to see: only where each one ends.
            let kind = &w.rounds[b.round.0];
            if kind.muzzle_speed > 0.0 || b.fate != Fate::Flying {
                let _ = writeln!(out, "round {i} {} {} {:.1} {:.1} {fate} {} {}", P(if b.fate == Fate::Flying { w.place_now(BulletId(i)) } else { b.t.at }), P(b.t.axis),
                    b.t.speed.length(), w.energy(b), kind.name.replace(' ', "_"), looks(b, kind));
            }
            for (at, speed) in &b.trail[self.trails[i].min(b.trail.len())..] {
                let _ = writeln!(out, "trail {i} {} {speed:.1}", P(*at));
            }
            self.trails[i] = b.trail.len();
        }
        while self.first < w.bullets.len() && w.bullets[self.first].fate != Fate::Flying {
            self.first += 1;
        }
        for id in &shifted {
            let b = &w.bullets[id.0];
            let _ = writeln!(out, "round {} {} {} 0 0 stuck {} {}", id.0, P(b.t.at), P(b.t.axis), w.rounds[b.round.0].name.replace(' ', "_"), looks(b, &w.rounds[b.round.0]));
        }
        for h in &w.hits[self.hits..] {
            let _ = writeln!(out, "hit {} {} {} {} {} {:.0} {:.0} {}", h.bullet.0, h.solid.0, P(h.entry), P(h.exit), P(h.facing),
                h.before, h.after, h.stuck as u8);
        }
        self.hits = w.hits.len();
        for e in &w.events[self.events..] {
            let what = match e.what {
                Happening::Shot => "shot",
                Happening::Chips => "chips",
                Happening::Broke => "broke",
                Happening::Ground => "ground",
                Happening::Struck => "struck",
                Happening::Landed => "landed",
                Happening::Burned => "burned",
                Happening::Blast => "blast",
                Happening::Blood => "blood",
                Happening::Splat => "splat",
                Happening::Pool => "pool",
                Happening::Smear => "smear",
                Happening::Print => "print",
                Happening::Dropped => "dropped",
                Happening::Jammed => "jammed",
                Happening::Handled => "handled",
                Happening::Clang => "clang",
                Happening::Crater => "crater",
            };
            let _ = writeln!(out, "spot {what} {} {} {} {} {:.3}", e.stuff.0, e.solid.map_or(-1, |s| s.0 as i64),
                P(e.at), P(e.way), e.size);
        }
        self.events = w.events.len();
        if w.time >= self.reported + REPORT || w.leaks.len() != self.leaks.len() {
            self.reported = w.time;
            let wet = self.world.flood.changed.take();
            let w = &self.world;
            if let Some((a, b)) = wet {
                let mut bytes = Vec::with_capacity((b[0] - a[0] + 1) * (b[1] - a[1] + 1) * 4);
                for z in a[1]..=b[1] {
                    for x in a[0]..=b[0] {
                        bytes.extend((0..4).map(|k| ((w.flood.depth[k][z * w.flood.size[0] + x] / 0.004).min(1.0).sqrt() * 255.0).ceil() as u8));
                    }
                }
                let _ = write!(out, "flood {} {} {} {} ", a[0], a[1], b[0] - a[0] + 1, b[1] - a[1] + 1);
                crate::pack::base64(&bytes, out);
                out.push('\n');
            }
            let mut news = |old: &mut Vec<String>, n: usize, line: String| {
                if n == old.len() {
                    old.push(String::new());
                }
                if old[n] != line {
                    *out += &line;
                    old[n] = line;
                }
            };
            for (i, l) in w.leaks.iter().enumerate() {
                let (speed, flow) = w.stream(l);
                let stuff = w.scene.vessels[l.tank.0].liquid.0;
                let (at, way) = w.now_at(l.solid, l.at, l.way);
                news(&mut self.leaks, i, format!("leak {i} {stuff} {} {} {speed:.2} {flow:.7} {:.2}\n", P(at), P(way), l.free));
            }
            for (i, v) in w.scene.vessels.iter().enumerate() {
                let t = &v.tank;
                let full = (t.level - t.floor) / (t.ceiling - t.floor);
                news(&mut self.tanks, i, format!("tank {i} {} {full:.3} {:.0}\n", v.name, t.pressure));
            }
        }
    }
}

impl Scene for StreetSession {
    fn receive(&mut self, line: &str, out: &mut String) {
        let mut words = line.split_whitespace();
        let name = words.next().unwrap_or("");
        let numbers: Option<Vec<f64>> =
            words.map(|w| w.parse::<f64>().ok().filter(|v| v.is_finite())).collect();
        let Some(numbers) = numbers else { return };
        let command = match (name, &numbers[..]) {
            ("walk", &[ahead, side]) => Command::Move { ahead, side },
            ("look", &[yaw, pitch]) => Command::Look { yaw, pitch },
            ("stance", &[s, c, a]) => Command::Stance { sprint: s != 0.0, crouch: c != 0.0, aim: a != 0.0 },
            ("jump", []) => Command::Jump,
            ("trigger", &[on]) => Command::Trigger(on != 0.0),
            ("automatic", &[on]) => Command::Automatic(on != 0.0),
            ("gun", &[n]) => Command::Gun(n.max(0.0) as usize),
            ("load", &[n]) => Command::Load(n.max(0.0) as usize),
            ("throw", []) => Command::Throw,
            ("grenade", &[n]) => Command::Grenade(n.clamp(0.0, 3.0) as u8),
            ("kick", []) => Command::Kick,
            ("prone", &[on]) => Command::Prone(on != 0.0),
            ("dodge", []) => Command::Dodge,
            ("cover", []) => Command::Cover,
            ("reload", []) => Command::Reload,
            ("swap", &[n]) => Command::Swap(n.max(0.0) as usize),
            ("mend", []) => Command::Mend,
            ("aid", &[on]) => Command::Aid(on != 0.0),
            ("take", []) => Command::Take,
            ("sense", &[on]) => Command::Sense(on != 0.0),
            // For pictures and tests: a grenade that goes off right here.
            ("wreck", &[x, y, z]) => {
                self.world.explode(V3 { x, y, z }, ZERO);
                return;
            }
            ("fire", &[on]) => Command::Fire(on != 0.0),
            ("fog", &[on]) => Command::Fog(on != 0.0),
            ("rapier", &[on]) => Command::Rapier(on != 0.0),
            ("teleport", &[d]) => Command::Teleport(d),
            ("slow", &[n]) => {
                self.slower = n.clamp(1.0, 10_000.0);
                return;
            }
            ("follow", &[n]) => {
                self.follow = n.clamp(1.0, 10_000.0);
                return;
            }
            ("film", &[seconds]) => {
                self.film = true;
                self.film_time += seconds.clamp(0.0, 0.1);
                return;
            }
            ("outfit", &[n]) if !self.crowd.limbs.is_empty() => {
                // Another set of gear, and a battle that begins anew with it.
                let sets = ["light", "player", "heavy"];
                let (text, n) = (self.texts.last_mut().unwrap(), (n.max(0.0) as usize).min(2));
                if let Some(i) = text.find("people = ").map(|i| i + 9) {
                    let end = text[i..].find(' ').map_or(text.len(), |e| i + e);
                    if sets.contains(&&text[i..end]) {
                        text.replace_range(i..end, sets[n]);
                    }
                }
                return self.receive("reset", out);
            }
            ("reset", []) => {
                let (feet, senseless) = (self.world.player.body.feet, self.world.senseless);
                let (gun, load) = (self.world.gun, self.world.rifle().loaded);
                let (fire, fog, rapier) = (!self.world.fire.off, self.world.foggy(), self.world.rapier.is_some());
                if let Ok(fresh) = StreetSession::new(std::mem::take(&mut self.texts)) {
                    let (slower, film, follow) = (self.slower, self.film, self.follow);
                    *self = fresh;
                    (self.slower, self.film, self.follow) = (slower, film, follow);
                    if self.crowd.limbs.is_empty() {
                        self.world.player.body.feet = feet;
                    }
                    self.world.command(Command::Sense(!senseless));
                    self.world.command(Command::Gun(gun));
                    self.world.command(Command::Load(load));
                    self.world.command(Command::Fire(fire));
                    self.world.command(Command::Fog(fog));
                    self.world.command(Command::Rapier(rapier));
                }
                self.mine = None;
                *out += "clear\n";
                return;
            }
            _ => return,
        };
        self.world.command(command);
    }

    fn advance(&mut self, seconds: f64, out: &mut String) {
        let arrived = std::time::Instant::now();
        if !self.started {
            self.started = true;
            self.describe(out);
        }
        let seconds = if self.film { std::mem::take(&mut self.film_time) } else { seconds };
        let most_work = (seconds * WORK_SHARE).clamp(MOST_WORK[0], MOST_WORK[1]);
        self.owed = (self.owed + seconds).min(MOST_SECONDS);
        let mut left = MOST_STEPS;
        // Danger slows time down at once, and lets it go again in a third of a second.
        let easing = (seconds * 6.0).min(1.0);
        let begun = std::time::Instant::now();
        self.watch(seconds);
        // What a bullet did is looked at for a moment, but only where the camera still is.
        let over = self.left.is_some() && self.left == self.world.own_bullet();
        self.linger = if self.followed().is_some() { LINGER } else if over { 0.0 } else { (self.linger - seconds).max(0.0) };
        self.alarm += (1.0 - self.alarm) * easing;
        self.focus = (self.focus + if self.alarm > TIRED { -seconds } else { seconds * REST }).clamp(0.0, FOCUS);
        loop {
            if !self.crowd.limbs.is_empty() {
                let most = if self.focus > 0.0 { f64::MAX } else { TIRED };
                self.alarm = self.alarm.max(self.world.wants_slow().min(most));
            }
            // In strong slow motion a step is divided, so that it always fits in the
            // time of a picture.
            let most = (SMOOTH * 1e6 / self.pace()) as u64 / FLY * FLY;
            let cost = self.world.next_step().min(most.max(FLY)) as f64 * 1e-6 * self.pace();
            if cost > self.owed {
                break;
            }
            if left == 0 {
                self.owed = 0.0;
                break;
            }
            // When a lot breaks at once, time passes a bit slower for a moment. The
            // steps stay the same, so the result does too.
            if !self.film && begun.elapsed().as_secs_f64() > most_work {
                break;
            }
            left -= 1;
            self.owed -= cost;
            self.world.step_within(most);
        }
        // Up to three pictures (0.05 s) late: nobody sees that, but a late picture stutters.
        self.busy = arrived.elapsed().as_secs_f64() > HEAVY && self.waited < 3;
        self.waited = if self.busy { self.waited + 1 } else { 0 };
        self.report(out);
        let _ = writeln!(out, "work {:.1}", arrived.elapsed().as_secs_f64() * 1e3);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use street::scene::SolidId;

    fn load(files: &[&str]) -> StreetSession {
        StreetSession::new(files.iter().map(|n| {
            std::fs::read_to_string(format!("{}/../../content/{n}.txt", env!("CARGO_MANIFEST_DIR"))).unwrap()
        }).collect()).unwrap()
    }

    fn session() -> StreetSession {
        load(&FILES)
    }

    fn battle() -> StreetSession {
        load(&[&FILES[..], &BATTLE[..]].concat())
    }

    fn burst(slow: &str) -> (StreetSession, String) {
        let (mut s, mut out) = (session(), String::new());
        for l in [slow, "look 0.02 -0.06", "stance 0 0 1", "trigger 1"] {
            s.receive(l, &mut out);
        }
        for _ in 0..4000 {
            s.advance(1.0 / 60.0, &mut out);
            if (0..s.world.bullets.len()).filter(|&i| !s.world.is_splinter(street::scene::BulletId(i))).count() >= 4 {
                s.receive("trigger 0", &mut out);
                if !s.world.shooting() {
                    break;
                }
            }
        }
        (s, out)
    }

    fn check_lines(out: &str, names: &[&str]) {
        let list = include_str!("../../../protocol/messages.txt").split("---- Street scene").nth(1).unwrap();
        let known: Vec<Vec<&str>> =
            list.lines().filter_map(|l| l.strip_prefix("down ")).map(|l| l.split(' ').collect()).collect();
        for line in out.lines() {
            let words = line.split(' ').count();
            let k = known.iter().find(|k| line.split(' ').next() == Some(k[0])).expect(line);
            let any = k.last().is_some_and(|l| l.len() > 3 && l.ends_with("..."));
            let ok = any && words >= k.len() || if k.last() == Some(&"...") { words >= k.len() - 1 && (words + 1 - k.len()) % 3 == 0 } else { words == k.len() };
            assert!(ok, "{line}");
        }
        for name in names {
            assert!(out.lines().any(|l| l.split(' ').next() == Some(name)), "never sent {name}");
        }
    }

    /// Every line sent in the street scene matches the message list.
    #[test]
    fn messages_match_the_list() {
        let (_, out) = burst("slow 20");
        check_lines(&out, &["solid", "ready", "mesh", "me", "now", "round", "trail", "hit", "spot", "tank"]);
    }

    /// In a battle everything about the people is sent the way the list says, limbs
    /// are never sent twice, and a restart puts everybody back.
    #[test]
    fn a_battle_is_told_in_full() {
        let (mut s, mut out) = (battle(), String::new());
        s.advance(0.0, &mut out);
        s.receive("throw", &mut out);
        let (mut times, mut sizes) = (vec![], vec![]);
        for _ in 0..600 {
            let old = out.len();
            let t = std::time::Instant::now();
            s.advance(1.0 / 60.0, &mut out);
            times.push(t.elapsed().as_secs_f64() * 1e3);
            sizes.push((out.len() - old) / 1024);
        }
        check_lines(&out, &["fighter", "limb", "parts", "people", "wound", "voice", "shout", "health", "ails", "gear", "sides", "danger", "crater"]);
        let lines: Vec<&str> = out.lines().filter(|l| l.starts_with("pose") || l.starts_with("limb")).collect();
        for limb in s.crowd.limbs.iter().flatten() {
            let last = |what: &str| lines.iter().rposition(|l| l.starts_with(&format!("{what} {limb} ")));
            assert!(last("pose") < last("limb"), "{limb} is placed twice");
        }
        let mut by: std::collections::BTreeMap<&str, usize> = Default::default();
        out.lines().for_each(|l| *by.entry(l.split(' ').next().unwrap()).or_default() += l.len() / 600);
        println!("bytes per picture: {:?}", by.iter().filter(|b| *b.1 > 200).collect::<Vec<_>>());
        times.sort_by(f64::total_cmp);
        sizes.sort();
        println!("battle, {:.1} s of it: ms per picture middle {:.2}, 1 in 20 {:.2}, worst {:.2}; KB sent: middle {}, most {}", s.world.time as f64 * 1e-6, times[300], times[570], times[599], sizes[300], sizes[599]);
        s.receive("reset", &mut out);
        assert!(out.ends_with("clear\n") && s.world.time == 0 && s.world.folk.all.len() == 20);
    }

    /// Three sets of gear: the heavier one stops a rifle bullet in the back, and costs speed.
    #[test]
    fn gear_is_a_trade_off() {
        let (mut s, mut out) = (battle(), String::new());
        let mut mass = vec![];
        for n in 0..3 {
            s.receive(&format!("outfit {n}"), &mut out);
            assert!(s.world.time == 0 && s.world.folk.all.len() == 20);
            for _ in 0..10 {
                s.advance(1.0 / 60.0, &mut out);
            }
            mass.push((s.world.player.going.mass, s.world.player.going.quick()));
        }
        println!("kilograms and share of the usual speed: {mass:.2?}");
        assert!(mass.windows(2).all(|m| m[1].0 > m[0].0 + 3.0 && m[1].1 < m[0].1));
    }

    /// Slow motion only changes how fast you watch, never what the bullets do.
    #[test]
    fn slow_motion_does_not_change_the_result() {
        let hits = |s: &StreetSession| s.world.hits.iter().map(|h| (h.solid, h.after.to_bits())).collect::<Vec<(SolidId, u64)>>();
        let (a, b) = (burst("slow 1").0, burst("slow 30").0);
        let n = hits(&a).len().min(hits(&b).len()).min(4);
        assert!(n > 2);
        // Later shots can differ, because the trigger was let go at another time.
        assert_eq!(hits(&a)[..n], hits(&b)[..n]);
    }

    /// Prints how long each picture's share of work takes while the trigger is held.
    #[test]
    fn work_per_picture_stays_small() {
        let (mut s, mut out) = (session(), String::new());
        s.advance(0.0, &mut out);
        s.receive("trigger 1", &mut out);
        let (mut times, mut sizes) = (vec![], vec![]);
        for i in 0..420 {
            out.clear();
            s.receive(&format!("look {} -0.06", 0.16 - 0.32 * i as f64 / 420.0), &mut out);
            let t = std::time::Instant::now();
            s.advance(1.0 / 60.0, &mut out);
            times.push(t.elapsed().as_secs_f64() * 1e3);
            sizes.push(out.len() / 1024);
        }
        times.sort_by(f64::total_cmp);
        sizes.sort();
        println!("ms: middle {:.2}, 1 in 20 {:.2}, worst {:.2}; KB sent: 1 in 20 {}, most {}", times[210], times[400], times[419], sizes[400], sizes[419]);
        assert!(times[400] < 16.0);
    }

    /// The physics button reaches the simulation, and starting anew keeps the choice.
    #[test]
    fn the_physics_button_works_and_lasts() {
        let (mut s, mut out) = (battle(), String::new());
        assert!(s.world.rapier.is_some());
        s.receive("rapier 0", &mut out);
        assert!(s.world.rapier.is_none());
        s.receive("reset", &mut out);
        assert!(s.world.rapier.is_none());
        s.receive("rapier 1", &mut out);
        assert!(s.world.rapier.is_some());
    }

    /// A whole battle, a minute of it, as the screen asks for it: 60 times per
    /// second. Later in a battle there is much more damage, blood and rubble, and
    /// it must not get slower then. Run by hand, it takes a while:
    /// cargo test --release -p server whole_battle -- --ignored --nocapture
    #[test]
    #[ignore]
    fn whole_battle_never_stutters() {
        let (mut s, mut out) = (battle(), String::new());
        s.advance(0.0, &mut out);
        s.receive("sense 0", &mut out);
        let mut all: Vec<(f64, usize, u64, f64, String)> = vec![];
        let seconds: f64 = std::env::var("SECONDS").ok().and_then(|v| v.parse().ok()).unwrap_or(75.0);
        // Another number is another battle.
        let vary: f64 = std::env::var("VARY").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0);
        let mut i = 0;
        while (s.world.time as f64) < seconds * 1e6 {
            i += 1;
            out.clear();
            s.receive(&format!("look {:.4} -0.02", -1.57 + 0.5 * (i as f64 * (0.01 + 0.0007 * vary)).sin()), &mut out);
            if i % 90 == 0 || i % 90 == 20 {
                s.receive(&format!("trigger {}", u8::from(i % 90 == 0)), &mut out);
            }
            if i % 600 == 0 {
                s.receive("reload", &mut out);
            }
            let before = s.world.time;
            let spent = s.world.spent;
            let t = std::time::Instant::now();
            s.advance(1.0 / 60.0, &mut out);
            let ms = t.elapsed().as_secs_f64() * 1e3;
            let parts: Vec<String> = s.world.spent.iter().zip(&spent).map(|(a, b)| format!("{:.0}", (a - b) * 1e3)).collect();
            let mut lines: Vec<&str> = out.lines().collect();
            lines.sort_by_key(|l| std::cmp::Reverse(l.len()));
            let big = lines.iter().take(3).map(|l| format!("{} {}k", l.split(' ').take(2).map(|w| &w[..w.len().min(12)]).collect::<Vec<_>>().join(" "), l.len() / 1024)).collect::<Vec<_>>().join(", ");
            let moving = s.world.loose.bodies.iter().filter(|b| b.alive && !b.asleep).count();
            let named = lines.iter().take(1).filter_map(|l| l.strip_prefix("mesh ")?.split(' ').next()?.parse::<usize>().ok()).map(|id| format!("{} of {} pieces", s.world.scene.solids[id].name, s.world.scene.pieces(SolidId(id)).len())).collect::<String>();
            let big = format!("bullets, damage, falling, people, air {}, {moving} moving; {big} {named}", parts.join(" "));
            if std::env::var("WHAT").is_ok() && i % 300 == 0 {
                let mut names = std::collections::BTreeMap::new();
                for b in s.world.loose.bodies.iter().filter(|b| b.alive && !b.asleep) {
                    let d = &s.world.scene.solids[b.parts[0] as usize];
                    let n = names.entry(format!("{}{}", if b.led { "led " } else { "" }, d.name)).or_insert((0, 0.0));
                    (n.0, n.1) = (n.0 + 1, n.1 + b.mass);
                }
                let mut names: Vec<_> = names.into_iter().collect();
                names.sort_by_key(|n| std::cmp::Reverse(n.1.0));
                println!("WHAT {:.0} s: {}", s.world.time as f64 * 1e-6, names.iter().take(9).map(|(n, (k, m))| format!("{k} {n} {m:.1} kg")).collect::<Vec<_>>().join(", "));
            }
            all.push((ms, out.len() / 1024, s.world.time / 1000, (s.world.time - before) as f64 / 16_667.0, big));
        }
        for part in all.chunks(all.len().div_ceil(5)) {
            let mut ms: Vec<f64> = part.iter().map(|a| a.0).collect();
            let mut kb: Vec<usize> = part.iter().map(|a| a.1).collect();
            ms.sort_by(f64::total_cmp);
            kb.sort();
            let n = part.len();
            let pace = part.iter().map(|a| a.3).sum::<f64>() / n as f64;
            println!("from {:3.0} s: ms per picture: middle {:.1}, 1 in 20 {:.1}, 1 in 100 {:.1}, worst {:.1}; KB: middle {}, 1 in 20 {}, most {}; speed of time {pace:.2}",
                part[0].2 as f64 * 1e-3, ms[n / 2], ms[n * 19 / 20], ms[n * 99 / 100], ms[n - 1], kb[n / 2], kb[n * 19 / 20], kb[n - 1]);
        }
        let mut worst: Vec<_> = all.iter().collect();
        worst.sort_by(|a, b| b.0.total_cmp(&a.0));
        for w in &worst[..30] {
            println!("  {:.1} ms at {:.2} s, {} KB: {}", w.0, w.2 as f64 * 1e-3, w.1, w.4);
        }
        let late = all.iter().filter(|a| a.0 > 16.7).count();
        println!("late: {late} of {}", all.len());
        assert!(late * 200 < all.len(), "{late} of {} pictures were late", all.len());
    }

    /// A grenade that isn't cooked goes back into the pocket at any moment before it leaves
    /// the hand, also while the camera follows a bullet, and time never seems to stand still.
    #[test]
    fn a_grenade_goes_back_into_the_pocket() {
        for (wait, release, ride) in [(1, false, false), (20, false, false), (60, true, false), (200, false, true), (30, false, true)] {
            let (mut s, mut out) = (battle(), String::new());
            s.receive("sense 0", &mut out);
            s.receive(if ride { "follow 500" } else { "follow 0" }, &mut out);
            let steps = |s: &mut StreetSession, n: usize| {
                let from = s.world.time;
                (0..n).for_each(|_| s.advance(1.0 / 60.0, &mut String::new()));
                (s.world.time - from) as f64 * 1e-6 * 60.0 / n.max(1) as f64
            };
            steps(&mut s, 20);
            if ride {
                s.receive("trigger 1", &mut out);
                steps(&mut s, 3);
                s.receive("trigger 0", &mut out);
                assert!(s.pace() > 20.0, "the camera should be on a bullet, {}", s.pace());
            }
            let had = s.world.folk.all[0].mind.grenades;
            s.receive("grenade 1", &mut out);
            let share = steps(&mut s, wait);
            assert!(share > 0.2, "{wait} {ride}: time runs at {share:.3}");
            assert!(s.world.folk.all[0].toss.is_some());
            if release {
                s.receive("grenade 0", &mut out);
                steps(&mut s, 1);
            }
            s.receive("grenade 3", &mut out);
            steps(&mut s, 60);
            let f = &s.world.folk.all[0];
            assert!(f.mind.grenades == had && f.toss.is_none(), "{wait} {release} {ride}: {} of {had}", f.mind.grenades);
        }
        // A cooked one can't be put away.
        let (mut s, mut out) = (battle(), String::new());
        let had = s.world.folk.all[0].mind.grenades;
        for l in ["grenade 1", "grenade 2"] {
            s.receive(l, &mut out);
        }
        (0..60).for_each(|_| s.advance(1.0 / 60.0, &mut out));
        s.receive("grenade 3", &mut out);
        assert!(s.world.folk.all[0].toss.is_some() && s.world.folk.all[0].mind.grenades == had - 1);
    }

    /// At 200 m a bullet needs about a third of a second, in real time as well.
    #[test]
    fn real_time_is_real() {
        let (mut s, mut out) = (session(), String::new());
        for l in ["teleport 200", "automatic 0", "trigger 1"] {
            s.receive(l, &mut out);
        }
        let mut seconds = 0.0;
        while s.world.hits.is_empty() && seconds < 3.0 {
            s.advance(1.0 / 60.0, &mut out);
            seconds += 1.0 / 60.0;
        }
        assert!((0.3..0.45).contains(&seconds), "{seconds}");
        assert_eq!(FLY, 10);
    }

    /// After a shot was watched in slow motion, a new click fires within half a
    /// second, at every speed of the slow motion. And the world never stands still.
    #[test]
    fn slow_motion_never_blocks_the_trigger() {
        for slow in [5, 20, 100, 500, 2000] {
            let (mut s, mut out) = (session(), String::new());
            let bullets = |s: &StreetSession| (0..s.world.bullets.len()).map(street::scene::BulletId).filter(|&i| !s.world.is_splinter(i)).collect::<Vec<_>>();
            for l in ["automatic 0", "look 0.02 -0.06", "stance 0 0 1"] {
                s.receive(l, &mut out);
            }
            for _ in 0..30 {
                s.advance(1.0 / 60.0, &mut out);
            }
            s.receive(&format!("slow {slow}"), &mut out);
            for shot in 1..=3 {
                s.receive("trigger 1", &mut out);
                s.receive("trigger 0", &mut out);
                let mut pictures = 0;
                while bullets(&s).len() < shot {
                    s.advance(1.0 / 60.0, &mut out);
                    pictures += 1;
                    assert!(pictures <= 30, "{slow} times slower: shot {shot} does not come");
                }
                // Watch it until it is stuck, or click again while it still flies.
                while shot != 2 && bullets(&s).iter().any(|i| s.world.bullets[i.0].fate == Fate::Flying) {
                    let before = s.world.time;
                    for _ in 0..3 {
                        s.advance(1.0 / 60.0, &mut out);
                    }
                    assert!(s.world.time > before, "{slow} times slower: time stands still");
                }
            }
        }
    }

    /// In the battle the player's bullet can be followed: time runs 500 times slower
    /// while it is near somebody, and normally again after it stopped.
    #[test]
    fn a_bullet_is_followed_in_the_battle() {
        let (mut s, mut out) = (battle(), String::new());
        for l in ["sense 0", "follow 500", "automatic 0"] {
            s.receive(l, &mut out);
        }
        for _ in 0..30 {
            s.advance(1.0 / 60.0, &mut out);
        }
        assert!(s.pace() < 1.5);
        for _ in 0..2 {
            out.clear();
            s.receive("trigger 1", &mut out);
            s.receive("trigger 0", &mut out);
            let mut paces = vec![];
            for _ in 0..1800 {
                s.advance(1.0 / 60.0, &mut out);
                paces.push(s.pace());
                if paces.len() > 30 && s.pace() < 1.5 {
                    break;
                }
            }
            assert!(out.contains("\nmine "), "not told whose bullet it is");
            assert!(paces.contains(&500.0) && paces.last().unwrap() < &1.5, "{:?} {}", paces.last(), paces.len());
            eprintln!("followed for {:.1} s", paces.len() as f64 / 60.0);
        }
    }

    /// The camera on a bullet never rushes: time runs faster only on a long empty way, and
    /// gently, so the last two metres before the first hit are seen in full slow motion.
    /// After that hit the camera soon comes back, however far the bullet still flies.
    #[test]
    fn the_bullet_camera_neither_rushes_nor_lingers() {
        for (look, slower) in [("look 0 -0.02", 100.0), ("look 0.3 -0.05", 500.0), ("look -0.2 -0.12", 100.0), ("look 0.5 0.5", 100.0)] {
            let (mut s, mut out) = (battle(), String::new());
            s.world.folk.calm = true;
            for l in ["sense 0", &format!("follow {slower}"), "automatic 0", look, "stance 0 0 1"] {
                s.receive(l, &mut out);
            }
            for _ in 0..60 {
                s.advance(1.0 / 60.0, &mut out);
            }
            s.receive("trigger 1", &mut out);
            s.receive("trigger 0", &mut out);
            let (mut before, mut after, mut old, mut quickest, mut last) = (0, 0, slower, 1.0f64, vec![]);
            while s.mine.is_none() {
                s.advance(1.0 / 60.0, &mut out);
            }
            let id = s.mine.unwrap();
            while s.mine.is_some() && s.followed() == Some(id) && before + after < 2000 {
                s.advance(1.0 / 60.0, &mut out);
                if s.followed() != Some(id) {
                    break;
                }
                let hit = s.since_hit.is_some();
                if hit { after += 1 } else {
                    before += 1;
                    last.push(s.pace());
                    quickest = quickest.max(old / s.pace());
                    old = s.pace();
                }
            }
            println!("{look}, {slower} times: {:.1} s to the first hit, {:.1} s after it, fastest {:.0}, just before the hit {:.0}", before as f64 / 60.0, after as f64 / 60.0, last.iter().fold(f64::MAX, |a, b| a.min(*b)), last.last().unwrap_or(&0.0));
            assert!(quickest < 1.5 && before < 750 && after < 100, "{quickest} {before} {after}");
            assert!(after == 0 || *last.last().unwrap() > 0.6 * slower, "{:?}", last.last());
        }
    }
}
