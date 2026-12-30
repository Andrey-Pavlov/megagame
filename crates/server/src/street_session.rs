//! The street scene as lines of text. The list is in protocol/messages.txt.

use crate::Scene;
use crate::pack::triangles;
use mechanics::{skin::skin, space::{V3, ZERO}};
use std::fmt::Write;
use street::{world::{Fate, Happening}, Command, World};

pub const FILES: [&str; 6] = ["materials", "ammo", "weapons", "holds", "street_car", "street_house"];

/// Never catch up more than this. The rest is dropped: slower, not bigger steps.
const MOST_SECONDS: f64 = 0.05;
/// New shapes per picture: at most this many, and only as long as they are small.
const SHAPES_PER_PICTURE: usize = 20;
const PIECES_PER_PICTURE: usize = 400;
/// Share of a picture's time that may go into work before the picture goes
/// first, and the limits of that in seconds.
const WORK_SHARE: f64 = 0.7;
const MOST_WORK: [f64; 2] = [0.005, 0.03];
const MOST_STEPS: u32 = 5_000;
const BETWEEN: f64 = 15.0;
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
    /// Solids and loose bodies the screen has heard of.
    solids: usize,
    bodies: Vec<Told>,
    leaks: Vec<String>,
    tanks: Vec<String>,
    reported: u64,
    me: String,
    holds: String,
    /// Which moment of the air the screen has, and whether it held anything.
    hazed: u64,
    hazy: bool,
    /// Holes in each cloth that the screen knows.
    holes: Vec<usize>,
    draped: u64,
    /// When the flames were last told, and whether there were any.
    lit: (u64, bool),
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
    World::new(&t[0], &t[1], &t[2], &t[3], &t[4], &t[5])
}

/// Shape of a bullet: how blunt, how flat on one side, which side, how flared.
fn looks(b: &street::world::Bullet, kind: &street::world::Round) -> String {
    let part = |joules: f64| mechanics::dent::share(joules, kind.opening);
    let (flank, base, s) = (part(b.dent.flank), part(b.dent.base), b.dent.side);
    format!("{} {flank:.2} {base:.2} {:.2} {:.2} {:.2}", b.stage, s.x, s.y, s.z)
}

impl StreetSession {
    pub fn new(texts: Vec<String>) -> Result<StreetSession, String> {
        let world = build(&texts)?;
        Ok(StreetSession {
            texts, world, slower: 1.0, owed: 0.0, started: false, film: false, film_time: 0.0, hits: 0, events: 0, trails: vec![], ended: vec![],
            first: 0, solids: 0, bodies: vec![], leaks: vec![], tanks: vec![], reported: 0, me: String::new(), holds: String::new(), hazed: 0, hazy: false, holes: vec![], draped: 0, lit: (0, false),
        })
    }

    pub fn pace(&self) -> f64 {
        if !self.world.shooting() {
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
        for (i, f) in s.forms.iter().enumerate() {
            let _ = write!(out, "form {i} {}", f.stuff.0);
            triangles(&skin(&f.pieces), ZERO, out);
            out.push('\n');
        }
        for (i, o) in s.solids.iter().enumerate() {
            if o.liquid_of.is_none() {
                let _ = writeln!(out, "solid {i} {} {} {} {}", o.form.0, o.name.replace(' ', "_"), P(o.at), s.walled_in(street::scene::SolidId(i)) as u8);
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
        let (mut now, mut size) = (0, 0);
        for id in &self.world.changed {
            size += self.world.scene.pieces(*id).len();
            if now >= SHAPES_PER_PICTURE || now > 0 && size > PIECES_PER_PICTURE {
                break;
            }
            now += 1;
        }
        for id in self.world.changed.drain(..now).collect::<Vec<_>>() {
            let s = &self.world.scene;
            if s.solids[id.0].gone {
                let _ = writeln!(out, "gone {}", id.0);
                continue;
            }
            let _ = write!(out, "mesh {}", id.0);
            triangles(&skin(s.pieces(id)), s.solids[id.0].at, out);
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
        if now == self.hazed {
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
        self.cloth(out);
        self.fire(out);
        self.haze(out);
        let mut shifted = std::mem::take(&mut self.world.shifted);
        shifted.sort();
        shifted.dedup();
        let w = &self.world;
        let (v, r) = (w.view(), w.player.recoil.body());
        let me = format!("me {} {:.3} {:.3} {} {} {} {} {:.3} {:.5} {:.5}\n", P(w.player.body.feet), w.player.low,
            w.player.body.speed.length(), P(v.camera), P(v.shoulder), P(v.barrel), P(v.muzzle), v.reach, r.0 * 0.5, r.1 * 0.5);
        let holds = format!("holds {} {} {} {}\n", w.gun, w.rifle().name.replace(' ', "_"),
            w.round().map_or("beam".into(), |r| r.name.replace(' ', "_")), w.beam.is_some() as u8);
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
                let _ = writeln!(out, "round {i} {} {} {:.1} {:.1} {fate} {} {}", P(b.t.at), P(b.t.axis),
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
                let mut bytes = Vec::with_capacity((b[0] - a[0] + 1) * (b[1] - a[1] + 1) * 3);
                for z in a[1]..=b[1] {
                    for x in a[0]..=b[0] {
                        bytes.extend((0..3).map(|k| ((w.flood.depth[k][z * w.flood.size[0] + x] / 0.004).min(1.0).sqrt() * 255.0).ceil() as u8));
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
            // For pictures and tests: a grenade that goes off right here.
            ("wreck", &[x, y, z]) => {
                self.world.explode(V3 { x, y, z }, ZERO);
                return;
            }
            ("fire", &[on]) => Command::Fire(on != 0.0),
            ("fog", &[on]) => Command::Fog(on != 0.0),
            ("teleport", &[d]) => Command::Teleport(d),
            ("slow", &[n]) => {
                self.slower = n.clamp(1.0, 10_000.0);
                return;
            }
            ("film", &[seconds]) => {
                self.film = true;
                self.film_time += seconds.clamp(0.0, 0.1);
                return;
            }
            ("reset", []) => {
                let feet = self.world.player.body.feet;
                let (gun, load) = (self.world.gun, self.world.rifle().loaded);
                let (fire, fog) = (!self.world.fire.off, self.world.foggy());
                if let Ok(fresh) = StreetSession::new(std::mem::take(&mut self.texts)) {
                    let (slower, film) = (self.slower, self.film);
                    *self = fresh;
                    (self.slower, self.film) = (slower, film);
                    self.world.player.body.feet = feet;
                    self.world.command(Command::Gun(gun));
                    self.world.command(Command::Load(load));
                    self.world.command(Command::Fire(fire));
                    self.world.command(Command::Fog(fog));
                }
                *out += "clear\n";
                return;
            }
            _ => return,
        };
        self.world.command(command);
    }

    fn advance(&mut self, seconds: f64, out: &mut String) {
        if !self.started {
            self.started = true;
            self.describe(out);
        }
        let seconds = if self.film { std::mem::take(&mut self.film_time) } else { seconds };
        let most_work = (seconds * WORK_SHARE).clamp(MOST_WORK[0], MOST_WORK[1]);
        self.owed = (self.owed + seconds).min(MOST_SECONDS);
        let mut left = MOST_STEPS;
        let begun = std::time::Instant::now();
        loop {
            let cost = self.world.next_step() as f64 * 1e-6 * self.pace();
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
            self.world.step();
        }
        self.report(out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use street::{scene::SolidId, world::FLY};

    fn session() -> StreetSession {
        StreetSession::new(FILES.iter().map(|n| {
            std::fs::read_to_string(format!("{}/../../content/{n}.txt", env!("CARGO_MANIFEST_DIR"))).unwrap()
        }).collect()).unwrap()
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

    /// Every line sent in the street scene matches the message list.
    #[test]
    fn messages_match_the_list() {
        let list = include_str!("../../../protocol/messages.txt").split("---- Street scene").nth(1).unwrap();
        let known: Vec<Vec<&str>> =
            list.lines().filter_map(|l| l.strip_prefix("down ")).map(|l| l.split(' ').collect()).collect();
        let (_, out) = burst("slow 20");
        for line in out.lines() {
            let words = line.split(' ').count();
            let k = known.iter().find(|k| line.split(' ').next() == Some(k[0])).expect(line);
            let any = k.last().is_some_and(|l| l.len() > 3 && l.ends_with("..."));
            let ok = any && words >= k.len() || if k.last() == Some(&"...") { words >= k.len() - 1 && (words + 1 - k.len()) % 3 == 0 } else { words == k.len() };
            assert!(ok, "{line}");
        }
        for name in ["solid", "ready", "mesh", "me", "now", "round", "trail", "hit", "spot", "tank"] {
            assert!(out.lines().any(|l| l.split(' ').next() == Some(name)), "never sent {name}");
        }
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
}
