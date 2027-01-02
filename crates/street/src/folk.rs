//! People: a body of real solids around a skeleton that is moved by the pose, and
//! what wounds do to them. Bullets, fragments and beams treat them like anything
//! else. Someone who faints or dies goes limp: then only joints and gravity move
//! them.

use crate::{
    brain::Temper, feet::Going,
    brain::{Act, Known, Mind, Skill},
    build::list,
    kit::{Arm, Busy, Lying},
    scene::{Link, SolidId, StuffId},
    world::{Event, Happening, World, TICK},
};
use mechanics::{
    effort::{Effort, LASTING}, makeup::Makeup,
    chance::Chance, datafile::{read, Entry}, loose::{Body, Tie, Weight}, muscle::{Frame, Limb, Muscles}, math::{sin_cos, PI}, pierce::{self, Piece},
    carry::{Arms, Carry}, carve::{Shape, Tool}, recoil::Recoil, resolve::{Broken, Resolve}, stature::Stature, steps::{Gait, Steps}, space::{side, v3, Turn, V3, ZERO}, vitals::{Path, Plan, Vitals, Voice}, walker::Walker, roads::Roads,
};

pub const POSE_TICK: u64 = 4 * TICK;
/// A multiple of the one above, or it would only come round every other time.
const LIVE_TICK: u64 = 48 * TICK;
pub(crate) const UP: V3 = v3(0.0, 1.0, 0.0);
/// Two people can't come closer than this (m).
pub(crate) const APART: f64 = 0.42;
/// How far back a weapon can be pulled when there is no room (m).
const TUCK: f64 = 0.58;
/// Upper arm and lower arm to the grip, thigh and shin.
const ARM: (f64, f64) = (0.29, 0.34);
const LEG: (f64, f64) = (0.43, 0.41);
/// From hip to ankle, as straight as a leg gets.
const STRAIGHT: f64 = 0.832;
/// A part hangs on as long as its flesh is this close to the joint (m).
const HANGS: f64 = 0.055;

/// With less than this share of its flesh left and the bone broken, a limb tears off:
/// what is left there was stretched and torn as well.
const LAST_STRANDS: f64 = 0.62;
/// How much a normally trained soldier bears on average, see `mechanics::resolve`.
pub const NERVE: f64 = 1.05;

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
    /// What they consist of per part: flesh, bone, armour, for the average body.
    parts: Vec<Vec<Pattern>>,
    pub armor: bool,
    pub skill: Skill,
    /// Some of these tempers, and as often as they are named.
    pub tempers: Vec<Temper>,
    /// Weapons with their magazines.
    pub arms: Vec<Arm>,
    pub grenades: u32,
}

/// Blocks that become flesh, bones or armour once it is known for whom.
#[derive(Clone, Debug)]
pub(crate) struct Pattern {
    stuff: crate::scene::StuffId,
    flesh: bool,
    boxes: Vec<Vec<f64>>,
    hollow: Vec<Vec<f64>>,
    shell: f64,
}

impl Pattern {
    /// These blocks on a body of this stature.
    fn cut(&self, job: mechanics::vitals::Job, s: &Stature) -> Vec<Piece> {
        let fit = |b: &Vec<f64>| {
            let (low, high) = (s.place(job, v3(b[2], b[0], b[3])), s.place(job, v3(b[2], b[1], b[3])));
            let ((aw, ad), (bw, bd)) = (s.girth(job, b[0]), s.girth(job, b[1]));
            // One width for a block that lies where two rules meet.
            let (w, d) = ((aw + bw) * 0.5, (ad + bd) * 0.5);
            block([low.y, high.y, (low.x + high.x) * 0.5, (low.z + high.z) * 0.5, b[4] * w, b[5] * d, b[6] * w, b[7] * d])
        };
        let mut all: Vec<Piece> = self.boxes.iter().filter_map(fit).map(Piece::new).collect();
        if self.shell > 0.0 {
            let inside: Tool = all[0].shape.faces.iter().map(|f| (f.normal, f.limit - self.shell)).collect();
            pierce::cut(&mut all, &inside, pierce::DUST);
        }
        for h in self.hollow.iter().filter_map(fit) {
            pierce::cut(&mut all, &h.faces.iter().map(|f| (f.normal, f.limit)).collect::<Tool>(), pierce::DUST);
        }
        smooth(all)
    }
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
    /// Back to a safer place, and somebody who can't be seen any more.
    FallBack,
    Lost,
    /// Ears that only ring.
    Deaf,
    Helping,
    Hit,
    ManDown,
    Medic,
    /// Where it hurts.
    Arm,
    Leg,
    Belly,
    Eyes,
    Chest,
    Neck,
    /// The legs are gone for the one they belong to.
    Back,
    /// A wound that was not felt before.
    Notice,
    /// Bound up, and back in the fight.
    Fine,
    /// An arm or leg is gone.
    Limb,
    /// Close to fainting, and it shows.
    Dying,
    /// Pain that does not stop.
    Agony,
    /// That was close, or nothing works.
    Curse,
    /// Last words: to God, or about the people at home.
    Pray,
    Family,
}

/// Per part: its solids and which of them are flesh.
pub(crate) type Forms = std::sync::Arc<Vec<Vec<(crate::scene::FormId, bool)>>>;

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
    /// How fast the body turns (radians per second).
    pub yaw_rate: f64,
    /// The body leans into every change of speed, or it would fall over.
    pub tip: V3,
    was: V3,
    /// Which feet were on the ground a moment ago.
    pub(crate) stood: [bool; 2],
    pub gun: usize,
    pub load: usize,
    pub armed: bool,
    pub arms: Vec<Arm>,
    /// Which of them is in the hands.
    pub held: usize,
    pub busy: Option<(Busy, f64)>,
    /// What that is, and how long all of it takes.
    pub work: (Option<Busy>, f64),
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
    /// Getting up: the arms and legs push the hips up from there.
    pub(crate) rising: Option<Rising>,
    /// Crawling on the belly: how far the knees are.
    stride: f64,
    /// How far the hips are turned against the chest (radians): legs walk where the body goes.
    hips: f64,
    /// The feet on the ground.
    pub steps: Steps,
    /// What the mind can bear.
    pub resolve: Resolve,
    /// Their own training, and the name of their temper.
    pub skill: Skill,
    pub temper: String,
    /// Busy with a grenade that lies there.
    pub toss: Option<crate::toss::Toss>,
    pub kick: Option<crate::toss::Kick>,
    /// Until when a cramp keeps the trigger pulled.
    pub cramp: u64,
    /// The hand that holds the grip: 1 is the right one.
    pub hand: usize,
    pub recoil: Recoil,
    /// The weapon at the shoulder, shaken by every step.
    pub carry: Carry,
    /// Running hard with the weapon across the chest: 0 aimed, 1 fully; and how fast that changes.
    pub(crate) across: (f64, f64),
    pub(crate) kicks: Vec<(u64, f64)>,
    /// Weight and muscles of all parts, while somebody holds them.
    pub frame: Frame,
    pub muscles: Muscles,
    /// The weapon held closer when something is in the way: back (m), up (radians).
    pub tuck: (f64, f64),
    /// The weapon held out of cover, to fire without looking.
    pub blind: crate::blind::Blind,
    /// Room ahead for knees and for head and chest (m).
    pub room: (f64, f64),
    /// How far the knees give way under the weight (m), and how fast.
    pub sag: (f64, f64),
    /// How much of the weight is on the right foot, 0 to 1.
    pub leans_on: f64,
    /// Millilitres that ran out and did not land yet, per bleed.
    pub(crate) pending: Vec<f64>,
    pub voice: Voice,
    /// Seconds in which the hands are at the wound and nothing else counts.
    pub clutch: f64,
    /// Blood under the feet and under the body.
    pub(crate) soles: crate::stains::Soles,
    /// Where the heart and the chest are between two beats and two breaths, 0 to 1.
    beat: f64,
    breath: f64,
    /// Busy with first aid: on whom, and seconds left.
    pub aids: Option<(usize, f64)>,
    pub going: crate::feet::Going,
    /// How they are built, where their organs are, and what they wear.
    pub stature: Stature,
    pub plan: std::sync::Arc<Plan>,
    pub(crate) forms: Forms,
    /// When the body went down.
    fell_at: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct Rising {
    from: V3,
    /// How high the hips are above the feet, and how fast they go up.
    high: f64,
    quick: f64,
    seconds: f64,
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
    /// Weapons the player put back, with the rounds that are left in them.
    pub(crate) rack: Vec<Arm>,
    pub stains: crate::stains::Stains,
    /// Nobody does anything by themselves.
    pub calm: bool,
    /// Everybody has the average body: for exact trials.
    pub alike: bool,
    /// How often somebody tripped so far.
    pub tripped: u32,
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

/// The same with a soft start: it never speeds up by more than this.
pub(crate) fn ease_softly(value: &mut f64, rate: &mut f64, to: f64, quick: f64, most: f64, dt: f64) {
    *rate += ((quick * quick * (to - *value)).clamp(-most, most) - 2.0 * quick * *rate) * dt;
    *value += *rate * dt;
}

impl Fighter {
    /// Can this hand hold something? Bones, nerves and muscles all have to work.
    pub fn holds(&self, k: usize) -> bool {
        self.vitals.arms[k] > 0.3
    }

    /// How firmly a weapon is held: a rifle in one hand kicks far more.
    pub fn grasp(&self, sidearm: bool) -> f64 {
        let away = matches!(self.busy, Some((Busy::Bolt | Busy::Reload | Busy::Load(_), _)));
        if self.holds(0) && self.holds(1) { if away { crate::kit::ONE_HAND } else { 1.0 } } else if sidearm { 0.8 } else { 0.4 }
    }

    /// How much of the work in the hands is done, 0 to 1.
    pub fn done(&self) -> f64 {
        self.busy.map_or(1.0, |b| 1.0 - b.1 / self.work.1.max(b.1).max(1e-6))
    }

    /// How many times longer everything takes: pain, lost blood, empty muscles and
    /// every kilo that is carried. 1 is somebody fresh in normal gear.
    pub fn heavy(&self) -> f64 {
        self.vitals.slowness().min(2.5) * self.weary()
    }

    /// The same for weight and tiredness alone.
    pub fn weary(&self) -> f64 {
        ((1.0 / self.going.quick()) * (1.15 - 0.15 * self.going.effort.fresh())).clamp(0.85, 2.2)
    }

    /// How hard the arm still throws.
    pub fn throws(&self) -> f64 {
        let arm = self.vitals.arms[0].max(self.vitals.arms[1]);
        self.going.effort.strength() * (0.4 + 0.6 * self.vitals.vigor()) * arm * (1.0 - 0.25 * self.low.min(1.0)) * (1.0 - 0.35 * self.down)
    }

    /// Nerves show in the hands.
    pub fn unsettled(&self) -> f64 {
        1.0 + 0.6 * (self.resolve.strain / self.resolve.nerve).min(1.5)
    }

    /// The kick goes through the stock into the chest, and the muscles there answer.
    pub(crate) fn kicked(&mut self, push: f64) {
        if push != 0.0 && !self.limp && self.blind.share() < 0.5 {
            let arm = self.muscles.point(&self.frame, 1, self.butt()) - self.muscles.joint(&self.frame, 1);
            self.muscles.twist(&self.frame, 1, arm.cross(self.barrel * -push));
        }
    }

    /// Where the stock rests on this body when it stands straight.
    fn butt(&self) -> V3 {
        self.stature.place(mechanics::vitals::Job::Trunk, STOCK)
    }

    /// Where the end of the weapon is. `built`: where it would be on a body that stands
    /// perfectly still. With the arms stretched out only that counts.
    pub(crate) fn stock(&self, built: V3) -> V3 {
        let Some(rest) = self.carry.rest() else { return built };
        let off = rest - built;
        let far = off.length().max(1e-6);
        built + off * ((0.65 / far).min(1.0) * (1.0 - self.blind.share()))
    }

    /// How far the weapon points above and to the right of where the eyes look.
    pub(crate) fn strays(&self, look: (f64, f64)) -> (f64, f64) {
        let (up, aside) = self.carry.off(look);
        (up - 0.5 * self.across.0, aside - 0.65 * self.across.0)
    }

    /// Height of the shoulders against standing.
    pub fn height(&self) -> f64 {
        1.0 - 0.32 * self.low - self.down * (0.80 - 0.32 * self.low)
    }
}

/// Where the stock rests on a body that stands straight.
const STOCK: V3 = v3(0.17, 1.47, -0.05);

fn swing(a: V3, b: V3) -> Turn {
    let w = 1.0 + a.dot(b);
    if w < 1e-6 {
        return Turn::about(side(a), PI);
    }
    let v = a.cross(b);
    let l = (w * w + v.dot(v)).sqrt();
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

/// A block with eight sides.
fn block([y0, y1, x, z, ax, az, bx, bz]: [f64; 8]) -> Option<Shape> {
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
    Shape::from_sides(&sides)
}

/// The numbers of such blocks, one on top of the other.
fn blocks(e: &Entry, key: &str) -> Result<Vec<Vec<f64>>, String> {
    let all = list(e, key)?;
    if all.iter().any(|b| b[..].try_into().ok().and_then(block).is_none()) {
        return Err(format!("[{}] cannot build '{key}'", e.name));
    }
    Ok(all)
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
        self.loose.selves = true;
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
                Ok(Some(Arm { gun, load, rounds: self.guns[gun].magazine, spares, warm: 20.0, jammed: false, broken: false, spent: false }))
            };
            let arms: Vec<Arm> = [arm("gun")?, arm("sidearm")?].into_iter().flatten().collect();
            let name = e.text("skill")?;
            let k = entries.iter().find(|k| k.name.strip_prefix("skill ") == Some(name)).ok_or(format!("unknown skill '{name}'"))?;
            let skill = Skill { name: name.to_string(), aim: k.above_zero("aim")?, react: k.above_zero("react")?, fear: k.above_zero("fear")?, cunning: k.number("cunning")?, training: k.number("training")?, strength: k.above_zero("strength")?, stamina: k.above_zero("stamina")?, rush: 1.0, help: 1.0, burst: 1.0 };
            let tempers = e.text("tempers")?.split(',').map(|n| {
                let n = n.trim();
                let k = entries.iter().find(|k| k.name.strip_prefix("temper ") == Some(n)).ok_or(format!("unknown temper '{n}'"))?;
                Ok(Temper { name: n.to_string(), aim: k.above_zero("aim")?, react: k.above_zero("react")?, fear: k.above_zero("fear")?, rush: k.above_zero("rush")?, help: k.number("help")?, burst: k.number("burst")? })
            }).collect::<Result<Vec<_>, String>>()?;
            let stuff = [self.scene.stuff_id(e.text("skin")?)?, self.scene.stuff_id(e.text("top")?)?, self.scene.stuff_id(e.text("trousers")?)?];
            let gun = arms.first().ok_or(format!("[{}] needs a gun", e.name))?.gun;
            let mut forms = vec![];
            for p in parts.iter().filter(|p| p.name.starts_with("part ")) {
                let name = &p.name[5..];
                let skin = match p.text("job")? { "head" => 0, "leg" => 2, _ if name == "belly" => 2, _ => 1 };
                let simple = |stuff, flesh, boxes| Pattern { stuff, flesh, boxes, hollow: vec![], shell: 0.0 };
                let mut mine = vec![simple(stuff[skin], true, blocks(p, "flesh")?)];
                mine.push(Pattern { shell: if p.text("shell").is_ok() { p.above_zero("shell")? } else { 0.0 }, ..simple(bone, false, blocks(p, "bone")?) });
                for a in entries.iter().filter(|a| a.name.starts_with("armor ") && a.text("part") == Ok(name)) {
                    if e.text("armor").is_ok_and(|w| w.split(',').any(|w| w.trim() == &a.name[6..])) {
                        let hollow = if a.text("hollow").is_ok() { blocks(a, "hollow")? } else { vec![] };
                        mine.push(Pattern { hollow, ..simple(self.scene.stuff_id(a.text("material")?)?, false, blocks(a, "box")?) });
                    }
                }
                forms.push(mine);
            }
            self.folk.kinds.push(Kind { name: e.name[5..].to_string(), gun, parts: forms, armor: e.text("armor").is_ok_and(|a| a != "none"), skill, tempers, arms, grenades: e.number("grenades")? as u32 });
        }
        self.weapon_forms()?;
        let start = self.player.body.feet;
        for e in entries.iter().filter(|e| e.name.starts_with("team ")) {
            let side = e.number("side")? as u8;
            self.folk.alike = e.text("alike").is_ok();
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

    /// Flesh, bones and gear of this kind, made to measure.
    fn fitted(&mut self, kind: usize, s: &Stature) -> Forms {
        let all = (0..self.folk.plan.parts.len()).map(|part| {
            let job = self.folk.plan.parts[part].job;
            self.folk.kinds[kind].parts[part].iter().map(|p| (self.scene.add_form(p.stuff, p.cut(job, s)), p.flesh)).collect()
        }).collect();
        std::sync::Arc::new(all)
    }

    /// All parts of a body with its gear, as loose bodies that somebody leads.
    pub(crate) fn flesh(&mut self, who: usize, forms: &Forms) -> (Vec<SolidId>, Vec<SolidId>) {
        let count = self.folk.plan.parts.len();
        let (mut mains, mut solids) = (vec![], vec![]);
        for part in 0..count {
            let forms = &forms[part];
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
        (mains, solids)
    }

    /// How much of a blow the helmet or the plates on this part take, in joules. A
    /// helmet is made for about 45: a head that falls on concrete from a good metre.
    pub(crate) fn padded(&self, who: usize, part: usize) -> f64 {
        let worn = self.folk.all[who].solids.iter().any(|s| {
            let s = &self.scene.solids[s.0];
            !s.gone && s.owner.is_some_and(|o| o.part == part) && s.name.ends_with("armour")
        });
        if worn { 45.0 } else { 0.0 }
    }

    /// Organs, blood and nerves of somebody unhurt.
    pub(crate) fn health_of(&self, plan: &Plan, who: usize, training: f64) -> Vitals {
        let mut vitals = Vitals::new(plan);
        // A third of badly wounded soldiers felt no pain at first, and a quarter little.
        let luck = Chance::new(who as u64 * 7919 + 3).next();
        vitals.feels = if luck < 0.32 { 0.15 } else if luck < 0.57 { 0.5 } else { 1.1 };
        vitals.luck = Chance::new(who as u64 * 104_729 + 11).next();
        vitals.trained = training;
        vitals
    }

    pub(crate) fn frame_of(&self, plan: &Plan, mains: &[SolidId]) -> Frame {
        Frame::new(plan.parts.iter().zip(mains).map(|(p, id)| {
            let b = &self.loose.bodies[self.scene.solids[id.0].body.unwrap()];
            Limb { parent: p.parent, joint: p.joint, middle: b.middle, mass: b.mass }
        }).collect())
    }

    pub fn add_person(&mut self, team: u8, kind: usize, feet: V3, yaw: f64) -> usize {
        let who = self.folk.all.len();
        let count = self.folk.plan.parts.len();
        let (gun, arms) = (self.folk.kinds[kind].gun, self.folk.kinds[kind].arms.clone());
        let mut luck = Chance::new(who as u64 * 104_729 + 11);
        luck.next();
        let (k, mut differ) = (&self.folk.kinds[kind], Chance::new(who as u64 * 15_485_863 + 29));
        let temper = &k.tempers[(differ.next() * k.tempers.len() as f64) as usize];
        let (mut skill, mut makeup) = (k.skill.person(temper, &mut differ), Makeup::of(k.skill.strength, k.skill.stamina, &mut differ));
        if who == 0 {
            // The player is exactly what was chosen.
            (skill, makeup) = (k.skill.clone(), Makeup::default());
        }
        let temper = temper.name.clone();
        let stature = if who == 0 || self.folk.alike { Stature::default() } else { Stature::of(makeup.weight, &mut differ) };
        let plan = std::sync::Arc::new(stature.fit(&self.folk.plan));
        let forms = self.fitted(kind, &stature);
        let (mains, solids) = self.flesh(who, &forms);
        let vitals = self.health_of(&plan, who, skill.training);
        let mut going = Going { body: makeup.weight, ..Default::default() };
        going.effort = Effort::new(18e3 * makeup.lasting);
        (going.effort.strong, going.effort.lasting) = (makeup.strong, LASTING * makeup.lasting);
        // Who keeps calm when bullets pass also bears more.
        let resolve = Resolve::new(NERVE / skill.fear.sqrt(), luck.next());
        self.folk.known.iter_mut().for_each(|k| k.push(Known::default()));
        let frame = self.frame_of(&plan, &mains);
        let turn = Turn::about(UP, yaw);
        let muscles = Muscles::start(vec![turn; count], plan.parts.iter().map(|p| feet + turn.table().of(p.joint)).collect());
        let mind = Mind::new(who, self.folk.kinds[kind].grenades);
        self.folk.all.push(Fighter {
            side: team, kind, body: Walker { feet, speed: ZERO, grounded: true, ..Default::default() }, yaw, pitch: 0.0, low: 0.0, down: 0.0, low_wish: 0.0, low_rate: 0.0, prone: false, down_rate: 0.0, lean: 0.0, yaw_rate: 0.0, tip: ZERO, was: ZERO, stood: [true; 2], gun, load: 0,
            armed: true, arms, held: 0, busy: None, work: (None, 0.0), mind, barrel: v3(0.0, 0.0, -1.0), shoulder: feet + UP * 1.4, vitals, mains, solids,
            joined: vec![true; count], limp: false, rising: None, stride: who as f64, steps: Steps::default(), hips: 0.0, resolve, toss: None, kick: None, cramp: 0, hand: 1, recoil: Recoil::default(), carry: Carry::default(), across: (0.0, 0.0), kicks: vec![], frame, muscles, sag: (0.0, 0.0), leans_on: 0.5, tuck: (0.0, 0.0), blind: Default::default(), room: (9.0, 9.0),
            pending: vec![], voice: Voice::Calm, clutch: 0.0, soles: Default::default(), beat: 0.0, breath: who as f64 * 0.37 % 1.0, aids: None, going, stature, plan, forms, fell_at: 0, skill, temper,
        });
        self.pose_person(who, 0.004);
        who
    }

    /// Where a point of the average body is now on this one.
    pub fn on_person(&self, who: usize, part: usize, built: V3) -> V3 {
        let f = &self.folk.all[who];
        self.on_body(who, part, f.stature.place(f.plan.parts[part].job, built))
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
            if !f.limp && f.vitals.awake && f.rising.is_none() && f.resolve.broken.is_none() && self.time >= f.mind.think_at {
                self.think(turn);
            }
        }
        for who in 0..count {
            self.handle(who, dt);
            self.tend(who, dt);
            self.fire_cramped(who);
            self.toss_on(who, dt);
            self.kick_on(who, dt);
            self.move_blind(who, dt);
            if self.folk.all[who].limp {
                self.tie_up(who);
                continue;
            }
            if who > 0 && self.folk.all[who].rising.is_none() {
                if self.folk.all[who].resolve.broken.is_some() {
                    self.suffer(who, dt);
                } else if !self.folk.calm {
                    self.act(who, dt);
                }
                if self.folk.all[who].limp {
                    self.tie_up(who);
                    continue;
                }
            }
            // Legs that do not carry any more simply give way.
            let f = &self.folk.all[who];
            if !f.vitals.can_stand() && f.down < 0.3 && f.rising.is_none() && f.going.climb.is_none() {
                self.collapse(who);
                self.tie_up(who);
                continue;
            }
            let f = &mut self.folk.all[who];
            let falls = !f.vitals.can_stand();
            let grasp = f.grasp(self.guns[f.gun].sidearm) * (1.0 - (1.0 - crate::blind::LOOSE) * f.blind.share());
            if who > 0 {
                f.low_rate += std::mem::take(&mut f.body.landed) * 1.3;
                let before = f.low;
                let heavy = f.weary();
                ease_softly(&mut f.low, &mut f.low_rate, f.low_wish, 8.0 / heavy, 42.0, dt);
                if !f.body.grounded {
                    f.body.feet.y += (f.low - before) * 0.42;
                }
                // Going down is quicker than getting up, and falling is quickest.
                let to = f64::from(f.prone || falls);
                ease(&mut f.down, &mut f.down_rate, to, if falls { 7.0 } else if to > 0.5 { 3.8 / heavy.sqrt() } else { 3.0 / heavy }, dt);
                let now = self.time;
                let hits: f64 = f.kicks.iter().filter(|k| k.0 <= now).map(|k| k.1).sum();
                for k in f.kicks.iter().filter(|k| k.0 <= now) {
                    f.recoil.kick(&self.guns[f.gun].hold, k.1);
                }
                f.kicked(hits);
                f.kicks.retain(|k| k.0 > now);
                for _ in 0..4 {
                    f.recoil.step(&self.guns[f.gun].hold, (1.0 + 0.25 * f.low) * grasp, dt / 4.0);
                }
            }
            if (self.time / POSE_TICK + who as u64) % 4 == 0 {
                self.mind_walls(who, dt * 4.0);
            }
            self.pose_person(who, dt);
            let trips = who > 0 && self.trips(who);
            if trips || self.topples(who) || self.folk.all[who].sag.0 < -0.42 {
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
        let near = whom == who || (self.on_person(whom, 0, v3(0.0, 1.0, 0.0)) - self.folk.all[who].body.feet).length() < 2.2;
        if !near || !self.folk.all[who].vitals.awake {
            self.folk.all[who].aids = None;
            return;
        }
        self.folk.all[who].aids = Some((whom, left - dt));
        if whom != who && left.floor() != (left - dt).floor() {
            // Somebody is there.
            self.folk.all[whom].resolve.comfort();
        }
        if left > dt {
            return;
        }
        let care = self.folk.all[who].skill.training;
        let f = &mut self.folk.all[whom];
        if let Some(b) = f.vitals.worst() {
            // Without training a strap is mostly too loose or in the wrong place.
            f.vitals.dress(&f.plan, b, 0.3 + 0.7 * care);
            // It hurts, but it also helps.
            f.vitals.agony *= 0.6;
            if whom != who {
                f.resolve.comfort();
            }
        }
        self.folk.all[who].aids = None;
        let f = &self.folk.all[who];
        if whom == who && who > 0 && care > 0.4 && f.vitals.worst().is_none() && f.vitals.ails.clear > 0.5 {
            self.say(who, Shout::Fine);
        }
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
                .map(|i| ((self.on_person(i, 0, v3(0.0, 1.0, 0.0)) - feet).length(), i)).filter(|n| n.0 < 2.0)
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
        p.tuck = f.tuck;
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
        // Flat on the belly the arms pull as well.
        let (mut g, able) = (f.going, if f.down > 0.4 { f.vitals.crawl() } else { f.vitals.pace() });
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
        let (sy, cy) = sin_cos(self.folk.all[who].yaw);
        self.keep_feet(&mut body, 1.75 - 0.5 * low, &g, (self.folk.all[who].down > 0.05).then(|| v3(-sy, 0.0, -cy) * self.folk.all[who].down));
        for (i, o) in self.folk.all.iter_mut().enumerate() {
            if i == who || o.limp {
                continue;
            }
            let hit = body.bump(g.mass, &mut o.body, o.going.mass, APART);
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

    /// Keeps weapon, knees and head out of walls and other people.
    fn mind_walls(&mut self, who: usize, dt: f64) {
        let f = &self.folk.all[who];
        let (sy, cy) = sin_cos(f.yaw);
        let ahead = v3(-sy, 0.0, -cy);
        // Nothing stands near: nothing to mind.
        let map = &self.folk.map;
        let tight = map.at(f.body.feet.x, f.body.feet.z).map_or(true, |i| self.folk.tall[i] > 0.3 || map.around(i).any(|(j, _)| self.folk.tall[j] > 0.3));
        let reach = self.guns[f.gun].reach;
        let mut free = f64::MAX;
        let mut room = (9.0, 9.0);
        // Not the barrel as it is held now, but as it would be without a wall.
        let way = if f.tuck.1 > 0.01 { let (s, c) = sin_cos(f.pitch); (ahead * c + UP * s).unit() } else { f.barrel };
        if f.armed {
            let shoulder = f.shoulder + UP * (f.tuck.0 * 0.3);
            free = self.scene.look(shoulder - way * 0.1, way, reach + 0.2).map_or(f64::MAX, |l| (l.0 - 0.1).max(0.0));
        }
        if tight {
            let look = |high: f64| self.scene.look(f.body.feet + UP * high, ahead, 0.7).map_or(9.0, |l| l.0);
            room = (look(0.45 * (1.0 - f.down) + 0.15), look(1.25 * f.height().max(0.2)));
        }
        for (i, o) in self.folk.all.iter().enumerate() {
            let to = o.body.feet - f.shoulder;
            if i == who || o.limp || to.x * to.x + to.z * to.z > 1.2 {
                continue;
            }
            let along = to.x * f.barrel.x + to.z * f.barrel.z;
            let aside = (to.x * f.barrel.z - to.z * f.barrel.x).abs();
            if along > 0.0 && aside < 0.24 {
                free = free.min((along - 0.2).max(0.0));
            }
        }
        let lacks = reach + 0.05 - free;
        // Under the arm first, and only then up, as far as the wall leaves room for it.
        let level = (way.x * way.x + way.z * way.z).sqrt();
        let fits = ((free - 0.05) * level / (reach - TUCK)).clamp(0.05, 1.0);
        let up = if lacks > TUCK { (mechanics::math::angle_of((1.0 - fits * fits).sqrt(), fits) - mechanics::math::angle_of(way.y, level)).clamp(0.0, 1.9) } else { 0.0 };
        let to = (lacks.clamp(0.0, TUCK), up);
        let f = &mut self.folk.all[who];
        let k = (dt * if to.0 > f.tuck.0 || to.1 > f.tuck.1 { 38.0 } else { 9.0 }).min(1.0);
        f.tuck.0 += (to.0 - f.tuck.0) * k;
        f.tuck.1 += (to.1 - f.tuck.1) * k;
        f.room = room;
    }

    /// Joints for somebody who does not hold them any more, and for lost limbs.
    /// Who is awake still pulls arms and legs in, and writhes when it hurts.
    pub(crate) fn tie_up(&mut self, who: usize) {
        let f = &self.folk.all[who];
        let since = self.time.saturating_sub(f.fell_at) as f64 * 1e-6;
        let v = &f.vitals;
        // Muscles go slack within a second of fainting, and at once without a brain.
        let strong = 42.0 * f.going.effort.strength();
        let firm = if v.awake { strong * (0.3 + 0.7 * v.oxygen.min(v.vigor())) * (1.0 - 0.5 * v.stunned.min(1.0)) } else if v.alive { 30.0 * (1.0 - since / 0.8).max(0.0) } else { 0.0 };
        let pain = if v.awake { (v.felt() - 0.4).clamp(0.0, 1.0) } else { 0.0 };
        let t = self.time as f64 * 1e-6;
        // Pain comes in waves, and between them people lie still.
        let wave = sin_cos(t * 0.9 + who as f64 * 2.1).0 + 0.4 * sin_cos(t * 2.3 + who as f64).0 > 0.35;
        let pain = if wave || since < 2.5 { pain } else { 0.0 };
        let moves = pain > 0.05 || v.spasm(0).is_some() && !v.awake;
        // Who gives in to a wound pulls up around it and holds it.
        let curled = if f.resolve.broken.is_some() { 1.0 } else { 0.55 + 0.45 * pain } + 0.5 * v.ails.guts;
        // Without training people roll about; with it they lie still and save blood.
        let pain = pain * (1.35 - 0.7 * f.skill.training);
        for (i, p) in f.plan.parts.iter().enumerate() {
            let Some(q) = p.parent else { continue };
            let body = |k: usize| self.scene.solids[f.mains[k].0].body;
            if let (true, Some(a), Some(b)) = (f.joined[i], body(q), body(i)) {
                let bend = match i { 0..=2 => 0.45, 3 | 4 => -0.95, 5 | 6 => -0.8, 7 | 8 => -0.3, 11 | 12 => 0.0, _ => -0.75 };
                // Curled up: this much forwards (radians), and this strong.
                let (fold, share) = match i { 1 => (-0.35, 2.5), 2 => (-0.3, 0.5), 3 | 4 => (0.8, v.arms[i - 3]), 5 | 6 => (1.5, v.arms[i - 5] * 0.7), 7 | 8 => (0.8, 2.2 * v.legs[i - 7]), 9 | 10 => (-1.2, 1.6 * v.legs[i - 9]), _ => (0.0, 1.0) };
                let writhe = pain * 0.55 * sin_cos(t * (3.1 + 0.7 * i as f64) + (who * 5 + i * 2) as f64).0;
                let (mut angle, mut strength) = (fold * curled + writhe, firm * share);
                if let Some(s) = v.spasm(i).filter(|_| !v.awake) {
                    // Stretched out like a plank, back hollow; then pulled together and
                    // let go, again and again. The joints and the ground do the rest.
                    let arch = match i { 1 => 0.22, 2 => 0.45, 3 | 4 => 0.15, 5 | 6 => 0.35, 7 | 8 => -0.12, _ => -0.05 };
                    angle = arch * s.stiff + fold * (1.0 - s.stiff) * 0.5 + fold * 0.6 * s.jerk;
                    strength = strong * share * 1.6 * s.firm;
                }
                let want = Turn::about(v3(1.0, 0.0, 0.0), angle);
                let strength = if f.vitals.there[i] && f.limp { strength } else { 0.0 };
                self.loose.ties.push(Tie { a, b, at: p.joint, bend, want, strength });
                if moves && strength > 0.0 && self.loose.bodies[b].asleep {
                    self.loose.bodies[b].wake();
                }
            }
        }
    }

    /// Where somebody wants all parts to be, and what the muscles make of it.
    /// Every part has weight: hits turn it, and weak or wounded muscles are late.
    fn pose_person(&mut self, who: usize, dt: f64) {
        let sore = self.sore(who);
        // Hands that help somebody are at the wound, wherever that goes.
        let helps = self.folk.all[who].aids.filter(|a| a.0 != who).map(|(o, _)| {
            let v = &self.folk.all[o].vitals;
            v.worst().map_or_else(|| self.on_body(o, 1, self.folk.all[o].plan.parts[1].joint), |b| self.on_body(o, v.bleeds[b].part, v.bleeds[b].at))
        });
        let f = &self.folk.all[who];
        let (leg, swings) = (f.kick.map(|k| k.leg), f.kick.map_or(ZERO, |k| self.kicking_foot(&k, f.body.feet)));
        let padded = [1, 2].map(|part| self.padded(who, part));
        let f = &mut self.folk.all[who];
        // Hits push the whole body, and turn the part that they hit.
        let (mut push, mut jolt) = (ZERO, ZERO);
        for (i, id) in f.mains.iter().enumerate() {
            let Some(b) = self.scene.solids[id.0].body.map(|b| &mut self.loose.bodies[b]).filter(|b| b.led) else { continue };
            let (p, twist) = (std::mem::take(&mut b.nudge), std::mem::take(&mut b.twist));
            let knock = std::mem::take(&mut b.knock);
            if knock > 0.0 && f.vitals.there[i] {
                f.vitals.bump(&f.plan, i, knock - if i == 1 || i == 2 { padded[i - 1] } else { 0.0 });
            }
            if p == ZERO && twist == ZERO {
                continue;
            }
            push += p;
            f.muscles.hit(&f.frame, i, b.at, p);
            f.muscles.twist(&f.frame, i, twist);
            if (3..=6).contains(&i) {
                jolt += p;
            }
        }
        f.body.shove(push, f.going.mass);
        if jolt != ZERO {
            // Whoever is hit in the arm has the weapon torn aside.
            let level = f.barrel.cross(UP).unit();
            let (up, aside) = (jolt.dot(level.cross(f.barrel)), jolt.dot(level));
            let r = if who == 0 { &mut self.player.recoil } else { &mut f.recoil };
            r.shove(&self.guns[f.gun].hold, up * 0.35, aside * 0.35);
        }
        let (sy, cy) = sin_cos(f.yaw);
        let (ahead, right) = (v3(-sy, 0.0, -cy), v3(cy, 0.0, -sy));
        let (feet, low, down) = (f.body.feet, f.low, f.down);
        let speed = v3(f.body.speed.x, 0.0, f.body.speed.z).length();
        let felt = f.vitals.felt().min(1.2);
        let shaken = 1.0 - 0.5 * f.vitals.stunned.min(1.0);
        let able = f.going.effort.strength() * (0.35 + 0.65 * f.vitals.oxygen) * shaken;

        // The legs carry the body. Only a foot on the ground can, so somebody with a
        // bad leg sinks in on that side and hurries on to the other one.
        f.stride += speed * dt * 3.4;
        // The hips turn to where the body goes, and the chest stays with the weapon.
        // Who goes backwards walks backwards, and nobody crosses the legs.
        let (along, beside) = (f.body.speed.dot(ahead), f.body.speed.dot(right));
        let to = mechanics::math::angle_of(-beside, along);
        let back = to - PI * to.signum();
        let to = if to.abs() > 2.0 || to.abs() > 1.3 && (back - f.hips).abs() < (to - f.hips).abs() { back } else { to };
        let to = to.clamp(-1.25, 1.25) * ((speed - 0.5) / 1.0).clamp(0.0, 1.0) * (1.0 - down);
        f.hips += (to - f.hips) * (9.0 * dt).min(1.0);
        let (sh, ch) = sin_cos(f.yaw + f.hips);
        let (fore, flank) = (v3(-sh, 0.0, -ch), v3(ch, 0.0, -sh));
        let run = ((speed - 1.8) / 1.5).clamp(0.0, 1.0);
        if f.body.grounded && f.going.climb.is_none() && f.rising.is_none() && down < 0.6 {
            let gait = Gait { speed: f.body.speed, ahead: fore, wide: 0.12, apart: 0.14 * (1.0 + 0.6 * low), legs: f.vitals.carry() };
            f.steps.step(feet, &gait, dt);
        } else {
            f.steps.forget();
        }
        let stands = [f.steps.stands(0), f.steps.stands(1)];
        // On both feet the weight is where it is: when one leg suddenly lets go, the
        // other one only helps once the body has moved over to it.
        let legs = f.vitals.carry();
        let better = if legs[0] + legs[1] > 0.0 { legs[1] / (legs[0] + legs[1]) } else { 0.5 };
        let goal = if stands[0] && stands[1] { better } else { 0.5 };
        f.leans_on += (goal - f.leans_on) * (1.0 - mechanics::math::exp(-dt / 0.65));
        // Landing at a run, a leg carries twice as much for a moment.
        let most = legs.map(|l| 1900.0 * able * l * (1.0 + 0.9 * run));
        let carries: f64 = if stands[0] && stands[1] {
            let weight = 1.3 * 9.81 * f.going.mass;
            most[0].min(weight * (1.0 - f.leans_on)) + most[1].min(weight * f.leans_on)
        } else {
            (0..2).filter(|&k| stands[k]).map(|k| most[k]).sum()
        };
        let mass = f.going.mass;
        // From hip to ankle with a straight leg.
        let (tall, reach) = (f.stature.tall, STRAIGHT * f.stature.tall);
        if f.body.grounded && down < 0.5 {
            let (over, swing) = Steps::round(speed);
            // A straight leg ahead can't reach lower: the hips sink until it does. And
            // how long the last foot on the ground can still push.
            let (mut straight, mut left) = (0.0f64, 0.035f64);
            for k in (0..2).filter(|&k| stands[k] && f.steps.ready()) {
                let d = (f.steps.at[k] - v3(feet.x, 0.0, feet.z)).dot(fore) + 0.05;
                if d > 0.0 {
                    straight = straight.min((reach * reach - d * d).max(0.2).sqrt() - tall * (0.84 - 0.42 * low));
                }
                left = left.max((d + 0.58 * over) / speed.max(0.1));
            }
            let walks = 9.81 - (f.sag.0 - straight.clamp(-0.07, 0.0)) * 380.0 - f.sag.1 * 33.0;
            // Running is a row of jumps: the push lasts as long as the foot is down, and
            // leaves the body with the speed it needs until the next foot lands.
            let leap = 9.81 * (0.25 * (swing - over / speed.max(0.1))).max(0.0);
            // Who would be too low by then pushes harder, or every second step would limp.
            let ends = f.sag.0 + 0.5 * (f.sag.1 + leap) * left;
            let wants = (leap - 4.0 * ends).clamp(0.3 * leap, 1.8 * leap);
            let runs = 9.81 + (wants - f.sag.1) / left;
            let hold = (mass * (walks + (runs - walks) * run)).clamp(0.0, carries.max(0.0));
            f.sag.1 += (hold / mass - 9.81) * dt;
            f.sag.0 = (f.sag.0 + f.sag.1 * dt).min(0.02 + 0.05 * run);
            if f.sag.0 >= 0.02 + 0.05 * run {
                f.sag.1 = f.sag.1.min(0.0);
            }
        } else {
            f.sag = (f.sag.0 * (1.0 - 8.0 * dt), 0.0);
        }
        let sag = f.sag.0.max(-0.5);

        // Into the start, against the stop, and into a turn.
        let pull = (f.body.speed - f.was) * (1.0 / dt);
        f.was = f.body.speed;
        let pull = v3(pull.x, 0.0, pull.z) * (0.032 * f64::from(f.body.grounded));
        let pull = if pull.length() > 0.30 { pull.unit() * 0.30 } else { pull };
        f.tip += (pull - f.tip) * (5.0 * dt).min(1.0);
        let tip = f.tip * (1.0 - down);

        let mut hip = feet + UP * ((0.08 + tall * (0.84 - 0.42 * low) - (0.03 * speed.min(1.0) + 0.03 * run) * (1.0 - 0.7 * low.min(1.0)) + sag) * (1.0 - down) + 0.17 * down) - ahead * (0.05 + 0.1 * low) * (1.0 - down);
        if let Some(r) = &mut f.rising {
            // Arms and legs push against the weight of the body and all its gear. Who
            // is too weak for that stays down.
            let wants = hip.y - feet.y;
            let most = (f.vitals.legs[0] + f.vitals.legs[1]) * 900.0 + (f.vitals.arms[0] + f.vitals.arms[1]) * 260.0;
            let push = (mass * (9.81 + 22.0 * (wants - r.high) - 9.0 * r.quick)).clamp(0.0, most * able * f.vitals.vigor());
            r.quick += (push / mass - 9.81) * dt;
            r.high += r.quick * dt;
            if r.high < 0.17 {
                (r.high, r.quick) = (0.17, r.quick.max(0.0));
            }
            r.seconds += dt;
            let near = (r.seconds / 0.9).min(1.0);
            hip = v3(r.from.x + (hip.x - r.from.x) * near, feet.y + r.high, r.from.z + (hip.z - r.from.z) * near);
            if wants - r.high < 0.03 && near >= 1.0 {
                f.rising = None;
            } else if r.seconds > 3.5 {
                // It does not work: on the belly then.
                (f.rising, f.down, f.prone) = (None, 1.0, true);
            }
        }
        // Pain bends people, and lets them tremble. Who fights for air heaves with
        // the whole chest, and a shaken head can't keep the body upright.
        let time = self.time as f64 * 1e-6;
        let ails = f.vitals.ails;
        f.breath = (f.breath + ails.breaths / 60.0 * dt) % 1.0;
        let heave = sin_cos(2.0 * PI * f.breath).0 * (ails.breaths / 15.0 - 0.8).clamp(0.0, 2.0);
        let ache = sin_cos(time * 1.3 + who as f64).0;
        let reels = ails.reels * (0.7 * sin_cos(time * 1.6 + who as f64 * 1.9).0 + 0.4 * sin_cos(time * 2.9).0);
        let tremble = (felt - 0.5).max(0.0) * 0.07 * sin_cos(time * 41.0 + who as f64).0;
        let bent = (0.08 + 0.18 * low + 0.7 * (low - 1.0).max(0.0) + 0.05 * speed.min(5.0) * 0.5 + 0.28 * felt + 0.6 * ails.guts * (0.75 + 0.25 * ache) + 0.012 * ails.breaths * 0.1 * heave + if f.toss.is_some_and(|t| !t.held) { 0.5 * low.min(1.4) } else { 0.0 }) * (1.0 - down) + 1.30 * down + tremble;
        // No head in the wall: the hips go back as far as the head comes forward.
        if f.room.1 < 1.0 && down < 0.3 {
            let far = 0.52 * sin_cos(bent.min(1.5)).0 + 0.17;
            hip = hip - ahead * (far - f.room.1).clamp(0.0, 0.42);
        }
        let (s, c) = sin_cos(bent);
        let spine = (UP * c + ahead * s + right * (0.35 * f.lean + 0.16 * reels) + tip).unit();
        let (s2, c2) = sin_cos(bent * 0.7 + 0.1);
        let upper = (UP * c2 + ahead * s2 + right * (0.5 * f.lean + 0.26 * reels) + tip * 1.2).unit();
        let turn = Turn::about(UP, f.yaw);
        let from = |built: V3, to: V3| turn.then(swing(turn.table().of(built), to));
        // The leg in front takes its side of the hips along, and the chest goes against it.
        let sways = if f.steps.ready() { (0.28 * (f.steps.at[1] - f.steps.at[0]).dot(fore)).clamp(-0.22, 0.22) * speed.min(1.0) * (1.0 - down) } else { 0.0 };
        let round = |yaw: f64, to: V3| { let t = Turn::about(UP, yaw); t.then(swing(UP, to)) };
        // On the way up all muscles help, slowly.
        let calm = if f.rising.is_some() { 0.45 } else { 1.0 };
        let stock = f.butt();
        let done = f.done();
        let (m, frame) = (&mut f.muscles, &f.frame);
        let (ground, parts) = (&self.scene.craters, f.plan.clone());
        let parts = &parts.parts;
        // Arms and legs too weak to hold themselves up lie on the ground.
        let lies = down > 0.05 || f.rising.is_some();
        let on_floor = |m: &mut Muscles, frame: &Frame, i: usize| {
            if !lies {
                return;
            }
            let end = m.point(frame, i, parts[i].end);
            if end.y < 0.05 {
                m.rest_on(frame, i, parts[i].end, ground.floor(end.x, end.z).min(feet.y) + if i > 10 { 0.015 } else { 0.045 });
            }
        };
        m.pull(frame, 0, round(f.yaw + 0.85 * f.hips + sways, spine), 420.0 * able * calm, Some(hip), dt);
        m.pull(frame, 1, round(f.yaw + 0.22 * f.hips - 0.45 * sways, upper), 320.0 * able * calm, None, dt);
        let gaze = (UP + ahead * (0.10 - f.pitch * 0.8 + 0.25 * felt + 0.8 * (0.6 - ails.clear).max(0.0)) + right * (0.3 * reels)).unit();
        m.pull(frame, 2, from(UP, if down > 0.5 { (gaze + ahead * 0.2).unit() } else { gaze }), if f.vitals.there[2] { 40.0 * able * calm } else { 0.0 }, None, dt);

        // Arms: on the weapon while they work, and one on a wound that hurts badly.
        let up = right.cross(f.barrel).unit();
        // The weapon rests on the chest and goes along with it. Nobody runs hard with it
        // at the cheek: then it is held across the chest until it is needed.
        let fires = if who == 0 { self.player.trigger || self.player.aim || self.player.fresh } else { f.mind.fires };
        let runs = speed > 4.2 && !fires && down < 0.3 || f.going.climb.is_some();
        ease_softly(&mut f.across.0, &mut f.across.1, f64::from(runs), if runs { 9.0 } else { 17.0 }, 160.0, dt);
        let arms = Arms {
            firm: able * 0.5 * (f.vitals.arms[0] + f.vitals.arms[1]),
            steady: (0.45 + 0.3 * f.skill.training + if who == 0 && self.player.aim { 0.1 } else { 0.0 }).min(0.9),
        };
        let level = f.barrel.cross(UP).unit();
        f.carry.step(&self.guns[f.gun].hold, &arms, m.point(frame, 1, stock + v3(0.03, -0.05, -0.17) * f.across.0 + v3(0.05, -0.04, 0.17) * (f.tuck.0 / TUCK)), (level.cross(f.barrel), level), (f.yaw, f.pitch), dt);
        let (grip, front) = self.guns[f.gun].grips;
        let muzzle = f.shoulder + f.barrel * (self.guns[f.gun].reach - f.recoil.tool().2 - f.tuck.0);
        // Hands go to a wound by themselves, as long as they have nothing better to
        // do: one hand, or both when nothing else counts.
        let shooting = f.clutch <= 0.0 && f.armed && if who == 0 { self.player.trigger || self.player.aim } else { f.mind.fires };
        let wound = sore.filter(|_| !shooting && f.aids.is_none() && f.toss.is_none()).map(|(part, at)| (part, m.point(frame, part, at)));
        let both = f.clutch > 0.0 || !f.armed;
        let mut first = None;
        let presses = [0, 1].map(|k| {
            // The left hand first: the right one keeps the weapon.
            let (part, at) = wound?;
            let free = f.vitals.arms[k] > 0.3 && part != 3 + k && part != 5 + k && (both || k != f.hand && first.is_none());
            free.then(|| {
                let beside = if first.is_some() { right * 0.05 - UP * 0.03 } else { ZERO };
                first = Some(k);
                at + beside
            })
        });
        for k in 0..2 {
            let s = if k == 0 { -1.0 } else { 1.0 };
            let (shoulder, lower) = (3 + k, 5 + k);
            let top = m.joint(frame, shoulder);
            let spot = if k == f.hand { grip } else { front };
            // Hands that work: at the bolt, or from the belt to the magazine and back.
            let spot = match f.busy {
                Some((Busy::Bolt, _)) if k == f.hand => {
                    let (up, back) = mechanics::handling::handle(done);
                    (grip.0 + 0.10 - 0.11 * back, grip.1 + 0.055 + 0.05 * up)
                }
                Some((Busy::Reload | Busy::Load(_), _)) if k != f.hand => {
                    let away = (done * 1.5).min(1.0);
                    let low = 0.30 * sin_cos(PI * away).0;
                    (grip.0 + 0.13 - 0.10 * low, if done > 0.9 { front.1 } else { -0.10 - low })
                }
                _ => spot,
            };
            let works = f.vitals.arms[k] > 0.3 && f.armed && f.aids.is_none();
            let edge = f.going.climb.as_ref().filter(|c| c.past(&f.body) < 0.3).map(|c| c.edge + right * (s * 0.2));
            let leans = k == 0 || f.vitals.arms[0] < 0.3;
            let hand = if let Some(t) = f.toss.filter(|t| t.hand == k) {
                // Down to the grenade, then back over the shoulder.
                if t.held { World::throwing_hand(&t, feet, top) } else { self.loose.bodies[t.body].at }
            } else if let (Some(e), true) = (edge, leans && f.vitals.arms[k] > 0.1) {
                e
            } else if let Some(at) = presses[k] {
                at
            } else if works {
                muzzle + f.barrel * spot.0 + up * spot.1
            } else if f.aids.is_some() && f.vitals.arms[k] > 0.3 {
                helps.map_or(feet + ahead * 0.45 + UP * 0.35, |at| at - ahead * 0.04) + right * (s * 0.08)
            } else {
                top - UP * 0.6 + right * (s * 0.10) + ahead * (0.05 + 0.35 * (f.steps.at[1 - k] - feet).dot(ahead).clamp(-0.5, 0.5) * speed.min(1.0))
            };
            let hand = if f.room.1 < 1.0 || f.room.0 < 1.0 || f.tuck.0 > 0.02 {
                // A hand stops at a wall.
                let to = hand - top;
                let far = to.length();
                self.scene.look(top, to * (1.0 / far.max(1e-6)), far).map_or(hand, |l| top + to * ((l.0 - 0.05).max(0.05) / far))
            } else {
                hand
            };
            let (elbow, _) = joint(top, hand, (ARM.0 * tall, ARM.1 * tall), -UP + right * (s * 0.45));
            let firm = able * calm * f.vitals.arms[k] * f64::from(f.vitals.there[shoulder]);
            m.pull(frame, shoulder, from(-UP, (elbow - top).unit()), 75.0 * firm, None, dt);
            on_floor(m, frame, shoulder);
            let elbow = m.joint(frame, lower);
            let reach = hand - elbow;
            let firm = firm * f64::from(f.vitals.there[lower]);
            m.pull(frame, lower, from(-UP, if reach.length() > 0.02 { reach.unit() } else { -UP }), 65.0 * firm, None, dt);
            on_floor(m, frame, lower);
        }
        // Legs: one step after the other, or dragged along on the belly.
        for k in 0..2 {
            let kicks = leg == Some(k);
            let s = if k == 0 { -1.0 } else { 1.0 };
            let (thigh, shin) = (7 + k, 9 + k);
            let top = m.joint(frame, thigh);
            let ws = sin_cos(f.stride + PI * k as f64).0;
            let (ankle, tilt, hangs) = if f.steps.ready() { f.steps.foot(k, top, reach, feet.y) } else { (feet + flank * (s * 0.12) + UP * 0.09, 0.5, 0.0) };
            let crawl = hip - ahead * (0.70 + 0.12 * ws * speed.min(1.0)) + right * (s * 0.16) - UP * 0.08;
            let foot = if kicks { swings } else { ankle * (1.0 - down) + crawl * down };
            // Knees go aside where a wall is in front of them.
            let open = ((f.room.0 - 0.15) * 2.5).clamp(0.1, 1.0);
            let bend = if down > 0.5 { right * s - UP * 0.2 } else { fore * open + flank * (s * (1.10 - open)) };
            let (knee, _) = joint(top, foot, (LEG.0 * tall, LEG.1 * tall), bend);
            let firm = able * calm * (0.1 + 0.9 * f.vitals.carry()[k]) * if kicks { 1.8 } else { 1.0 };
            let leg = Turn::about(UP, f.yaw + f.hips);
            let down_to = |to: V3| leg.then(swing(-UP, to));
            // A bent leg is much easier to swing than the straight one that these numbers are
            // made for, and the faster somebody runs the more it is bent.
            // Long and heavy legs have more muscle: strength goes with what they have to turn.
            let swings = if f.steps.ready() && !stands[k] { 1.0 + 1.6 * (speed / 3.0).min(1.0) } else { 1.0 + 0.5 * run };
            m.pull(frame, thigh, down_to((knee - top).unit()), 62.3 * frame.turning(thigh) * swings * firm * f64::from(f.vitals.there[thigh]), None, dt);
            on_floor(m, frame, thigh);
            let knee = m.joint(frame, shin);
            let along = (foot - knee).unit();
            // A knee only bends one way, also when the thigh comes too late.
            let above = (knee - top).unit();
            let over = along.dot((bend - above * bend.dot(above)).unit());
            let along = if over > 0.03 { (along - (bend - above * bend.dot(above)).unit() * (over - 0.03)).unit() } else { along };
            m.pull(frame, shin, down_to(along), 331.0 * frame.turning(shin) * swings.min(1.8) * firm * f64::from(f.vitals.there[shin]), None, dt);
            on_floor(m, frame, shin);
            // The sole lies flat, rolls over the ball, or hangs from the shin in the air.
            let Some(part) = f.mains.get(11 + k).map(|_| 11 + k) else { continue };
            let toes = if f.steps.ready() { f.steps.toes[k] } else { fore };
            let leans = mechanics::math::angle_of(-along.dot(toes), -along.y).clamp(-0.5, 1.9);
            let tilt = (if kicks { -0.2 } else { tilt + hangs * leans }) * (1.0 - down) + 1.5 * down;
            let to = Turn::about(UP, mechanics::math::angle_of(-toes.x, -toes.z)).then(Turn::about(v3(-toes.z, 0.0, toes.x), -tilt));
            m.pull(frame, part, to, 70.0 * firm * f64::from(f.vitals.there[part]), None, dt);
            on_floor(m, frame, part);
        }
        for i in 0..f.mains.len() {
            if !f.vitals.there[i] {
                continue;
            }
            let Some(b) = self.scene.solids[f.mains[i].0].body else { continue };
            let b = &mut self.loose.bodies[b];
            if b.led {
                b.lead(f.muscles.point(&f.frame, i, b.middle), f.muscles.turned(i), dt);
                b.spin = f.muscles.spin[i];
            }
        }
        let hands = presses.iter().flatten().count() as f64;
        let pressed = wound.filter(|_| hands > 0.0).map(|w| w.0);
        self.press(who, pressed, (0.55 * hands).min(1.0) * 1.2);
        let f = &mut self.folk.all[who];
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
            let opened = (wide / self.rounds[b.round.0].bodies[0].radius - 1.0) / 0.6;
            let torn_away = mechanics::vitals::torn_away(energy, long, opened);
            let radius = wide + torn_away * (1.0 + 0.5 * opened.clamp(0.0, 1.0));
            let f = &mut self.folk.all[o.who];
            let (mut burst, mut wound) = (None, None);
            let mut clench = 0.0f64;
            if o.main && f.vitals.there[o.part] {
                use mechanics::vitals::{Job, Kind};
                let torn = f.vitals.hit(&f.plan, &Path { part: o.part, from, to, radius, energy, through: !h.stuck });
                let inner = (to - from).unit();
                // A hand without its brain, or with a torn nerve, can close for good.
                for &i in &torn {
                    clench = clench.max(match (self.folk.plan.organs[i].kind, self.folk.plan.parts[o.part].job) {
                        (Kind::Brain, _) => 0.5,
                        (Kind::Nerve, Job::Arm(k)) if k == f.hand => 0.35,
                        _ => 0.0,
                    });
                }
                // A skull can't give way, so the pressure inside bursts it. A
                // shattered bone in a limb tears its way out with the bullet.
                let job = self.folk.plan.parts[o.part].job;
                if job == Job::Head && energy > 450.0 && torn.iter().any(|&i| self.folk.plan.organs[i].kind == Kind::Brain) {
                    burst = Some((to - inner * 0.02, 0.042 * mechanics::math::cube_root(energy / 900.0).min(1.5)));
                } else if energy > 250.0 && !h.stuck && job != Job::Trunk && torn.iter().any(|&i| self.folk.plan.organs[i].kind == Kind::Bone && f.vitals.torn[i] > 0.8) {
                    burst = Some((to, 0.018 * mechanics::math::cube_root(energy / 300.0).min(1.6)));
                }
                // More than the flesh can take: it is torn out, where the bullet leaves or,
                // when it stays inside, where it came in.
                if torn_away > 0.011 && torn_away > burst.map_or(0.0, |b: (V3, f64)| b.1) {
                    wound = Some(if h.stuck { (from, -inner, torn_away * 0.8) } else { (to, inner, torn_away) });
                }
                if self.folk.plan.parts[o.part].job == mechanics::vitals::Job::Head {
                    f.vitals.smeared = (f.vitals.smeared + 0.6).min(1.0);
                }
            }
            if o.main {
                let f = &mut self.folk.all[o.who];
                let felt = f.vitals.felt();
                f.resolve.bear(0.14 + 0.36 * (energy / 700.0).min(1.0) + 0.45 * felt);
            }
            self.clench(o.who, clench);
            if o.main {
                self.answer_hit(o.who, o.part);
            }
            self.cry_out(o.who, o.part, wide);
            if let Some((at, r)) = burst {
                let hole = mechanics::carve::ball(at, r);
                let body = self.scene.solids[h.solid.0].body;
                let all: Vec<SolidId> = self.folk.all[o.who].solids.iter().copied().filter(|s| {
                    let s = &self.scene.solids[s.0];
                    !s.gone && s.body == body && s.owner.is_some_and(|q| q.part == o.part) && !s.name.ends_with("armour")
                }).collect();
                for s in all {
                    self.cut(s, &hole);
                }
                self.folk.touched.push(o.who);
                self.bleed_event(h.exit, way, 40.0);
                self.spatter(h.exit, way, 60.0, 2.2, 6);
            }
            if let Some((at, out, r)) = wound {
                self.tear_open(o.who, o.part, h.solid, at, out, r);
                let at = if h.stuck { h.entry } else { h.exit };
                let (way, much) = (if h.stuck { h.facing } else { way }, (r / 0.025).powi(2));
                self.bleed_event(at, way, (35.0 * much).min(90.0));
                self.spatter(at, way, 50.0 * much.min(3.0), 2.6, 6);
            }
            let ml = (energy / 60.0).clamp(1.0, 25.0);
            self.bleed_event(h.entry, h.facing, ml * 0.4);
            if !h.stuck {
                self.bleed_event(h.exit, way, ml);
            }
            // Measured with fast cameras: drops leave at about twice the speed
            // forwards, in a narrow cone, as backwards in a wide one.
            self.spatter(h.entry, h.facing, ml * 0.5, 0.9, 2);
            if !h.stuck {
                self.spatter(h.exit, way, ml * 1.5, 2.6, 5);
            }
        }
    }

    /// A ragged hole in somebody, this wide, where the body was built: flesh, bone and
    /// cloth go, and what was there flies off in pieces.
    fn tear_open(&mut self, who: usize, part: usize, hit: SolidId, at: V3, out: V3, r: f64) {
        let mut luck = Chance::new(self.time ^ (hit.0 as u64) << 18 ^ 0x7ea5);
        let hole = mechanics::pierce::crater(at, out, 1.7 * r, 1.15 * r, 7, &mut luck);
        let body = self.scene.solids[hit.0].body;
        let all: Vec<SolidId> = self.folk.all[who].solids.iter().copied().filter(|s| {
            let s = &self.scene.solids[s.0];
            !s.gone && s.body == body && s.owner.is_some_and(|q| q.part == part) && !s.name.ends_with("armour")
        }).collect();
        for s in all {
            let shift = self.scene.solids[s.0].at;
            let tool: Tool = hole.iter().map(|(n, l)| (*n, l - n.dot(shift))).collect();
            // Hanging in rags already: more holes would not show.
            if self.scene.pieces(s).len() > 160 {
                continue;
            }
            let (mut pieces, mut bits) = (self.scene.pieces(s).to_vec(), vec![]);
            if mechanics::pierce::cut_out(&mut pieces, &tool, mechanics::pierce::DUST, &mut bits).is_none() {
                continue;
            }
            self.scene.reshape(s, pieces);
            self.touch_up(s);
            self.blows.push(crate::fall::Blow { solid: s, at: ZERO, push: ZERO, shatter: false, lost: None });
            let way = self.scene.solids[s.0].body.map_or(out, |b| self.loose.bodies[b].table.of(out));
            self.flake_off(s, &bits, 5, way * (3.0 + 60.0 * r), 2.0, &mut luck);
        }
        self.folk.touched.push(who);
    }

    /// What the body does by itself in the first moment. Trained people go on with
    /// what they learned: away from there, and back to the weapon. Others hold the
    /// wound with both hands, and what was in them falls.
    fn answer_hit(&mut self, who: usize, part: usize) {
        let now = self.time;
        let f = &mut self.folk.all[who];
        if who == 0 || !f.vitals.awake || f.vitals.numb > 0.0 {
            return;
        }
        let (felt, green) = (f.vitals.felt(), 1.0 - f.skill.training);
        let mut luck = Chance::new(now ^ (who as u64) << 24 ^ 0xa115);
        if felt > 0.3 {
            f.clutch = f.clutch.max((0.2 + 4.0 * green * green) * felt.min(1.3) * (0.6 + 0.8 * luck.next()));
        }
        if luck.next() < f.skill.training {
            f.mind.think_at = f.mind.think_at.min(now + (250.0 * f.vitals.slowness().min(3.0)) as u64 * TICK);
            if f.mind.act == Act::Shoot && f.mind.spot.is_none() {
                f.mind.act = Act::Wait;
            }
        } else {
            f.mind.pinned = f.mind.pinned.max(now + 2_500_000);
        }
        let drops = green * (felt - 0.45).clamp(0.0, 0.8) * if part <= 2 { 0.9 } else { 0.6 };
        if f.armed && f.cramp <= now && luck.next() < drops {
            self.drop_weapon(who);
        }
    }

    /// Blood flies off from here in drops of all sizes: most land close by, a few
    /// fly this far.
    fn spatter(&mut self, at: V3, way: V3, ml: f64, reach: f64, drops: usize) {
        let mut luck = Chance::new(self.time ^ self.events.len() as u64 ^ 0xb100d);
        for _ in 0..drops {
            let aside = v3(luck.next() - 0.5, luck.next() - 0.6, luck.next() - 0.5) * if reach > 1.0 { 1.0 } else { 1.9 };
            let far = luck.next();
            let size = luck.next();
            self.splash(at, (way + aside).unit(), ml * 2.0 * size * size / drops as f64, reach * (0.15 + 0.85 * far * far));
        }
    }

    /// What somebody shouts when this part is hit.
    fn cry_out(&mut self, who: usize, part: usize, wide: f64) {
        use mechanics::vitals::Job;
        let f = &self.folk.all[who];
        if !f.vitals.awake || wide < 0.0015 && f.vitals.felt() < 0.5 {
            return;
        }
        // What is not felt yet is not shouted about.
        if f.vitals.numb > 0.0 {
            return;
        }
        let ails = &f.vitals.ails;
        let what = match self.folk.plan.parts[part].job {
            _ if ails.back && part <= 1 => Shout::Back,
            Job::Head if f.vitals.sight < 0.6 => Shout::Eyes,
            Job::Head if ails.throat > 0.3 => Shout::Neck,
            Job::Arm(_) => Shout::Arm,
            Job::Leg(_) => Shout::Leg,
            Job::Trunk if part == 0 => Shout::Belly,
            Job::Trunk if ails.breath < 0.97 || f.vitals.torn.iter().zip(&self.folk.plan.organs).any(|(t, o)| o.kind == mechanics::vitals::Kind::Lung && *t > 0.1) => Shout::Chest,
            _ => Shout::Hit,
        };
        self.say(who, what);
    }

    fn bleed_event(&mut self, at: V3, way: V3, ml: f64) {
        let Some(stuff) = self.folk.blood else { return };
        self.events.push(Event { what: Happening::Blood, at, way, size: ml, stuff, solid: None });
        // Whoever stands in front of it gets it in the face.
        for who in 0..if ml > 4.0 { self.folk.all.len() } else { 0 } {
            if (self.folk.all[who].body.feet - at).length() > 3.0 {
                continue;
            }
            let to = self.on_person(who, 2, v3(0.0, 1.65, -0.09)) - at;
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
        let f = &self.flood;
        let inside = at.x > f.low[0] + 0.2 && at.z > f.low[1] + 0.2 && at.x < f.low[0] + f.size[0] as f64 * f.cell - 0.2 && at.z < f.low[1] + f.size[1] as f64 * f.cell - 0.2;
        if inside && ml > 4.0 {
            self.flood.add(at.x, at.z, crate::world::BLOOD, ml * 1e-6);
        }
        self.soak(at, ml);
    }

    /// Blood, breath, and who can still stand.
    fn live(&mut self, who: usize, dt: f64) {
        let f = &mut self.folk.all[who];
        let was = f.vitals.cramps();
        let lost = f.vitals.live(&f.plan, dt);
        let cramps = f.vitals.cramps() && !was;
        f.clutch = (f.clutch - dt).max(0.0);
        let ails = f.vitals.ails;
        f.beat += ails.pulse / 60.0 * dt;
        let beats = f.beat >= 1.0;
        f.beat %= 1.0;
        f.pending.resize(f.vitals.bleeds.len(), 0.0);
        let mut drops = vec![];
        for (i, litres) in lost {
            f.pending[i] += litres * 1000.0;
            let b = &f.vitals.bleeds[i];
            // An artery spurts with every beat, the rest drips.
            if if b.artery && f.vitals.alive { beats && f.pending[i] > 1.0 } else { f.pending[i] > 2.5 } {
                drops.push((b.part, b.at, b.artery, std::mem::take(&mut f.pending[i])));
            }
        }
        let pressure = f.vitals.pressure(&f.plan);
        let mut luck = Chance::new(self.time ^ (who as u64) << 40);
        for (part, at, artery, ml) in drops {
            let p = self.folk.all[who].plan.parts[part].clone();
            let (id, m) = (self.folk.all[who].mains[part], (p.joint + p.end) * 0.5);
            let (spot, _) = self.now_at(id, at, ZERO);
            let (_, out) = self.now_at(id, m, v3(at.x - m.x, 0.0, at.z - m.z).unit());
            if artery {
                // Part of it only runs down the skin, most of it near the ground.
                let runs = if spot.y < 0.45 { 0.65 } else { 0.3 };
                self.bleed_event(spot, (out + UP * 0.3).unit(), ml);
                self.splash(spot, (out + v3(luck.next() - 0.5, luck.next() * 0.4, luck.next() - 0.5)).unit(), ml * (1.0 - runs), 0.4 + 1.6 * pressure);
                self.drop_blood(v3(spot.x, 0.0, spot.z), ml * runs);
            } else {
                self.drop_blood(v3(spot.x + 0.1 * (luck.next() - 0.5), 0.0, spot.z + 0.1 * (luck.next() - 0.5)), ml);
            }
        }
        // Thick smoke makes eyes water until little is left to see.
        let eyes = self.on_person(who, 2, v3(0.0, 1.65, -0.09));
        let h = &self.air.haze;
        if let Some(c) = h.busy.and_then(|_| h.place(eyes.array())) {
            let i = h.index(c);
            let thick = h.carried[0][i] as f64 * 8000.0 + h.carried[1][i] as f64 * 300.0;
            let v = &mut self.folk.all[who].vitals;
            v.smeared = (v.smeared + (thick * 0.25).min(1.2) * dt).min(0.9);
        }
        if cramps {
            self.clench(who, 0.6);
        }
        self.leave_marks(who);
        // A cough with a torn lung brings up blood.
        if matches!(self.folk.all[who].voice, Voice::Cough | Voice::Wheeze | Voice::Gurgle) && luck.next() < 0.02 {
            let mouth = self.on_person(who, 2, v3(0.0, 1.60, -0.09));
            let (_, out) = self.now_at(self.folk.all[who].mains[2], ZERO, v3(0.0, -0.3, -1.0).unit());
            self.bleed_event(mouth, out, 1.5);
            self.splash(mouth, out, 1.5, 0.8);
        }
        if std::mem::take(&mut self.folk.all[who].vitals.noticed) {
            self.say(who, Shout::Notice);
        }
        let mass = self.weigh_gear(who);
        if who == 0 {
            self.player.going.mass = mass;
        }
        let f = &mut self.folk.all[who];
        f.going.mass = mass;
        f.voice = f.vitals.voice(&f.plan);
        if f.resolve.broken.is_some() && f.skill.training < 0.55 && matches!(f.voice, Voice::Calm | Voice::Grunt | Voice::Moan) {
            f.voice = Voice::Sob;
        }
        // Too hard a push, or fainting: down.
        if !f.limp && !f.vitals.awake {
            let (side, at, gone) = (f.side, f.body.feet, !f.vitals.awake);
            self.collapse(who);
            self.witness(who, 6.0, 0.14);
            let mate = (1..self.folk.all.len()).filter(|&i| i != who && self.folk.all[i].side == side && self.folk.all[i].vitals.awake)
                .map(|i| ((self.folk.all[i].body.feet - at).length(), i)).filter(|m| m.0 < 15.0).min_by(|a, b| a.0.total_cmp(&b.0));
            if let (Some((_, i)), true) = (mate, gone) {
                self.say(i, Shout::ManDown);
            }
        } else if self.folk.all[who].limp {
            self.get_up(who);
        }
        // What the mind makes of all this. The player decides that alone.
        let now = self.time;
        let f = &mut self.folk.all[who];
        let (felt, calm) = (f.vitals.felt(), now > f.mind.pinned + 2_000_000);
        if f.vitals.awake && f.resolve.live(felt, calm, luck.next(), dt) {
            if who == 0 {
                f.resolve.broken = None;
            } else {
                f.aids = None;
                self.say(who, Shout::Agony);
            }
        }
        let f = &mut self.folk.all[who];
        if who > 0 && f.prone && f.vitals.can_stand() && luck.next() < 0.006 {
            // Another try to get up.
            f.prone = false;
        }
        let v = &self.folk.all[who].vitals;
        if v.awake && v.losing(&self.folk.all[who].plan).0 > 0.25 && luck.next() < 0.012 {
            self.say(who, Shout::Medic);
        }
        let v = &self.folk.all[who].vitals;
        if v.awake && v.oxygen < 0.55 && v.blood < 0.72 * v.full && luck.next() < 0.02 {
            self.say_last(who, luck.next());
        } else if v.felt() > 0.9 && luck.next() < 0.012 {
            self.say(who, if luck.next() < 0.15 { Shout::Pray } else { Shout::Agony });
        }
    }

    /// The dying do not all speak alike: some pray, some are with their family, some only
    /// feel the cold. Everybody has a leaning, and it holds most of the time.
    fn say_last(&mut self, who: usize, luck: f64) {
        let leans = Chance::new(who as u64 * 6151 + 29).next();
        let at = if luck < 0.65 { leans } else { (luck - 0.65) / 0.35 };
        self.say(who, if at < 0.3 { Shout::Pray } else if at < 0.75 { Shout::Family } else { Shout::Dying });
        // It takes longer to say, and breath is short.
        let now = self.time;
        let said = &mut self.folk.all[who].mind.said;
        if *said == now {
            *said += 2_500_000;
        }
    }

    /// Nothing holds this body up any more.
    pub(crate) fn collapse(&mut self, who: usize) {
        let now = self.time;
        let f = &mut self.folk.all[who];
        f.limp = true;
        f.carry.drop();
        f.fell_at = now;
        (f.going.climb, f.body.shoved) = (None, ZERO);
        f.rising = None;
        f.aids = None;
        f.sag = (0.0, 0.0);
        // Who was just moved out of a wall or out of somebody else's way did not fly:
        // that shift is no speed to fall with.
        let hips = self.scene.solids[f.mains[0].0].body.map_or(ZERO, |b| self.loose.bodies[b].speed);
        let shift = hips - f.body.speed;
        let shift = if hips.length() > f.body.speed.length() + 1.5 { shift } else { ZERO };
        f.body.speed = ZERO;
        for (i, id) in f.mains.iter().enumerate() {
            if let (true, Some(b)) = (f.vitals.there[i], self.scene.solids[id.0].body) {
                let b = &mut self.loose.bodies[b];
                if b.led {
                    // It goes on the way it was moving.
                    b.release();
                    b.speed -= shift;
                    if b.speed.length() > 12.0 {
                        b.speed = b.speed.unit() * 12.0;
                    }
                }
            }
        }
        if !f.arms.is_empty() && !f.vitals.awake {
            f.mind.act = Act::Wait;
            if f.cramp <= now {
                self.drop_weapon(who);
            }
        }
    }

    /// Awake again: back on the feet, or on the belly when the legs do not work.
    fn get_up(&mut self, who: usize) {
        let f = &self.folk.all[who];
        // In agony nobody gets up for a while, and who gave in stays down.
        if f.resolve.broken == Some(Broken::GivesIn) {
            return;
        }
        if who > 0 && f.vitals.felt() > 0.9 && self.time < f.fell_at + 8_000_000 {
            return;
        }
        if !f.vitals.awake || f.vitals.stunned > 0.1 || f.vitals.oxygen < 0.55 || self.time < f.fell_at + 700_000 {
            return;
        }
        // Not before the body lies still.
        if self.scene.solids[f.mains[0].0].body.is_some_and(|b| self.loose.bodies[b].speed.length() > 0.7) {
            return;
        }
        let (mut at, mut turns, mut old) = (vec![], vec![], ZERO);
        for (i, id) in f.mains.iter().enumerate() {
            let b = self.scene.solids[id.0].body.map(|b| &self.loose.bodies[b]);
            at.push(b.map_or(ZERO, |b| b.to_world(f.plan.parts[i].joint)));
            turns.push(b.map_or(Turn::NONE, |b| b.turn));
            if i == 0 {
                old = b.map_or(ZERO, |b| b.at);
            }
        }
        let f = &mut self.folk.all[who];
        f.body.feet = v3(old.x, (old.y - 0.3).max(0.0), old.z);
        f.body.speed = ZERO;
        f.rising = Some(Rising { from: at[0], high: (at[0].y - f.body.feet.y).clamp(0.17, 0.9), quick: 0.0, seconds: 0.0 });
        f.steps.forget();
        if !f.vitals.can_stand() {
            // The legs do not carry: no further than onto the belly.
            (f.down, f.down_rate) = (1.0, 0.0);
            if who == 0 {
                self.player.down = 1.0;
            }
        }
        // The muscles take over from where the body lies.
        f.muscles = Muscles::start(turns, at);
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
                let (start, end) = (self.folk.all[who].plan.parts[part].joint, self.folk.all[who].plan.parts[part].end);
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
                    let p = &self.folk.all[who].plan.parts[child];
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
            self.rip(who, part, weak.1);
        }
    }

    /// Tears a part right through at this height, where it was built.
    fn rip(&mut self, who: usize, part: usize, high: f64) {
        let f = &self.folk.all[who];
        let id = f.mains[part];
        let (l, h) = pierce_box(self.scene.pieces(id));
        let high = high.clamp(l.y + 0.02, (h.y - 0.02).max(l.y + 0.02));
        let slab: Tool = vec![(UP, high + 0.002), (UP * -1.0, 0.002 - high), (v3(1.0, 0.0, 0.0), 9.0), (v3(-1.0, 0.0, 0.0), 9.0), (v3(0.0, 0.0, 1.0), 9.0), (v3(0.0, 0.0, -1.0), 9.0)];
        let mine: Vec<SolidId> = f.solids.iter().copied().filter(|s| {
            let s = &self.scene.solids[s.0];
            !s.gone && s.body == self.scene.solids[id.0].body && s.owner.is_some_and(|o| o.part == part)
        }).collect();
        for s in mine {
            self.cut(s, &slab);
        }
        let at = v3((l.x + h.x) * 0.5, high, (l.z + h.z) * 0.5);
        let f = &mut self.folk.all[who];
        f.vitals.snap(&f.plan, part);
        f.vitals.sever(&f.plan, part, at);
        self.folk.touched.push(who);
        let spot = self.on_body(who, part, at);
        self.bleed_event(spot, UP, 60.0);
        self.spatter(spot, UP, 80.0, 1.2, 7);
        self.say(who, Shout::Limb);
        self.witness(who, 7.0, 0.3);
        self.folk.all[who].resolve.bear(0.9);
    }

    /// Everybody of the same side nearby sees what happens to this one.
    fn witness(&mut self, who: usize, near: f64, load: f64) {
        let (side, at) = (self.folk.all[who].side, self.folk.all[who].body.feet);
        for (i, f) in self.folk.all.iter_mut().enumerate() {
            if i != who && f.side == side && f.vitals.awake && (f.body.feet - at).length() < near {
                f.resolve.bear(load);
            }
        }
    }

    /// Somebody who can't bear it any more. They come round by themselves, or when
    /// somebody helps.
    fn suffer(&mut self, who: usize, dt: f64) {
        let f = &self.folk.all[who];
        let (at, side) = (f.body.feet, f.side);
        match f.resolve.broken {
            Some(Broken::GivesIn) => {
                self.drop_weapon(who);
                self.collapse(who);
                return;
            }
            Some(Broken::Flees) if f.mind.act != Act::Flee => {
                // Away from whoever is known to be there, or else back where they came from.
                let foe = self.folk.known[1 - side as usize].iter().filter(|k| k.time > 0).map(|k| k.at)
                    .min_by(|a, b| (*a - at).length().total_cmp(&(*b - at).length())).unwrap_or(at + v3(if side == 0 { 10.0 } else { -10.0 }, 0.0, 0.0));
                let m = &mut self.folk.all[who].mind;
                (m.act, m.spot, m.sees, m.target) = (Act::Flee, None, false, None);
                self.run_from(who, foe);
            }
            _ => {}
        }
        let f = &mut self.folk.all[who];
        if f.resolve.broken == Some(Broken::Flees) && f.mind.path.is_empty() {
            f.resolve.broken = Some(Broken::Frozen);
        }
        if f.resolve.broken == Some(Broken::Frozen) {
            // Down on the knees, the weapon hangs, and nothing gets through.
            let m = &mut f.mind;
            (m.act, m.spot, m.sees, m.target) = (Act::Wait, None, false, None);
            m.path.clear();
        }
        self.act(who, dt);
        let f = &mut self.folk.all[who];
        if f.resolve.broken == Some(Broken::Frozen) {
            f.pitch += (-1.1 - f.pitch) * (8.0 * dt);
        }
    }

    /// A blast wave gets to one part of somebody (kilopascal there). Close by it
    /// breaks the long bones in their shafts, and the gas tears the limb off at the
    /// break. Limbs that were shot before give way sooner.
    pub(crate) fn blast_part(&mut self, who: usize, part: usize, kpa: f64) {
        use mechanics::vitals::Job;
        let f = &self.folk.all[who];
        if !f.vitals.there[part] || part <= 1 {
            return;
        }
        let id = f.mains[part];
        let size = |p: &[Piece]| p.iter().map(|p| p.volume).sum::<f64>();
        let left = (size(self.scene.pieces(id)) / size(&self.scene.forms[self.scene.solids[id.0].form.0].pieces).max(1e-9)).clamp(0.2, 1.0);
        let whole = f.vitals.bones(&f.plan, part);
        let holds = match self.folk.plan.parts[part].job { Job::Head => 2600.0, Job::Leg(_) => 1250.0, _ => 1000.0 };
        let holds = holds * left * (0.6 + 0.4 * whole);
        let p = &self.folk.all[who].plan.parts[part];
        let mut luck = Chance::new(self.time ^ (who * 16 + part) as u64);
        if kpa > holds {
            let t = if p.job == Job::Head { 0.2 } else { 0.3 + 0.35 * luck.next() };
            let high = p.joint.y + (p.end.y - p.joint.y) * t;
            self.rip(who, part, high);
        } else if kpa > 0.5 * holds && p.job != Job::Head {
            let f = &mut self.folk.all[who];
            f.vitals.snap(&f.plan, part);
        }
    }

    /// This part and everything on it falls away.
    fn come_off(&mut self, who: usize, part: usize) {
        let f = &mut self.folk.all[who];
        if !f.vitals.there[part] {
            return;
        }
        f.vitals.lose(&f.plan, part);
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
        let at = self.on_body(who, part, self.folk.all[who].plan.parts[part].joint);
        self.bleed_event(at, UP, 60.0);
        self.splash(at, UP, 80.0, 0.5);
    }
}
