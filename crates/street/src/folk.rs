//! People: a body of real solids around a skeleton that is moved by the pose, and
//! what wounds do to them. Bullets, fragments and beams treat them like anything
//! else. Someone who faints or dies goes limp: then only joints and gravity move
//! them.

use crate::{
    brain::{Act, Known, Mind, Skill},
    build::list,
    kit::{Arm, Busy, Lying},
    scene::{Link, SolidId, StuffId},
    world::{Event, Happening, World, TICK},
};
use mechanics::{
    chance::Chance, datafile::{read, Entry}, loose::{Body, Tie, Weight}, math::{sin_cos, PI}, pierce::{self, Piece},
    carve::{Shape, Tool}, recoil::Recoil, space::{side, v3, Turn, V3, ZERO}, vitals::{Path, Plan, Vitals, Voice}, walker::Walker, roads::Roads,
};

pub const POSE_TICK: u64 = 4 * TICK;
const LIVE_TICK: u64 = 50 * TICK;
pub(crate) const UP: V3 = v3(0.0, 1.0, 0.0);
/// Upper arm and lower arm to the grip, thigh and shin.
const ARM: (f64, f64) = (0.29, 0.34);
const LEG: (f64, f64) = (0.43, 0.41);
/// A part hangs on as long as its flesh is this close to the joint (m).
const HANGS: f64 = 0.055;

/// With less than this share of its flesh left and the bone broken, a limb tears off:
/// what is left there was stretched and torn as well.
const LAST_STRANDS: f64 = 0.62;

/// Whose body a solid belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Owner {
    pub who: usize,
    pub part: usize,
    /// It carries the part: the rest hangs on it.
    pub main: bool,
    pub flesh: bool,
}

/// One sort of person: what they wear and carry.
pub struct Kind {
    pub name: String,
    pub gun: usize,
    /// Forms per part: flesh, bone, armour.
    parts: Vec<Vec<(crate::scene::FormId, bool)>>,
    pub armor: bool,
    pub skill: Skill,
    /// Weapons with their magazines.
    pub arms: Vec<Arm>,
    pub grenades: u32,
}

/// What people call to each other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shout {
    Contact,
    Flank,
    Grenade,
    Throwing,
    Reload,
    Covering,
    Pinned,
    Advance,
    Helping,
    Hit,
    ManDown,
    Medic,
}

pub struct Fighter {
    pub side: u8,
    pub kind: usize,
    pub body: Walker,
    pub yaw: f64,
    pub pitch: f64,
    /// 0 standing, 1 crouched, 1.7 as small as possible behind something.
    pub low: f64,
    /// 0 on the feet, 1 on the belly.
    pub down: f64,
    /// How low the legs are asked to go, and how fast it changes.
    pub low_wish: f64,
    pub low_rate: f64,
    pub prone: bool,
    pub down_rate: f64,
    pub lean: f64,
    pub gun: usize,
    pub load: usize,
    pub armed: bool,
    pub arms: Vec<Arm>,
    /// Which of them is in the hands.
    pub held: usize,
    pub busy: Option<(Busy, f64)>,
    pub mind: Mind,
    pub barrel: V3,
    pub shoulder: V3,
    pub vitals: Vitals,
    /// The solid that carries each part.
    pub mains: Vec<SolidId>,
    pub solids: Vec<SolidId>,
    /// Per part: it still hangs on its parent.
    pub joined: Vec<bool>,
    pub limp: bool,
    /// Getting up: where everything was, and how far that is done.
    rising: Option<(Vec<(V3, Turn)>, f64)>,
    stride: f64,
    pub recoil: Recoil,
    pub(crate) kicks: Vec<(u64, f64)>,
    /// A hit bends the body for a moment.
    flinch: V3,
    /// Millilitres that ran out and did not land yet, per bleed.
    pending: Vec<f64>,
    pub voice: Voice,
    /// Busy with first aid: on whom, and seconds left.
    pub aids: Option<(usize, f64)>,
    pub going: crate::feet::Going,
    /// When the body went down.
    fell_at: u64,
}

#[derive(Default)]
pub struct Folk {
    pub plan: Plan,
    pub kinds: Vec<Kind>,
    pub all: Vec<Fighter>,
    pub(crate) touched: Vec<usize>,
    pub(crate) treated: usize,
    pub(crate) blood: Option<StuffId>,
    pub map: Roads,
    /// Per square of the map: how high something stands there.
    pub tall: Vec<f32>,
    pub charted: bool,
    /// What each side knows about everybody of the other.
    pub known: [Vec<Known>; 2],
    pub shouts: Vec<(usize, Shout)>,
    pub lying: Vec<Lying>,
    pub(crate) lying_forms: Vec<crate::scene::FormId>,
    /// Nobody does anything by themselves.
    pub calm: bool,
}

fn pierce_box(pieces: &[Piece]) -> (V3, V3) {
    pieces.iter().map(|p| p.shape.bounds()).fold((v3(9e9, 9e9, 9e9), v3(-9e9, -9e9, -9e9)), |(l, h), (a, b)| {
        (v3(l.x.min(a.x), l.y.min(a.y), l.z.min(a.z)), v3(h.x.max(b.x), h.y.max(b.y), h.z.max(b.z)))
    })
}

/// Moves something with weight: it speeds up, slows down and does not overshoot.
pub(crate) fn ease(value: &mut f64, rate: &mut f64, to: f64, quick: f64, dt: f64) {
    *rate += (quick * quick * (to - *value) - 2.0 * quick * *rate) * dt;
    *value += *rate * dt;
}

impl Fighter {
    /// Height of the shoulders against standing.
    pub fn height(&self) -> f64 {
        1.0 - 0.32 * self.low - self.down * (0.80 - 0.32 * self.low)
    }
}

fn swing(a: V3, b: V3) -> Turn {
    let w = 1.0 + a.dot(b);
    if w < 1e-6 {
        return Turn::about(side(a), PI);
    }
    let v = a.cross(b);
    let l = (w * w + v.dot(v)).sqrt();
    Turn { w: w / l, v: v * (1.0 / l) }
}

fn blend(a: Turn, b: Turn, t: f64) -> Turn {
    let s = if a.w * b.w + a.v.dot(b.v) < 0.0 { -1.0 } else { 1.0 };
    let (w, v) = (a.w * (1.0 - t) + b.w * t * s, a.v * (1.0 - t) + b.v * (t * s));
    let l = (w * w + v.dot(v)).sqrt().max(1e-9);
    Turn { w: w / l, v: v * (1.0 / l) }
}

/// Where the elbow or knee is: two lengths between two points, bent this way.
/// Gives the end as well, which is nearer when the limb is too short.
fn joint(a: V3, b: V3, (upper, lower): (f64, f64), bend: V3) -> (V3, V3) {
    let way = (b - a).unit();
    let d = (b - a).length().clamp(0.08, upper + lower - 0.003);
    let along = (upper * upper - lower * lower + d * d) / (2.0 * d);
    let out = (bend - way * bend.dot(way)).unit();
    (a + way * along + out * (upper * upper - along * along).max(0.0).sqrt(), a + way * d)
}

/// Blocks with eight sides, one on top of the other.
fn blocks(e: &Entry, key: &str) -> Result<Vec<Shape>, String> {
    let bad = || format!("[{}] cannot build '{key}'", e.name);
    list(e, key)?.iter().map(|b| {
        let [y0, y1, x, z, ax, az, bx, bz] = b[..] else { return Err(bad()) };
        let mut sides: Tool = vec![(v3(0.0, -1.0, 0.0), -y0), (UP, y1)];
        for k in 0..8 {
            let (s, c) = sin_cos(PI / 4.0 * k as f64);
            // A rounded box: the slanted sides cut off the corners.
            let far = |wx: f64, wz: f64| if k % 2 == 0 { (wx * c).abs() + (wz * s).abs() } else { ((wx * c).powi(2) + (wz * s).powi(2)).sqrt() * 1.08 };
            let (l, h) = (far(ax, az), far(bx, bz));
            let slope = (h - l) / (y1 - y0);
            let n = v3(c, -slope, s);
            let size = n.length();
            sides.push((n * (1.0 / size), (l - slope * y0 + c * x + s * z) / size));
        }
        Shape::from_sides(&sides).ok_or_else(bad)
    }).collect()
}

fn smooth(mut pieces: Vec<Piece>) -> Vec<Piece> {
    for f in pieces.iter_mut().flat_map(|p| &mut p.change().faces) {
        f.raw = false;
    }
    pieces
}

impl World {
    /// Puts people into the scene. The first one is the player.
    pub fn populate(&mut self, body: &str, folk: &str) -> Result<(), String> {
        self.folk.plan = Plan::load(body)?;
        self.folk.blood = Some(self.scene.stuff_id("blood")?);
        let parts = read(body)?;
        let entries = read(folk)?;
        let bone = self.scene.stuff_id("bone")?;
        for e in entries.iter().filter(|e| e.name.starts_with("kind ")) {
            let arm = |key: &str| -> Result<Option<Arm>, String> {
                let name = e.text(key)?;
                if name == "none" {
                    return Ok(None);
                }
                let gun = self.guns.iter().position(|g| g.name == name).ok_or(format!("unknown gun '{name}'"))?;
                let (load, spares) = if key == "gun" { (e.number("load")? as usize, e.number("spares")? as u32) } else { (0, 2) };
                Ok(Some(Arm { gun, load, rounds: self.guns[gun].magazine, spares, warm: 20.0, jammed: false, broken: false }))
            };
            let arms: Vec<Arm> = [arm("gun")?, arm("sidearm")?].into_iter().flatten().collect();
            let name = e.text("skill")?;
            let k = entries.iter().find(|k| k.name.strip_prefix("skill ") == Some(name)).ok_or(format!("unknown skill '{name}'"))?;
            let skill = Skill { name: name.to_string(), aim: k.above_zero("aim")?, react: k.above_zero("react")?, fear: k.above_zero("fear")?, cunning: k.number("cunning")? };
            let stuff = [self.scene.stuff_id(e.text("skin")?)?, self.scene.stuff_id(e.text("top")?)?, self.scene.stuff_id(e.text("trousers")?)?];
            let gun = arms.first().ok_or(format!("[{}] needs a gun", e.name))?.gun;
            let mut forms = vec![];
            for p in parts.iter().filter(|p| p.name.starts_with("part ")) {
                let name = &p.name[5..];
                let skin = match p.text("job")? { "head" => 0, "leg" => 2, _ if name == "belly" => 2, _ => 1 };
                let mut mine = vec![(self.scene.add_form(stuff[skin], smooth(blocks(p, "flesh")?.into_iter().map(Piece::new).collect())), true)];
                let mut hard: Vec<Piece> = blocks(p, "bone")?.into_iter().map(Piece::new).collect();
                if p.text("shell").is_ok() {
                    let t = p.above_zero("shell")?;
                    let inside: Tool = hard[0].shape.faces.iter().map(|f| (f.normal, f.limit - t)).collect();
                    pierce::cut(&mut hard, &inside, pierce::DUST);
                }
                mine.push((self.scene.add_form(bone, smooth(hard)), false));
                for a in entries.iter().filter(|a| a.name.starts_with("armor ") && a.text("part") == Ok(name)) {
                    if e.text("armor").is_ok_and(|w| w.split(',').any(|w| w.trim() == &a.name[6..])) {
                        let mut plate: Vec<Piece> = blocks(a, "box")?.into_iter().map(Piece::new).collect();
                        if a.text("hollow").is_ok() {
                            let l = blocks(a, "hollow")?;
                            for s in l {
                                pierce::cut(&mut plate, &s.faces.iter().map(|f| (f.normal, f.limit)).collect::<Tool>(), pierce::DUST);
                            }
                        }
                        mine.push((self.scene.add_form(self.scene.stuff_id(a.text("material")?)?, smooth(plate)), false));
                    }
                }
                forms.push(mine);
            }
            self.folk.kinds.push(Kind { name: e.name[5..].to_string(), gun, parts: forms, armor: e.text("armor").is_ok_and(|a| a != "none"), skill, arms, grenades: e.number("grenades")? as u32 });
        }
        self.weapon_forms()?;
        let start = self.player.body.feet;
        for e in entries.iter().filter(|e| e.name.starts_with("team ")) {
            let side = e.number("side")? as u8;
            for w in e.text("people")?.split(',') {
                let mut w = w.split_whitespace();
                let (Some(kind), Some(x), Some(z)) = (w.next(), w.next().and_then(|n| n.parse::<f64>().ok()), w.next().and_then(|n| n.parse::<f64>().ok())) else {
                    return Err(format!("[{}] people need: kind x z turn", e.name));
                };
                let yaw = w.next().and_then(|n| n.parse::<f64>().ok()).unwrap_or(0.0) * PI / 180.0;
                let kind = self.folk.kinds.iter().position(|k| k.name == kind).ok_or(format!("unknown kind '{kind}'"))?;
                let at = if self.folk.all.is_empty() && x == 0.0 && z == 0.0 { start } else { v3(x, 0.0, z) };
                self.add_person(side, kind, at, yaw);
            }
        }
        if let Some(f) = self.folk.all.first() {
            (self.player.body, self.player.yaw) = (f.body, f.yaw);
            self.show_arm(0);
        }
        self.chart();
        Ok(())
    }

    /// A bullet out of nowhere: for tests and trials.
    pub fn shoot_from(&mut self, round: crate::scene::RoundId, t: mechanics::tumble::Tumbler) {
        self.launch(round, t, false);
    }

    pub fn add_person(&mut self, team: u8, kind: usize, feet: V3, yaw: f64) -> usize {
        let who = self.folk.all.len();
        let count = self.folk.plan.parts.len();
        let (mut mains, mut solids) = (vec![], vec![]);
        for part in 0..count {
            let forms = self.folk.kinds[kind].parts[part].clone();
            let mut mine = vec![];
            for (n, (form, flesh)) in forms.iter().enumerate() {
                let name = format!("{}{}", self.folk.plan.parts[part].name, if *flesh { "" } else if n == 1 { " bone" } else { " armour" });
                let id = self.scene.add(&name, *form, ZERO);
                let s = &mut self.scene.solids[id.0];
                s.grounded = false;
                s.owner = Some(Owner { who, part, main: n == 0, flesh: *flesh });
                mine.push(id);
            }
            // Bones sit in the flesh, armour is strapped to it: held in some places.
            let (l, h) = self.scene.bounds(mine[0]);
            for &other in &mine[1..] {
                let (ol, oh) = self.scene.bounds(other);
                for k in [0.1, 0.5, 0.9] {
                    let m = (ol + oh) * 0.5;
                    let y = (ol.y + (oh.y - ol.y) * k).clamp(l.y, h.y);
                    let at = v3(m.x, y, m.z);
                    let hold = |to: SolidId| Link { to, here: at, there: at, strength: 4000.0, glued: false };
                    self.scene.solids[mine[0].0].links.push(hold(other));
                    self.scene.solids[other.0].links.push(hold(mine[0]));
                }
            }
            let weights: Vec<Weight> = mine.iter().map(|&s| self.scene.weigh(s)).collect();
            let mut b = Body::new(mine.iter().map(|s| s.0 as u32).collect(), Weight::sum(weights.iter()), &self.scene);
            (b.led, b.asleep, b.keep, b.group) = (true, true, true, who as u32 + 1);
            let n = self.loose.add(b);
            for &s in &mine {
                self.scene.solids[s.0].body = Some(n);
                self.moved_to.push((n, s));
            }
            mains.push(mine[0]);
            solids.extend(mine);
        }
        let (gun, arms) = (self.folk.kinds[kind].gun, self.folk.kinds[kind].arms.clone());
        let mut vitals = Vitals::new(&self.folk.plan);
        // A third of badly wounded soldiers felt no pain at first, and a quarter little.
        let luck = Chance::new(who as u64 * 7919 + 3).next();
        vitals.feels = if luck < 0.32 { 0.15 } else if luck < 0.57 { 0.5 } else { 1.1 };
        self.folk.known.iter_mut().for_each(|k| k.push(Known::default()));
        let mind = Mind::new(who, self.folk.kinds[kind].grenades);
        self.folk.all.push(Fighter {
            side: team, kind, body: Walker { feet, speed: ZERO, grounded: true, ..Default::default() }, yaw, pitch: 0.0, low: 0.0, down: 0.0, low_wish: 0.0, low_rate: 0.0, prone: false, down_rate: 0.0, lean: 0.0, gun, load: 0,
            armed: true, arms, held: 0, busy: None, mind, barrel: v3(0.0, 0.0, -1.0), shoulder: feet + UP * 1.4, vitals, mains, solids,
            joined: vec![true; count], limp: false, rising: None, stride: who as f64, recoil: Recoil::default(), kicks: vec![], flinch: ZERO,
            pending: vec![], voice: Voice::Calm, aids: None, going: Default::default(), fell_at: 0,
        });
        self.pose_person(who, 0.004);
        who
    }

    /// Where a point of a part is now.
    pub fn on_body(&self, who: usize, part: usize, built: V3) -> V3 {
        let id = self.folk.all[who].mains[part];
        self.now_at(id, built, ZERO).0
    }

    // ---- standing, walking, aiming ----

    pub(crate) fn move_folk(&mut self) {
        let dt = POSE_TICK as f64 * 1e-6;
        let count = self.folk.all.len();
        if count == 0 {
            return;
        }
        self.loose.ties.clear();
        self.follow_player();
        if !self.folk.charted && self.time % 1_000_000 == 0 {
            self.chart();
        }
        // One of them thinks at a time: never all in the same moment.
        let turn = (self.time / POSE_TICK) as usize % count;
        if turn > 0 && !self.folk.calm {
            let f = &self.folk.all[turn];
            if !f.limp && f.vitals.awake && f.rising.is_none() && self.time >= f.mind.think_at {
                self.think(turn);
            }
        }
        for who in 0..count {
            self.handle(who, dt);
            self.tend(who, dt);
            if self.folk.all[who].limp {
                self.tie_up(who);
                continue;
            }
            if who > 0 && !self.folk.calm && self.folk.all[who].rising.is_none() {
                self.act(who, dt);
            }
            let f = &mut self.folk.all[who];
            let falls = !f.vitals.can_stand();
            if who > 0 {
                f.low_rate += std::mem::take(&mut f.body.landed) * 1.3;
                let before = f.low;
                ease(&mut f.low, &mut f.low_rate, f.low_wish, 8.0, dt);
                if !f.body.grounded {
                    f.body.feet.y += (f.low - before) * 0.42;
                }
                // Going down is quicker than getting up, and falling is quickest.
                let to = f64::from(f.prone || falls);
                ease(&mut f.down, &mut f.down_rate, to, if falls { 7.0 } else if to > 0.5 { 3.8 } else { 3.0 }, dt);
                let now = self.time;
                for k in f.kicks.iter().filter(|k| k.0 <= now) {
                    f.recoil.kick(&self.guns[f.gun].hold, k.1);
                }
                f.kicks.retain(|k| k.0 > now);
                for _ in 0..4 {
                    f.recoil.step(&self.guns[f.gun].hold, 1.0 + 0.25 * f.low, dt / 4.0);
                }
            }
            self.pose_person(who, dt);
            if self.topples(who) {
                self.collapse(who);
            }
        }
        if let Some(f) = self.folk.all.first() {
            (self.player.body.speed, self.player.body.shoved) = (f.body.speed, f.body.shoved);
        }
        if self.time % LIVE_TICK == 0 {
            for who in 0..count {
                self.live(who, LIVE_TICK as f64 * 1e-6);
            }
        }
    }

    /// First aid that somebody is busy with.
    fn tend(&mut self, who: usize, dt: f64) {
        let Some((whom, left)) = self.folk.all[who].aids else { return };
        let near = whom == who || (self.on_body(whom, 0, v3(0.0, 1.0, 0.0)) - self.folk.all[who].body.feet).length() < 2.2;
        if !near || !self.folk.all[who].vitals.awake {
            self.folk.all[who].aids = None;
            return;
        }
        self.folk.all[who].aids = Some((whom, left - dt));
        if left > dt {
            return;
        }
        let f = &mut self.folk.all[whom];
        if let Some(b) = f.vitals.worst() {
            f.vitals.dress(&self.folk.plan, b);
            // It hurts, but it also helps.
            f.vitals.agony *= 0.6;
        }
        self.folk.all[who].aids = None;
    }

    /// The first person does what the player does.
    fn follow_player(&mut self) {
        self.look_ahead_again();
        let v = self.view();
        // First aid: for the wounded comrade at one's feet, or else for oneself.
        if self.player.aiding && self.folk.all[0].aids.is_none() && self.folk.all[0].vitals.awake {
            let feet = self.player.body.feet;
            let side = self.folk.all[0].side;
            let needs = |w: &World, i: usize| w.folk.all[i].vitals.alive && w.folk.all[i].vitals.worst().is_some();
            let whom = (1..self.folk.all.len()).filter(|&i| self.folk.all[i].side == side && needs(self, i))
                .map(|i| ((self.on_body(i, 0, v3(0.0, 1.0, 0.0)) - feet).length(), i)).filter(|n| n.0 < 2.0)
                .min_by(|a, b| a.0.total_cmp(&b.0)).map(|n| n.1).or_else(|| needs(self, 0).then_some(0));
            let slow = self.folk.all[0].vitals.slowness().min(2.5);
            self.folk.all[0].aids = whom.map(|w| (w, if w == 0 { 4.5 } else { 4.0 } * slow));
        } else if !self.player.aiding {
            self.folk.all[0].aids = None;
        }
        let (p, f) = (&mut self.player, &mut self.folk.all[0]);
        if f.limp {
            p.body.feet = f.body.feet;
            (p.body.speed, p.body.shoved, p.going.climb) = (ZERO, ZERO, None);
        }
        f.going = p.going;
        (f.body, f.yaw, f.pitch, f.low, f.down) = (p.body, p.yaw, p.pitch, p.low, p.down);
        f.recoil = p.recoil;
        (f.barrel, f.shoulder) = (v.barrel, v.shoulder);
    }

    /// Can the player shoot, walk and stand?
    pub fn player_able(&self) -> bool {
        self.folk.all.is_empty() || self.ready(0)
    }

    /// Everything on foot, a step on: walls and other people are in the way.
    pub(crate) fn walk(&mut self, who: usize, wish: V3, dt: f64) {
        let f = &self.folk.all[who];
        let (mut body, low, side) = (f.body, f.low.max(f.down), f.side);
        let (mut g, able) = (f.going, f.vitals.pace());
        body.floor = self.support(body.feet, &mut vec![]);
        (g.legs, body.tilt) = self.legs(&g, body.feet, able);
        let mut jump = false;
        let mut wish = wish * g.quick();
        if let Some((w, l, j)) = self.climb_on(Some(who), &mut body, &mut g, low, dt) {
            (wish, jump) = (w, j);
            self.folk.all[who].low_wish = l;
        }
        if jump {
            g.effort.spend(g.mass * g.legs.jump * g.legs.jump);
        }
        body.step(&g.legs, wish, jump, dt);
        self.tire(Some(who), &body, &mut g, low, dt);
        self.keep_feet(&mut body, 1.75 - 0.5 * low, &g);
        for (i, o) in self.folk.all.iter_mut().enumerate() {
            if i == who || o.limp {
                continue;
            }
            let hit = body.bump(g.mass, &mut o.body, o.going.mass, 0.36);
            if o.side != side {
                crate::feet::shoulder(&body, hit, &mut o.body, o.going.mass);
            } else if hit > 0.5 {
                // Comrades see each other coming.
                (body.shoved, o.body.shoved) = (body.shoved * 0.4, o.body.shoved * 0.4);
            }
        }
        if let Some(f) = self.folk.all.first().filter(|_| who > 0) {
            // The player's own numbers are kept elsewhere.
            (self.player.body.speed, self.player.body.shoved) = (f.body.speed, f.body.shoved);
        }
        let f = &mut self.folk.all[who];
        (f.body, f.going) = (body, g);
    }

    /// Joints for somebody who does not hold them any more, and for lost limbs.
    fn tie_up(&mut self, who: usize) {
        let f = &self.folk.all[who];
        for (i, p) in self.folk.plan.parts.iter().enumerate() {
            let Some(q) = p.parent else { continue };
            let body = |k: usize| self.scene.solids[f.mains[k].0].body;
            if let (true, Some(a), Some(b)) = (f.joined[i], body(q), body(i)) {
                let bend = match i { 0..=2 => 0.45, 3 | 4 => -0.95, 5 | 6 => -0.8, 7 | 8 => -0.3, _ => -0.75 };
                self.loose.ties.push(Tie { a, b, at: p.joint, bend });
            }
        }
    }

    /// Puts all parts where muscles hold them now.
    fn pose_person(&mut self, who: usize, dt: f64) {
        let f = &mut self.folk.all[who];
        // Pushes of hits: the whole body gets them, and bends for a moment.
        let mut push = ZERO;
        for id in &f.mains {
            if let Some(b) = self.scene.solids[id.0].body.map(|b| &mut self.loose.bodies[b]).filter(|b| b.led) {
                push += std::mem::take(&mut b.nudge);
            }
        }
        f.flinch = f.flinch * (1.0 - 7.0 * dt) + push * 0.012;
        if f.flinch.length() > 0.5 {
            f.flinch = f.flinch.unit() * 0.5;
        }
        f.body.shove(push, f.going.mass);
        let (sy, cy) = sin_cos(f.yaw);
        let (ahead, right) = (v3(-sy, 0.0, -cy), v3(cy, 0.0, -sy));
        let (feet, low, down) = (f.body.feet, f.low, f.down);
        let speed = v3(f.body.speed.x, 0.0, f.body.speed.z).length();
        f.stride += speed * dt * 3.4;
        let limping = f.vitals.legs[0].min(f.vitals.legs[1]);

        let hip = feet + UP * ((0.92 - 0.42 * low) * (1.0 - down) + 0.17 * down) - ahead * (0.05 + 0.1 * low) * (1.0 - down);
        let bent = (0.08 + 0.18 * low + 0.7 * (low - 1.0).max(0.0) + 0.05 * speed.min(5.0) * 0.5) * (1.0 - down) + 1.30 * down;
        let (s, c) = sin_cos(bent);
        let spine = (UP * c + ahead * s + right * (0.35 * f.lean) + f.flinch * 0.5).unit();
        let (s2, c2) = sin_cos(bent * 0.7 + 0.1);
        let upper = (UP * c2 + ahead * s2 + right * (0.5 * f.lean) + f.flinch).unit();
        let waist = hip + spine * 0.25;
        let neck = waist + upper * 0.30;
        let turn = Turn::about(UP, f.yaw);
        let from = |built: V3, to: V3| turn.then(swing(turn.table().of(built), to));
        let mut set: Vec<Option<(V3, V3, Turn)>> = vec![None; self.folk.plan.parts.len()];
        let trunk = from(UP, spine);
        set[0] = Some((v3(0.0, 0.92, 0.0), hip, trunk));
        // The chest turns towards the weapon a little.
        let ribs = from(UP, upper);
        set[1] = Some((v3(0.0, 1.17, 0.0), waist, ribs));
        let gaze = (UP + ahead * (0.10 - f.pitch * 0.8) + f.flinch * 0.5).unit();
        set[2] = Some((v3(0.0, 1.47, 0.0), neck, from(UP, if down > 0.5 { (gaze + ahead * 0.2).unit() } else { gaze })));

        // Arms: on the weapon while they work.
        let up = right.cross(f.barrel).unit();
        let (grip, front) = self.guns[f.gun].grips;
        let muzzle = f.shoulder + f.barrel * (self.guns[f.gun].reach - f.recoil.tool().2);
        for k in 0..2 {
            let s = if k == 0 { -1.0 } else { 1.0 };
            let top = waist + ribs.table().of(v3(s * 0.205, 1.41 - 1.17, 0.0));
            let spot = if k == 1 || f.vitals.arms[1] < 0.3 { grip } else { front };
            let works = f.vitals.arms[k] > 0.3 && f.armed && f.aids.is_none();
            let edge = f.going.climb.as_ref().filter(|c| c.past(&f.body) < 0.3).map(|c| c.edge + right * (s * 0.2));
            let leans = k == 0 || f.vitals.arms[0] < 0.3;
            let hand = if let (Some(e), true) = (edge, leans && f.vitals.arms[k] > 0.1) {
                e
            } else if works {
                muzzle + f.barrel * spot.0 + up * spot.1
            } else if f.aids.is_some() && f.vitals.arms[k] > 0.3 {
                feet + ahead * 0.45 + UP * 0.35 + right * (s * 0.08)
            } else {
                top - UP * 0.6 + right * (s * 0.10) + ahead * (0.05 + 0.08 * sin_cos(f.stride + PI * k as f64).0 * speed.min(2.0))
            };
            let (elbow, wrist) = joint(top, hand, ARM, -UP + right * (s * 0.45));
            set[3 + k] = Some((v3(s * 0.205, 1.41, 0.0), top, from(-UP, (elbow - top).unit())));
            set[5 + k] = Some((v3(s * 0.225, 1.12, 0.0), elbow, from(-UP, (wrist - elbow).unit())));
        }
        // Legs: one step after the other, or dragged along on the belly.
        let swinging = (speed / 3.4).min(1.5) * 0.26 * (0.5 + 0.5 * limping);
        let going = if speed > 0.1 { v3(f.body.speed.x, 0.0, f.body.speed.z).unit() } else { ahead };
        for k in 0..2 {
            let s = if k == 0 { -1.0 } else { 1.0 };
            let top = hip + trunk.table().of(v3(s * 0.09, 0.0, 0.0));
            let (ws, wc) = sin_cos(f.stride + PI * k as f64);
            let rest = ahead * ((if k == 0 { 0.14 } else { -0.14 }) * (1.0 - speed.min(1.0)) * (1.0 + 0.6 * low));
            let stand = feet + right * (s * 0.12) + rest + going * (ws * swinging) + UP * (0.09 + wc.max(0.0) * swinging * 0.6);
            let crawl = hip - ahead * (0.70 + 0.12 * ws * speed.min(1.0)) + right * (s * 0.16) - UP * 0.08;
            let foot = stand * (1.0 - down) + crawl * down;
            let bend = if down > 0.5 { right * s - UP * 0.2 } else { ahead + right * (s * 0.15) };
            let (knee, ankle) = joint(top, foot, LEG, bend);
            set[7 + k] = Some((v3(s * 0.09, 0.92, 0.0), top, from(-UP, (knee - top).unit())));
            set[9 + k] = Some((v3(s * 0.09, 0.49, 0.0), knee, from(-UP, (ankle - knee).unit())));
        }
        if let Some((_, t)) = &mut f.rising {
            *t += dt / 1.1;
        }
        for (i, p) in set.iter().enumerate() {
            let Some((built, at, turn)) = *p else { continue };
            if !f.vitals.there[i] {
                continue;
            }
            let Some(b) = self.scene.solids[f.mains[i].0].body else { continue };
            let b = &mut self.loose.bodies[b];
            if !b.led {
                continue;
            }
            let (mut at, mut turn) = (at + turn.table().of(b.middle - built), turn);
            if let Some((old, t)) = &f.rising {
                let t = t * t * (3.0 - 2.0 * t);
                at = old[i].0 * (1.0 - t) + at * t;
                turn = blend(old[i].1, turn, t);
            }
            b.lead(at, turn, dt);
        }
        if f.rising.as_ref().is_some_and(|r| r.1 >= 1.0) {
            f.rising = None;
        }
        // Limbs that came off have joints of their own.
        if f.joined.iter().any(|j| !j) {
            self.tie_up(who);
        }
    }

    // ---- wounds ----

    /// Every hit on somebody since the last look becomes a wound.
    pub(crate) fn treat_hits(&mut self) {
        while self.folk.treated < self.hits.len() {
            let h = self.hits[self.folk.treated].clone();
            self.folk.treated += 1;
            let Some(o) = self.scene.solids[h.solid.0].owner.filter(|o| o.flesh) else { continue };
            let Some(body) = self.scene.solids[h.solid.0].body.map(|b| &self.loose.bodies[b]) else { continue };
            let (from, to) = (body.to_built(h.entry), body.to_built(h.exit));
            let energy = (h.before - h.after).max(0.0);
            let way = (h.exit - h.entry).unit();
            let b = &self.bullets[h.bullet.0];
            let wide = self.rounds[b.round.0].bodies[b.stage].radius;
            let long = (h.exit - h.entry).length().max(0.01);
            // A bullet that turns over tears wider than it is.
            let radius = wide + (energy / long / (PI * 6e6)).sqrt() * 0.5;
            let f = &mut self.folk.all[o.who];
            if o.main && f.vitals.there[o.part] {
                f.vitals.hit(&self.folk.plan, &Path { part: o.part, from, to, radius, energy, through: !h.stuck });
                if self.folk.plan.parts[o.part].job == mechanics::vitals::Job::Head {
                    f.vitals.smeared = (f.vitals.smeared + 0.6).min(1.0);
                }
            }
            if f.vitals.felt() < 0.85 {
                self.say(o.who, Shout::Hit);
            }
            let ml = (energy / 60.0).clamp(1.0, 25.0);
            self.bleed_event(h.entry, h.facing, ml * 0.4);
            if !h.stuck {
                self.bleed_event(h.exit, way, ml);
            }
            let mut luck = Chance::new(self.folk.treated as u64);
            for _ in 0..if h.stuck { 1 } else { 3 } {
                let aside = v3(luck.next() - 0.5, luck.next() - 0.7, luck.next() - 0.5) * 0.7;
                self.splash(if h.stuck { h.entry } else { h.exit }, ((if h.stuck { h.facing } else { way }) + aside).unit(), ml * 0.5, 3.0);
            }
        }
    }

    fn bleed_event(&mut self, at: V3, way: V3, ml: f64) {
        let Some(stuff) = self.folk.blood else { return };
        self.events.push(Event { what: Happening::Blood, at, way, size: ml, stuff, solid: None });
        // Whoever stands in front of it gets it in the face.
        for who in 0..if ml > 4.0 { self.folk.all.len() } else { 0 } {
            if (self.folk.all[who].body.feet - at).length() > 3.0 {
                continue;
            }
            let to = self.on_body(who, 2, v3(0.0, 1.65, -0.09)) - at;
            let far = to.length();
            if far > 0.25 && far < 1.5 && to.dot(way) > 0.75 * far {
                let v = &mut self.folk.all[who].vitals;
                v.smeared = (v.smeared + 0.03 * ml / (0.4 + far)).min(1.0);
            }
        }
    }

    /// Blood that flies from here lands on a wall or on the ground.
    fn splash(&mut self, at: V3, way: V3, ml: f64, reach: f64) {
        let Some(stuff) = self.folk.blood else { return };
        if let Some((far, id)) = self.scene.look(at, way, reach) {
            let spot = at + way * far;
            let s = &self.scene.solids[id.0];
            if s.body.is_none() {
                let flat = pierce::facing(self.scene.pieces(id), spot - s.at, way);
                self.events.push(Event { what: Happening::Splat, at: spot, way: flat, size: ml, stuff, solid: Some(id) });
                return;
            }
        }
        // Otherwise it falls: an arc to the ground.
        let fall = (at.y.max(0.0) * 2.0 / 9.81).sqrt();
        let to = v3(at.x + way.x * fall * reach, 0.0, at.z + way.z * fall * reach);
        self.drop_blood(to, ml);
    }

    /// Blood on the ground: a puddle that runs, where the ground is worked out,
    /// and a stain elsewhere.
    fn drop_blood(&mut self, at: V3, ml: f64) {
        let Some(stuff) = self.folk.blood else { return };
        let f = &self.flood;
        let inside = at.x > f.low[0] + 0.2 && at.z > f.low[1] + 0.2 && at.x < f.low[0] + f.size[0] as f64 * f.cell - 0.2 && at.z < f.low[1] + f.size[1] as f64 * f.cell - 0.2;
        if inside && ml > 4.0 {
            self.flood.add(at.x, at.z, crate::world::BLOOD, ml * 1e-6);
        }
        self.events.push(Event { what: Happening::Splat, at, way: UP, size: ml, stuff, solid: None });
    }

    /// Blood, breath, and who can still stand.
    fn live(&mut self, who: usize, dt: f64) {
        let f = &mut self.folk.all[who];
        let lost = f.vitals.live(&self.folk.plan, dt);
        f.pending.resize(f.vitals.bleeds.len(), 0.0);
        let mut drops = vec![];
        for (i, litres) in lost {
            f.pending[i] += litres * 1000.0;
            let b = &f.vitals.bleeds[i];
            // An artery spurts with every beat, the rest drips.
            if f.pending[i] > if b.artery { 6.0 } else { 2.5 } {
                drops.push((b.part, b.at, b.artery, std::mem::take(&mut f.pending[i])));
            }
        }
        let pressure = f.vitals.pressure(&self.folk.plan);
        let mut luck = Chance::new(self.time ^ (who as u64) << 40);
        for (part, at, artery, ml) in drops {
            let p = &self.folk.plan.parts[part];
            let (id, m) = (self.folk.all[who].mains[part], (p.joint + p.end) * 0.5);
            let (spot, _) = self.now_at(id, at, ZERO);
            let (_, out) = self.now_at(id, m, v3(at.x - m.x, 0.0, at.z - m.z).unit());
            if artery {
                self.bleed_event(spot, (out + UP * 0.3).unit(), ml);
                self.splash(spot, (out + v3(luck.next() - 0.5, luck.next() * 0.4, luck.next() - 0.5)).unit(), ml, 0.4 + 1.6 * pressure);
            } else {
                self.drop_blood(v3(spot.x + 0.1 * (luck.next() - 0.5), 0.0, spot.z + 0.1 * (luck.next() - 0.5)), ml);
            }
        }
        // Thick smoke makes eyes water until little is left to see.
        let eyes = self.on_body(who, 2, v3(0.0, 1.65, -0.09));
        let h = &self.air.haze;
        if let Some(c) = h.busy.and_then(|_| h.place(eyes.array())) {
            let i = h.index(c);
            let thick = h.carried[0][i] as f64 * 8000.0 + h.carried[1][i] as f64 * 300.0;
            let v = &mut self.folk.all[who].vitals;
            v.smeared = (v.smeared + (thick * 0.25).min(1.2) * dt).min(0.9);
        }
        let mass = self.weigh_gear(who);
        if who == 0 {
            self.player.going.mass = mass;
        }
        let f = &mut self.folk.all[who];
        f.going.mass = mass;
        f.voice = f.vitals.voice(&self.folk.plan);
        // Too hard a push, or fainting: down.
        if !f.limp && !f.vitals.awake {
            let (side, at, gone) = (f.side, f.body.feet, !f.vitals.awake);
            self.collapse(who);
            let mate = (1..self.folk.all.len()).filter(|&i| i != who && self.folk.all[i].side == side && self.folk.all[i].vitals.awake)
                .map(|i| ((self.folk.all[i].body.feet - at).length(), i)).filter(|m| m.0 < 15.0).min_by(|a, b| a.0.total_cmp(&b.0));
            if let (Some((_, i)), true) = (mate, gone) {
                self.say(i, Shout::ManDown);
            }
        } else if self.folk.all[who].limp {
            self.get_up(who);
        }
        let v = &self.folk.all[who].vitals;
        if v.awake && v.losing(&self.folk.plan).0 > 0.25 && luck.next() < 0.012 {
            self.say(who, Shout::Medic);
        }
    }

    /// Nothing holds this body up any more.
    pub(crate) fn collapse(&mut self, who: usize) {
        let now = self.time;
        let f = &mut self.folk.all[who];
        f.limp = true;
        f.fell_at = now;
        (f.going.climb, f.body.shoved) = (None, ZERO);
        f.rising = None;
        f.aids = None;
        let speed = f.body.speed;
        f.body.speed = ZERO;
        for (i, id) in f.mains.iter().enumerate() {
            if let (true, Some(b)) = (f.vitals.there[i], self.scene.solids[id.0].body) {
                let b = &mut self.loose.bodies[b];
                if b.led {
                    b.release();
                    b.speed = speed;
                    b.spin = b.spin * 0.2;
                }
            }
        }
        if !f.arms.is_empty() && !f.vitals.awake {
            f.mind.act = Act::Wait;
            self.drop_weapon(who);
        }
    }

    /// Awake again: back on the feet, or on the belly when the legs do not work.
    fn get_up(&mut self, who: usize) {
        let f = &self.folk.all[who];
        if !f.vitals.awake || f.vitals.stunned > 0.1 || f.vitals.oxygen < 0.55 || self.time < f.fell_at + 700_000 {
            return;
        }
        // Not before the body lies still.
        if self.scene.solids[f.mains[0].0].body.is_some_and(|b| self.loose.bodies[b].speed.length() > 0.7) {
            return;
        }
        let mut old = vec![];
        for id in &f.mains {
            let b = self.scene.solids[id.0].body.map(|b| &self.loose.bodies[b]);
            old.push(b.map_or((ZERO, Turn::NONE), |b| (b.at, b.turn)));
        }
        let f = &mut self.folk.all[who];
        f.body.feet = v3(old[0].0.x, (old[0].0.y - 0.3).max(0.0), old[0].0.z);
        f.body.speed = ZERO;
        f.rising = Some((old, 0.0));
        f.limp = false;
        if who == 0 {
            self.player.body = f.body;
        }
        for (i, id) in f.mains.iter().enumerate() {
            if let (true, Some(b)) = (f.vitals.there[i], self.scene.solids[id.0].body) {
                let b = &mut self.loose.bodies[b];
                (b.led, b.asleep, b.nudge, b.spin) = (true, true, ZERO, ZERO);
            }
        }
    }

    /// After damage: which solid carries each part now, and what came off?
    pub(crate) fn mend_folk(&mut self) {
        let mut all = std::mem::take(&mut self.folk.touched);
        all.sort();
        all.dedup();
        for who in all {
            self.tear(who);
            for part in 0..self.folk.plan.parts.len() {
                if !self.folk.all[who].vitals.there[part] {
                    continue;
                }
                let (start, end) = (self.folk.plan.parts[part].joint, self.folk.plan.parts[part].end);
                let near = |w: &World, id: SolidId, p: V3| {
                    let s = &w.scene.solids[id.0];
                    if s.gone || w.scene.pieces(id).is_empty() { f64::MAX } else { crate::hold::distance(w.scene.pieces(id), p - s.at).0 }
                };
                let f = &self.folk.all[who];
                let old = f.mains[part];
                let mut best = (near(self, old, start), old);
                if best.0 > HANGS {
                    for &id in &f.solids {
                        if self.scene.solids[id.0].owner.is_some_and(|o| o.part == part && o.flesh) {
                            let d = near(self, id, start);
                            if d < best.0 {
                                best = (d, id);
                            }
                        }
                    }
                }
                if best.0 > HANGS && self.folk.plan.parts[part].parent.is_some() {
                    self.come_off(who, part);
                    continue;
                }
                if best.1 != old && best.0 < f64::MAX {
                    for (id, main) in [(old, false), (best.1, true)] {
                        if let Some(o) = &mut self.scene.solids[id.0].owner {
                            o.main = main;
                        }
                        if let Some(b) = self.scene.solids[id.0].body {
                            let b = &mut self.loose.bodies[b];
                            if main && !self.folk.all[who].limp {
                                (b.led, b.asleep, b.keep) = (true, true, true);
                            } else if !main && b.led {
                                b.release();
                            }
                        }
                    }
                    self.folk.all[who].mains[part] = best.1;
                }
                // What hangs on the far end goes when that end is gone.
                let id = self.folk.all[who].mains[part];
                for child in 0..self.folk.plan.parts.len() {
                    let p = &self.folk.plan.parts[child];
                    if p.parent == Some(part) && self.folk.all[who].vitals.there[child] {
                        let spot = if part <= 1 { p.joint } else { end };
                        if near(self, id, spot) > HANGS + 0.03 {
                            self.come_off(who, child);
                        }
                    }
                }
            }
        }
    }

    /// Where the bone is broken and little flesh is left, the weight beyond tears
    /// the last strands.
    fn tear(&mut self, who: usize) {
        for part in 2..self.folk.plan.parts.len() {
            let f = &self.folk.all[who];
            let broken = self.folk.plan.organs.iter().zip(&f.vitals.torn).any(|(o, t)| o.part == part && *t > 0.9 && matches!(o.kind, mechanics::vitals::Kind::Bone | mechanics::vitals::Kind::Cord));
            if !broken || !f.vitals.there[part] {
                continue;
            }
            let id = f.mains[part];
            let s = &self.scene.solids[id.0];
            let whole = &self.scene.forms[s.form.0].pieces;
            let now = self.scene.pieces(id);
            let (l, h) = pierce_box(now);
            let mut weak = (LAST_STRANDS, 0.0);
            let steps = ((h.y - l.y) / 0.015) as usize;
            for k in 2..steps.saturating_sub(1) {
                let y = l.y + 0.015 * k as f64;
                let (mut was, mut is) = (0, 0);
                for n in 0..81 {
                    let p = v3(l.x + (h.x - l.x) * ((n % 9) as f64 + 0.5) / 9.0, y, l.z + (h.z - l.z) * ((n / 9) as f64 + 0.5) / 9.0);
                    if whole.iter().any(|w| w.holds(p)) {
                        was += 1;
                        is += usize::from(now.iter().any(|w| w.holds(p)));
                    }
                }
                let share = is as f64 / was.max(1) as f64;
                if is > 0 && share < weak.0 {
                    weak = (share, y);
                }
            }
            if weak.0 >= LAST_STRANDS {
                continue;
            }
            let slab: Tool = vec![(UP, weak.1 + 0.002), (UP * -1.0, 0.002 - weak.1), (v3(1.0, 0.0, 0.0), 9.0), (v3(-1.0, 0.0, 0.0), 9.0), (v3(0.0, 0.0, 1.0), 9.0), (v3(0.0, 0.0, -1.0), 9.0)];
            let mine: Vec<SolidId> = f.solids.iter().copied().filter(|s| {
                let s = &self.scene.solids[s.0];
                !s.gone && s.body == self.scene.solids[id.0].body && s.owner.is_some_and(|o| o.part == part)
            }).collect();
            for s in mine {
                self.cut(s, &slab);
            }
            let at = v3((l.x + h.x) * 0.5, weak.1, (l.z + h.z) * 0.5);
            self.folk.all[who].vitals.sever(&self.folk.plan, part, at);
            let spot = self.on_body(who, part, at);
            self.bleed_event(spot, UP, 60.0);
            self.splash(spot, UP, 80.0, 0.5);
        }
    }

    /// This part and everything on it falls away.
    fn come_off(&mut self, who: usize, part: usize) {
        let f = &mut self.folk.all[who];
        if !f.vitals.there[part] {
            return;
        }
        f.vitals.lose(&self.folk.plan, part);
        f.joined[part] = false;
        let speed = f.body.speed;
        for i in self.folk.plan.beyond(part) {
            if let Some(b) = self.scene.solids[f.mains[i].0].body {
                let b = &mut self.loose.bodies[b];
                if b.led {
                    b.release();
                    b.speed = speed;
                }
            }
        }
        if f.vitals.arms == [0.0; 2] {
            self.drop_weapon(who);
        }
        let at = self.on_body(who, part, self.folk.plan.parts[part].joint);
        self.bleed_event(at, UP, 60.0);
        self.splash(at, UP, 80.0, 0.5);
    }
}
