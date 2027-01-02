//! What injuries do to a living body. A body has parts, and in them organs,
//! vessels, nerves and bones, all from a content file. A wound is a path through
//! it with a width and an energy. What that path tears decides how fast blood is
//! lost, outside and inside, which arms and legs still work, how much it hurts
//! and how long somebody stays awake. There are no hit points.
//!
//! The limits follow textbook numbers: about 5 litres of blood, fainting after
//! losing some 40%, about ten seconds awake once the heart stops. Flow through
//! torn organs and the weight of pain are estimates.

use crate::{ails::Ails, datafile::read, math::{sin_cos, PI}, space::{v3, V3}};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Brain,
    Cord,
    Heart,
    Lung,
    Windpipe,
    /// Bleeds inside: liver, kidneys, spleen, bowels.
    Gut,
    Vessel,
    Nerve,
    Bone,
    Eye,
}

/// A rounded rod between two points, where the body was built.
#[derive(Clone, Debug)]
pub struct Organ {
    pub name: String,
    pub kind: Kind,
    pub part: usize,
    pub a: V3,
    pub b: V3,
    pub radius: f64,
    /// Litres per minute when it is torn right through, at full pressure.
    pub flow: f64,
    /// Part of the blood that stays inside the body.
    pub inside: f64,
    /// Joules that break it: only bones.
    pub breaks: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    Head,
    Trunk,
    /// Left is 0, right is 1.
    Arm(usize),
    Leg(usize),
}

#[derive(Clone, Debug)]
pub struct Part {
    pub name: String,
    pub job: Job,
    pub parent: Option<usize>,
    /// Where it turns against its parent, and where the next part begins.
    pub joint: V3,
    pub end: V3,
}

/// What every body of one sort looks like inside.
#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub parts: Vec<Part>,
    pub organs: Vec<Organ>,
    /// Litres.
    pub blood: f64,
}

impl Plan {
    pub fn load(text: &str) -> Result<Plan, String> {
        let entries = read(text)?;
        let mut p = Plan::default();
        let points = |e: &crate::datafile::Entry, key: &str| -> Result<Vec<V3>, String> {
            e.text(key)?.split_whitespace().map(|w| {
                let n: Vec<f64> = w.split(',').filter_map(|n| n.parse().ok()).collect();
                let [x, y, z] = n[..] else { return Err(format!("[{}] cannot read '{key}'", e.name)) };
                Ok(v3(x, y, z))
            }).collect()
        };
        for e in &entries {
            if e.name == "body" {
                p.blood = e.above_zero("blood")?;
            } else if let Some(name) = e.name.strip_prefix("part ") {
                let side = usize::from(name.starts_with("right"));
                let job = match e.text("job")? {
                    "head" => Job::Head,
                    "arm" => Job::Arm(side),
                    "leg" => Job::Leg(side),
                    _ => Job::Trunk,
                };
                let parent = match e.text("parent") {
                    Ok(n) => Some(p.parts.iter().position(|q| q.name == n).ok_or(format!("[{}] unknown parent '{n}'", e.name))?),
                    Err(_) => None,
                };
                let l = points(e, "line")?;
                let [joint, end] = l[..] else { return Err(format!("[{}] 'line' needs two points", e.name)) };
                p.parts.push(Part { name: name.to_string(), job, parent, joint, end });
            } else if let Some(name) = e.name.strip_prefix("organ ") {
                let part = e.text("part")?;
                let part = p.parts.iter().position(|q| q.name == part).ok_or(format!("[{}] unknown part '{part}'", e.name))?;
                let kind = match e.text("kind")? {
                    "brain" => Kind::Brain, "cord" => Kind::Cord, "heart" => Kind::Heart, "lung" => Kind::Lung,
                    "windpipe" => Kind::Windpipe, "gut" => Kind::Gut, "vessel" => Kind::Vessel, "nerve" => Kind::Nerve,
                    "bone" => Kind::Bone, "eye" => Kind::Eye,
                    k => return Err(format!("[{}] unknown kind '{k}'", e.name)),
                };
                let or_zero = |k: &str| if e.text(k).is_ok() { e.number(k) } else { Ok(0.0) };
                let l = points(e, "line")?;
                let [a, b] = l[..] else { return Err(format!("[{}] 'line' needs two points", e.name)) };
                p.organs.push(Organ {
                    name: name.to_string(), kind, part, a, b, radius: e.above_zero("radius")?,
                    flow: or_zero("flow")?, inside: or_zero("inside")?, breaks: or_zero("breaks")?,
                });
            }
        }
        if p.parts.is_empty() || p.blood <= 0.0 {
            return Err("the body needs parts and blood".into());
        }
        Ok(p)
    }

    pub fn part(&self, name: &str) -> Option<usize> {
        self.parts.iter().position(|p| p.name == name)
    }

    /// This part and everything that hangs on it.
    pub fn beyond(&self, part: usize) -> Vec<usize> {
        let mut all = vec![part];
        for (i, p) in self.parts.iter().enumerate() {
            if p.parent.is_some_and(|q| all.contains(&q)) {
                all.push(i);
            }
        }
        all
    }
}

/// Something that went through a part, where the body was built.
#[derive(Clone, Copy, Debug)]
pub struct Path {
    pub part: usize,
    pub from: V3,
    pub to: V3,
    /// Half the width of the hole.
    pub radius: f64,
    /// Joules it left behind.
    pub energy: f64,
    /// It came out again.
    pub through: bool,
}

/// One place where blood is lost.
#[derive(Clone, Debug)]
pub struct Bleed {
    pub part: usize,
    pub at: V3,
    /// Litres per minute at full pressure.
    pub flow: f64,
    pub inside: f64,
    /// A torn artery spurts and hardly closes by itself.
    pub artery: bool,
    /// How well it is pressed shut: 0 not, 1 completely.
    pub dressed: f64,
    /// The same for a hand that lies on it, as long as it does.
    pub pressed: f64,
}

/// What somebody would let hear now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Voice {
    Calm,
    Grunt,
    Moan,
    /// It hurts enough to scream, but the teeth stay together.
    Strain,
    Scream,
    /// Torn nerves, a lost limb: beyond screaming.
    Shriek,
    /// Blood in the lungs.
    Cough,
    /// A lung that falls together: short whistling breaths.
    Wheeze,
    /// The wind knocked out.
    Gasp,
    /// Crying, when somebody can't bear it any more.
    Sob,
    /// Too weak to scream any more.
    Whimper,
    /// Out, but the body still breathes: the last breaths.
    Rattle,
    /// Breath through blood: only gurgling is left.
    Gurgle,
    Silent,
}

/// What the muscles do by themselves while nobody is at the wheel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spasm {
    /// Everything stretched out, 0 to 1.
    pub stiff: f64,
    /// The jerk of this moment, -1 to 1: bending and letting go.
    pub jerk: f64,
    /// Share of the full strength.
    pub firm: f64,
}

#[derive(Clone, Copy, Debug)]
struct Fit {
    /// Seconds so far, and when it starts and ends.
    time: f64,
    from: f64,
    stiff: f64,
    end: f64,
    /// All limbs at once, or each for itself.
    together: bool,
}

#[derive(Clone, Debug)]
pub struct Vitals {
    pub blood: f64,
    pub full: f64,
    pub bleeds: Vec<Bleed>,
    /// Per organ: 0 whole, 1 gone.
    pub torn: Vec<f64>,
    /// Per part: it still hangs on the body.
    pub there: Vec<bool>,
    /// 1 working, 0 useless.
    pub arms: [f64; 2],
    pub legs: [f64; 2],
    pub sight: f64,
    /// Pain as the wounds would give it, and how much of it is felt.
    pub pain: f64,
    pub adrenaline: f64,
    /// Fresh pain of the last hit and of nerves, that comes and goes.
    pub agony: f64,
    /// Oxygen left in the brain: 1 full, 0 nothing.
    pub oxygen: f64,
    /// A lung that slowly falls together, per lung.
    air: [f64; 2],
    /// A blow that takes the breath away, seconds.
    pub stunned: f64,
    /// Knocked out: seconds until somebody can come round again.
    pub out: f64,
    pub awake: bool,
    pub alive: bool,
    dark: f64,
    /// Convulsions, and what nobody can know about this body (0 to 1).
    fit: Option<Fit>,
    pub luck: f64,
    /// A heart goes on for a minute or two when the brain is gone.
    beat: f64,
    /// Hearing of both ears together, 1 is good, and seconds of ringing left.
    pub hearing: f64,
    pub ringing: f64,
    /// Share of pain this person feels. Many wounded soldiers feel little at first.
    pub feels: f64,
    /// Blood, dirt or smoke in the eyes: 1 is blind. It wears off.
    pub smeared: f64,
    /// A leg that was just hit lets go for a moment, whatever is broken.
    pub give: [f64; 2],
    /// A shaken brain: balance, aim and thinking suffer. It wears off.
    pub dizzy: f64,
    /// Seconds until a wound is noticed that hardly hurt at first.
    pub numb: f64,
    /// It was noticed just now. Whoever reads this sets it back.
    pub noticed: bool,
    /// How well somebody learned to keep the teeth together, 0 to 1.
    pub trained: f64,
    /// How all this shows from outside.
    pub ails: Ails,
}

/// The shortest way between two stretches of line.
pub fn between(a: V3, b: V3, c: V3, d: V3) -> f64 {
    let (u, v, w) = (b - a, d - c, a - c);
    let (uu, uv, vv, uw, vw) = (u.dot(u).max(1e-12), u.dot(v), v.dot(v).max(1e-12), u.dot(w), v.dot(w));
    let n = uu * vv - uv * uv;
    let mut s = if n > 1e-12 { ((uv * vw - vv * uw) / n).clamp(0.0, 1.0) } else { 0.0 };
    let t = ((uv * s + vw) / vv).clamp(0.0, 1.0);
    s = ((uv * t - uw) / uu).clamp(0.0, 1.0);
    (a + u * s - c - v * t).length()
}

/// How far around its path a bullet really tears the flesh away (m), not only stretches it.
/// What it leaves there per metre has to be more than flesh can take: about 4.5 joules per cubic
/// centimetre. Flesh springs back from a smooth bullet, but not from one that has opened, because
/// the edges cut it first. `opened`: 0 smooth, 1 wide open.
pub fn torn_away(energy: f64, long: f64, opened: f64) -> f64 {
    (energy.max(0.0) / long.max(0.02) / (crate::math::PI * 4.5e6)).sqrt() * (0.38 + 0.62 * opened.clamp(0.0, 1.0))
}

impl Vitals {
    pub fn new(plan: &Plan) -> Vitals {
        Vitals {
            blood: plan.blood, full: plan.blood, bleeds: vec![], torn: vec![0.0; plan.organs.len()], there: vec![true; plan.parts.len()],
            arms: [1.0; 2], legs: [1.0; 2], sight: 1.0, pain: 0.0, adrenaline: 0.0, agony: 0.0, oxygen: 1.0, air: [1.0; 2],
            stunned: 0.0, out: 0.0, awake: true, alive: true, dark: 0.0, fit: None, luck: 0.5, beat: 0.0, hearing: 1.0, ringing: 0.0, feels: 1.0, smeared: 0.0,
            give: [0.0; 2], dizzy: 0.0, numb: 0.0, noticed: false, trained: 0.5, ails: Ails::default(),
        }
    }

    /// Something went through here. Gives the names of what it tore.
    pub fn hit(&mut self, plan: &Plan, p: &Path) -> Vec<usize> {
        let long = (p.to - p.from).length().max(0.01);
        // Flesh is pushed aside around the path, further the more energy it gets.
        // What stretches survives that; liver, brain and nerves do not.
        let stretch = (p.energy / long / (crate::math::PI * 1.0e6)).max(0.0).sqrt().min(0.09);
        // How wide it tears what it meets. A crumb only nicks a vessel as wide as a finger.
        let tears = 0.6 * p.radius + 0.3 * stretch;
        let nick = |wide: f64| (tears / wide).min(1.0).powi(2);
        let mut found = vec![];
        let (pain, agony) = (self.pain, self.agony);
        for (i, o) in plan.organs.iter().enumerate().filter(|(_, o)| o.part == p.part) {
            let far = between(p.from, p.to, o.a, o.b);
            let (cut, near) = (far - o.radius - p.radius, far - o.radius);
            let harm = match o.kind {
                Kind::Vessel | Kind::Nerve => if cut < 0.0 { nick(o.radius.max(0.003)) } else if o.kind == Kind::Nerve && near < stretch * 0.6 { 0.6 } else { 0.0 },
                Kind::Bone => if near < p.radius { (p.energy / o.breaks.max(1.0)).min(1.0) } else { 0.0 },
                Kind::Brain | Kind::Gut => {
                    let torn = if cut < 0.0 { 0.25 * nick(0.006) + p.radius / o.radius } else { 0.0 };
                    torn.max(((stretch - near) / o.radius).clamp(0.0, 1.0) * if o.kind == Kind::Brain { 1.0 } else { 0.7 })
                }
                Kind::Cord => if cut < 0.0 || near < stretch * 0.4 { 1.0 } else { 0.0 },
                // A heart full of blood bursts more easily than muscle does.
                Kind::Heart => if cut < 0.0 { (0.35 * nick(0.006) + stretch / o.radius * 0.6).min(1.0) } else { ((stretch * 0.6 - near) / o.radius).clamp(0.0, 0.8) },
                Kind::Lung => if cut < 0.0 { (0.2 * nick(0.006) + 2.0 * p.radius / o.radius + 0.4 * stretch / o.radius).min(1.0) } else { 0.0 },
                Kind::Windpipe | Kind::Eye => if cut < 0.0 { 1.0 } else { 0.0 },
            };
            if harm <= 0.02 {
                continue;
            }
            found.push(i);
            let more = harm * (1.0 - self.torn[i]);
            self.torn[i] += more;
            if o.flow > 0.0 {
                let at = p.from + (p.to - p.from) * 0.5;
                self.bleeds.push(Bleed { part: p.part, at, flow: o.flow * more, inside: o.inside, artery: o.kind == Kind::Vessel, dressed: 0.0, pressed: 0.0 });
            }
            match o.kind {
                Kind::Nerve => {
                    self.agony += 0.8 * more;
                    self.pain += 0.45 * more;
                }
                Kind::Bone => self.pain += 0.35 * more,
                Kind::Gut => self.pain += 0.25 * more,
                _ => self.pain += 0.1 * more,
            }
        }
        // Muscle and skin: by the size of the hole and what was stretched.
        let size = long * (p.radius + 0.25 * stretch) * 2.0 * 1e4;
        self.bleeds.push(Bleed {
            part: p.part, at: p.from, flow: (0.0012 * size).min(0.35), inside: if p.through { 0.15 } else { 0.35 }, artery: false, dressed: 0.0, pressed: 0.0,
        });
        self.pain += (0.002 * size).min(0.35);
        self.agony = (self.agony + (0.002 * size).min(0.3)).min(1.5);
        self.adrenaline = (self.adrenaline + 0.5).min(1.0);
        // Muscles around a wound let go at once, and come back after a moment.
        match plan.parts[p.part].job {
            Job::Leg(k) => self.give[k] = (self.give[k] + 0.8 + p.energy / 700.0).min(1.0),
            Job::Head => self.dizzy = (self.dizzy + 0.4 + p.energy / 500.0).min(2.5),
            _ => {}
        }
        // Many wounds are noticed only later: by the blood, or when it gets quiet.
        // Never broken bones, torn nerves or organs.
        let plain = found.iter().all(|&i| matches!(plan.organs[i].kind, Kind::Vessel | Kind::Lung));
        let luck = (self.luck * 17.0 + self.bleeds.len() as f64 * 0.377) % 1.0;
        if plain && pain < 0.1 && plan.parts[p.part].job != Job::Head && p.energy < 900.0 && luck < 0.45 {
            self.numb = self.numb.max((4.0 + 40.0 * luck) * (1.2 - 0.5 * self.trained));
            self.agony = agony + 0.2 * (self.agony - agony);
        } else if self.pain > pain + 0.05 {
            self.numb = 0.0;
        }
        self.stunned = (self.stunned + 0.05 + 0.25 * (p.energy / 1000.0).min(2.0)).min(1.2);
        let brain = plan.organs.iter().zip(&self.torn).filter(|(o, _)| o.kind == Kind::Brain).map(|(_, t)| *t).fold(0.0, f64::max);
        let was = self.alive;
        self.work_out(plan);
        if was && !self.alive {
            self.beat = 1.0;
        }
        if found.iter().any(|&i| plan.organs[i].kind == Kind::Brain) && brain > 0.04 {
            self.storm(brain, 0.75);
        }
        self.ails = Ails::of(self, plan);
        found
    }

    /// An injured brain fires at random: first everything is stretched, then it
    /// jerks, slower and slower. Where too much is gone, nothing is left to fire.
    fn storm(&mut self, torn: f64, chance: f64) {
        let luck = self.luck * 7.0 % 1.0;
        if torn < 0.9 && luck < chance && self.fit.is_none() {
            self.fit = Some(Fit { time: 0.0, from: 0.15, stiff: 2.0 + 5.0 * luck, end: 10.0 + 40.0 * luck * (1.1 - torn), together: true });
        }
    }

    /// All muscles fire at once, the fingers too.
    pub fn cramps(&self) -> bool {
        self.fit.is_some_and(|f| f.together && f.time < f.from + f.stiff + 2.0)
    }

    /// The spasm of this moment in one limb, if there is any.
    pub fn spasm(&self, limb: usize) -> Option<Spasm> {
        let f = self.fit.filter(|f| f.time > f.from && f.time < f.end)?;
        let t = f.time - f.from;
        let fade = ((f.end - f.time) / 3.0).min(1.0);
        if t < f.stiff {
            return Some(Spasm { stiff: 1.0, jerk: 0.15 * sin_cos(2.0 * PI * 8.0 * t).0, firm: fade });
        }
        // From five jerks a second down to one and a half. The turn is added up, so
        // that it never jumps.
        let long = (f.end - f.from - f.stiff).max(0.1);
        let u = t - f.stiff;
        let turns = 5.0 * u - 3.5 * u * u / (2.0 * long);
        let own = if f.together { 0.05 } else { 2.4 } * limb as f64;
        let s = sin_cos(2.0 * PI * turns * if f.together { 1.0 } else { 0.6 + 0.13 * (limb % 5) as f64 } + own).0;
        // A quick pull and a slower release.
        Some(Spasm { stiff: 0.25, jerk: if s > 0.2 { 1.0 } else { -0.35 }, firm: fade * if f.together { 1.0 } else { 0.55 } })
    }

    /// Muscles need blood: from a fifth of it gone people get weak, pale and
    /// confused, long before they faint.
    pub fn vigor(&self) -> f64 {
        ((self.blood / self.full - 0.52) / 0.28).clamp(0.0, 1.0)
    }

    /// A limb is cut somewhere along its length. The stump stays.
    pub fn sever(&mut self, plan: &Plan, part: usize, at: V3) {
        for b in self.bleeds.iter_mut().filter(|b| b.part == part && b.at.y < at.y) {
            b.flow = 0.0;
        }
        for (o, t) in plan.organs.iter().zip(&mut self.torn).filter(|(o, _)| o.part == part && o.kind != Kind::Eye) {
            if o.a.y.min(o.b.y) < at.y && o.a.y.max(o.b.y) > at.y {
                *t = 1.0;
            }
        }
        let flow = match plan.parts[part].job { Job::Head => 6.0, Job::Trunk => 8.0, Job::Arm(_) => 0.8, Job::Leg(_) => 1.8 };
        self.bleeds.push(Bleed { part, at, flow, inside: 0.0, artery: true, dressed: 0.0, pressed: 0.0 });
        self.pain += 0.6;
        self.agony = (self.agony + 1.0).min(1.5);
        self.adrenaline = 1.0;
        self.work_out(plan);
    }

    /// A part is gone, with everything on it.
    pub fn lose(&mut self, plan: &Plan, part: usize) {
        if !self.there[part] {
            return;
        }
        for i in plan.beyond(part) {
            self.there[i] = false;
        }
        self.bleeds.retain(|b| self.there[b.part]);
        let stump = plan.parts[part].parent.unwrap_or(part);
        // Everything that ran through here is cut: the arteries of a limb.
        let flow = match plan.parts[part].job { Job::Head => 6.0, Job::Trunk => 8.0, Job::Arm(_) => 0.8, Job::Leg(_) => 1.8 };
        self.bleeds.push(Bleed { part: stump, at: plan.parts[part].joint, flow, inside: 0.0, artery: true, dressed: 0.0, pressed: 0.0 });
        self.pain += 0.6;
        self.agony = (self.agony + 1.0).min(1.5);
        self.adrenaline = 1.0;
        self.work_out(plan);
    }

    /// A pressure wave, in kilopascal: ears suffer first, then lungs. The limits are
    /// those for short pulses: ears from 34, half of them torn at 103, lungs from
    /// 207 and badly at 552.
    pub fn blast(&mut self, plan: &Plan, pressure: f64) {
        if pressure < 1.5 {
            return;
        }
        // Louder than any gun: for a while nothing is heard but ringing.
        self.ringing = self.ringing.max((6.5 * pressure.sqrt()).min(60.0));
        if pressure < 8.0 {
            return;
        }
        self.stunned = (self.stunned + pressure / 70.0).min(6.0);
        // The shock goes through the skull as well.
        self.out = self.out.max(((pressure - 200.0) / 12.0).clamp(0.0, 90.0));
        self.dizzy = (self.dizzy + (pressure - 20.0).max(0.0) / 130.0).min(2.5);
        self.adrenaline = 1.0;
        if pressure > 34.0 {
            let torn = (0.5 * crate::math::ln(pressure / 34.0) / 1.108).min(1.0);
            self.hearing = self.hearing.min(1.0 - 0.85 * torn);
            self.pain += 0.15 * torn;
        }
        if pressure > 140.0 {
            self.storm(0.1, 0.3);
        }
        let much = ((pressure - 207.0) / 345.0).clamp(0.0, 1.0);
        if much > 0.0 {
            for (i, o) in plan.organs.iter().enumerate().filter(|(_, o)| o.kind == Kind::Lung) {
                self.torn[i] = (self.torn[i] + much).min(1.0);
                self.bleeds.push(Bleed { part: o.part, at: o.a, flow: o.flow * much, inside: 1.0, artery: false, dressed: 0.0, pressed: 0.0 });
            }
            self.pain += 0.4 * much;
        }
        // Right beside it the wave goes through the whole trunk: liver and spleen burst,
        // and air from the torn lungs gets into the blood and stops the heart.
        let burst = ((pressure - 450.0) / 700.0).clamp(0.0, 1.0);
        if burst > 0.0 {
            for (i, o) in plan.organs.iter().enumerate().filter(|(_, o)| matches!(o.kind, Kind::Gut | Kind::Heart)) {
                let much = if o.kind == Kind::Heart { burst * burst } else { burst };
                self.torn[i] = (self.torn[i] + much).min(1.0);
                self.bleeds.push(Bleed { part: o.part, at: o.a, flow: o.flow * much, inside: 1.0, artery: false, dressed: 0.0, pressed: 0.0 });
            }
            self.stunned = (self.stunned + 12.0 * burst).min(18.0);
        }
        self.work_out(plan);
    }

    /// A blow without a hole, in joules: falling, being thrown against a wall, a
    /// brick on the head. Spread over a wide spot, so it takes more than a bullet.
    pub fn bump(&mut self, plan: &Plan, part: usize, energy: f64) {
        if energy < 15.0 || !self.there[part] {
            return;
        }
        let head = plan.parts[part].job == Job::Head;
        self.pain += (energy / 1500.0).min(0.3);
        self.agony = (self.agony + energy / 400.0).min(1.5);
        // A blow on the chest, through a plate as well, takes the breath away.
        let trunk = plan.parts[part].job == Job::Trunk;
        self.stunned = (self.stunned + energy / if head { 45.0 } else if trunk { 120.0 } else { 400.0 }).min(6.0);
        if head {
            self.dizzy = (self.dizzy + energy / 90.0).min(2.5);
        }
        if let Job::Leg(k) = plan.parts[part].job {
            self.give[k] = (self.give[k] + energy / 400.0).min(1.0);
        }
        if head {
            self.out = self.out.max(((energy - 80.0) / 15.0).clamp(0.0, 60.0));
        }
        if head && energy > 60.0 {
            self.storm(0.1, 0.25);
        }
        for (i, o) in plan.organs.iter().enumerate().filter(|(_, o)| o.part == part) {
            let most = match o.kind {
                Kind::Bone => 3.0 * o.breaks,
                Kind::Brain => 260.0,
                // Liver and spleen burst from hard blows.
                Kind::Gut => 900.0,
                Kind::Lung => 1400.0,
                _ => continue,
            };
            let harm = ((energy / most - 0.5) * 1.2).clamp(0.0, 1.0) * (1.0 - self.torn[i]);
            if harm > 0.02 {
                self.torn[i] += harm;
                self.pain += 0.3 * harm;
                if o.flow > 0.0 {
                    self.bleeds.push(Bleed { part, at: o.a, flow: o.flow * harm * 0.5, inside: 1.0, artery: false, dressed: 0.0, pressed: 0.0 });
                }
            }
        }
        self.work_out(plan);
    }

    /// How whole the bones of this part are, 1 is unbroken.
    pub fn bones(&self, plan: &Plan, part: usize) -> f64 {
        plan.organs.iter().zip(&self.torn).filter(|(o, _)| o.part == part && o.kind == Kind::Bone).map(|(_, t)| 1.0 - t).fold(1.0, f64::min)
    }

    /// The bone of this part breaks.
    pub fn snap(&mut self, plan: &Plan, part: usize) {
        for (i, _) in plan.organs.iter().enumerate().filter(|(_, o)| o.part == part && o.kind == Kind::Bone) {
            if self.torn[i] < 1.0 {
                self.torn[i] = 1.0;
                self.pain += 0.35;
                self.agony = (self.agony + 0.6).min(1.5);
            }
        }
        self.work_out(plan);
    }

    /// How clear somebody can speak: a broken jaw or an open throat leaves noises.
    pub fn speech(&self, plan: &Plan) -> f64 {
        plan.organs.iter().zip(&self.torn).fold(1.0, |s, (o, t)| s * match o.kind {
            Kind::Windpipe => 1.0 - t,
            Kind::Bone if o.name == "jaw" => 1.0 - 0.9 * t,
            _ => 1.0,
        })
    }

    /// How much is heard now.
    pub fn hears(&self) -> f64 {
        self.hearing / (1.0 + 0.4 * self.ringing)
    }

    /// What still works follows from what is torn.
    fn work_out(&mut self, plan: &Plan) {
        self.arms = [1.0; 2];
        self.legs = [1.0; 2];
        for (i, p) in plan.parts.iter().enumerate() {
            if !self.there[i] {
                match p.job {
                    Job::Arm(s) => self.arms[s] = 0.0,
                    Job::Leg(s) => self.legs[s] = 0.0,
                    Job::Head | Job::Trunk => self.alive = false,
                }
            }
        }
        let mut eyes = (0.0, 0.0);
        for (o, &t) in plan.organs.iter().zip(&self.torn) {
            if o.kind == Kind::Eye {
                eyes = (eyes.0 + t, eyes.1 + 1.0);
            }
            if t < 0.05 {
                continue;
            }
            let left = match o.kind { Kind::Bone => (1.0 - 1.4 * t).max(0.0), Kind::Nerve => 1.0 - t, _ => 1.0 };
            match (o.kind, plan.parts[o.part].job) {
                (Kind::Bone | Kind::Nerve, Job::Arm(s)) => self.arms[s] *= left,
                // On a broken foot one can still hobble, on the heel.
                (Kind::Bone, Job::Leg(s)) if o.name.contains("foot") => self.legs[s] *= 0.45 + 0.55 * left,
                (Kind::Bone | Kind::Nerve, Job::Leg(s)) => self.legs[s] *= left,
                // The hip carries both.
                (Kind::Bone, Job::Trunk) if o.name.contains("pelvis") => self.legs = self.legs.map(|l| l * left),
                (Kind::Cord, Job::Head) => {
                    self.arms = [0.0; 2];
                    self.legs = [0.0; 2];
                    self.air = [0.0; 2];
                }
                (Kind::Cord, _) => self.legs = [0.0; 2],
                (Kind::Brain, _) if t > 0.3 => self.awake = false,
                _ => {}
            }
            if o.kind == Kind::Brain && t > 0.45 || o.kind == Kind::Cord && plan.parts[o.part].job == Job::Head && t > 0.5 {
                self.alive = false;
            }
        }
        self.sight = if eyes.1 > 0.0 { 1.0 - eyes.0 / eyes.1 } else { 1.0 };
        if !self.alive {
            self.awake = false;
        }
    }

    /// Blood pressure, 1 is normal. The body keeps it up for the first losses.
    pub fn pressure(&self, plan: &Plan) -> f64 {
        let left = self.blood / self.full;
        let heart = plan.organs.iter().zip(&self.torn).filter(|(o, _)| o.kind == Kind::Heart).map(|(_, t)| 1.0 - t).fold(1.0, f64::min);
        ((left - 0.42) / 0.43).clamp(0.0, 1.0) * heart * if self.alive { 1.0 } else { self.beat }
    }

    /// Some time passes. Gives the litres that ran out of each bleed to the outside.
    pub fn live(&mut self, plan: &Plan, dt: f64) -> Vec<(usize, f64)> {
        let push = self.pressure(plan);
        let mut out = vec![];
        for (i, b) in self.bleeds.iter_mut().enumerate() {
            let run = b.flow * (1.0 - b.dressed.max(b.pressed) * (1.0 - b.inside)) * push.max(if self.alive { 0.0 } else { 0.02 }) * dt / 60.0;
            let run = run.min(self.blood);
            self.blood -= run;
            let seen = run * (1.0 - b.inside);
            if seen > 0.0 {
                out.push((i, seen));
            }
            // Small wounds close in minutes, a torn artery hardly at all.
            b.flow *= 1.0 - dt / if b.artery { 1800.0 } else { 240.0 };
        }
        for (k, (o, t)) in plan.organs.iter().zip(&self.torn).filter(|(o, _)| o.kind == Kind::Lung).enumerate().take(2) {
            // A lung with a hole falls together in minutes.
            let _ = o;
            // One that is torn everywhere gives up in half a minute.
            self.air[k] = (self.air[k] - t * (1.0 + 4.0 * t.powi(6)) * dt / 150.0).max((1.0 - 1.3 * t).max(0.0) * 0.8 * f64::from(*t > 0.0)).min(self.air[k]);
        }
        let choked = plan.organs.iter().zip(&self.torn).any(|(o, t)| o.kind == Kind::Windpipe && *t > 0.5);
        let breath = (self.air[0] + self.air[1]).min(1.0) * if choked { 0.35 } else { 1.0 };
        self.beat = (self.beat - dt / 90.0).max(0.0);
        if let Some(f) = &mut self.fit {
            f.time += dt;
        }
        let supply = push.min(breath);
        // Full supply fills up in seconds. Without any, about ten seconds are left.
        self.oxygen = (self.oxygen + if supply > 0.45 { (supply - 0.45) * dt * 0.4 } else { (supply - 0.45) / 0.45 * dt / 13.0 }).clamp(0.0, 1.0);
        self.dark = if self.oxygen <= 0.0 { self.dark + dt } else { 0.0 };
        if self.dark > 200.0 {
            self.alive = false;
        }
        self.adrenaline = (self.adrenaline - dt / 90.0).max(0.0);
        self.agony = (self.agony - self.agony * dt / 6.0).max(self.nerve_pain(plan) * 0.5);
        self.stunned = (self.stunned - dt).max(0.0);
        self.ringing = (self.ringing - dt).max(0.0);
        self.smeared = (self.smeared - dt / 9.0).max(0.0);
        self.give = self.give.map(|g| (g - dt / 0.9).max(0.0));
        self.dizzy = (self.dizzy - dt / 25.0).max(0.0);
        if self.numb > 0.0 {
            self.numb -= dt;
            if self.numb <= 0.0 || self.blood < 0.88 * self.full {
                // Warm and wet: there it is.
                (self.numb, self.noticed) = (0.0, true);
                self.agony = (self.agony + 0.25).min(1.5);
            }
        }
        let brain = plan.organs.iter().zip(&self.torn).filter(|(o, _)| o.kind == Kind::Brain).map(|(_, t)| *t).fold(0.0, f64::max);
        // Nobody wakes up at the same point where they fainted.
        let was = self.awake;
        // Nobody is there during a seizure, nor for some time after it.
        let away = self.fit.is_some_and(|f| f.together && f.time < f.end + 5.0);
        self.out = (self.out - dt).max(0.0);
        self.awake = self.alive && !away && self.out <= 0.0 && brain < 0.3 && self.oxygen > if self.awake { 0.25 } else { 0.5 };
        if was && !self.awake && self.alive && self.out <= 0.0 && self.fit.is_none() && self.luck * 13.0 % 1.0 < 0.9 {
            // Nine in ten jerk when the brain runs out of air: for some twelve
            // seconds, after a few without any. Every limb for itself.
            self.fit = Some(Fit { time: 0.0, from: 2.0 + 4.0 * self.luck, stiff: 1.0 + 2.0 * (self.luck * 5.0 % 1.0), end: 12.0 + 9.0 * (self.luck * 3.0 % 1.0), together: false });
        } else if self.awake && self.fit.is_some() {
            self.fit = None;
            self.stunned = self.stunned.max(2.0);
        }
        self.ails = Ails::of(self, plan);
        out
    }

    fn nerve_pain(&self, plan: &Plan) -> f64 {
        plan.organs.iter().zip(&self.torn).filter(|(o, _)| o.kind == Kind::Nerve && self.there[o.part]).map(|(_, t)| *t).fold(0.0, f64::max)
    }

    /// Air that gets in, 1 is two whole lungs.
    pub fn breath(&self, plan: &Plan) -> f64 {
        let choked = plan.organs.iter().zip(&self.torn).any(|(o, t)| o.kind == Kind::Windpipe && *t > 0.5);
        (self.air[0] + self.air[1]) * 0.5 * if choked { 0.35 } else { 1.0 }
    }

    /// What each leg carries at this moment.
    pub fn carry(&self) -> [f64; 2] {
        [self.legs[0] * (1.0 - self.give[0]), self.legs[1] * (1.0 - self.give[1])]
    }

    /// Pain that gets through. Right after a hit adrenaline hides much of it.
    pub fn felt(&self) -> f64 {
        if self.awake { (self.pain * self.feels * if self.numb > 0.0 { 0.15 } else { 1.0 - 0.65 * self.adrenaline } + self.agony).min(2.0) } else { 0.0 }
    }

    /// How many times slower somebody reacts.
    pub fn slowness(&self) -> f64 {
        1.0 + 1.2 * self.felt() + 1.5 * (1.0 - self.vigor()) + 2.0 * (1.0 - self.oxygen) + 1.5 * self.stunned.min(1.0) + 0.6 * self.dizzy.min(1.5)
    }

    /// How much the hands shake, 1 is calm.
    pub fn shaking(&self) -> f64 {
        let hands = self.arms[0].min(self.arms[1]);
        1.0 + 3.0 * self.felt() + 2.5 * (1.0 - self.vigor()) + 3.0 * (1.0 - self.oxygen) + 2.5 * (1.0 - hands) + 1.0 * self.adrenaline + 1.2 * self.dizzy.min(1.5) + 1.0 * (1.0 - self.ails.breath)
    }

    pub fn can_stand(&self) -> bool {
        self.awake && self.legs[0].min(self.legs[1]) > 0.35 && self.oxygen > 0.4 && self.vigor() > 0.25
    }

    /// Share of the normal walking speed that is left.
    pub fn pace(&self) -> f64 {
        let legs = self.legs[0].min(self.legs[1]);
        (legs * (0.35 + 0.65 * self.vigor()) * (1.0 - 0.3 * self.felt().min(1.0)) * (0.4 + 0.6 * self.oxygen) * self.ails.slows()).clamp(0.0, 1.0)
    }

    /// Share of it that is left flat on the belly: arms pull, knees push.
    pub fn crawl(&self) -> f64 {
        let (arms, legs) = (self.arms[0] + self.arms[1], self.legs[0] + self.legs[1]);
        (0.05 + 0.3 * arms + 0.175 * legs) * (0.35 + 0.65 * self.vigor()) * (1.0 - 0.3 * self.felt().min(1.0)) * (0.5 + 0.5 * self.ails.breath)
    }

    pub fn voice(&self, plan: &Plan) -> Voice {
        let throat = plan.organs.iter().zip(&self.torn).any(|(o, t)| o.kind == Kind::Windpipe && *t > 0.5);
        let lung = plan.organs.iter().zip(&self.torn).filter(|(o, _)| o.kind == Kind::Lung).map(|(_, t)| *t).fold(0.0, f64::max);
        let brain = plan.organs.iter().zip(&self.torn).filter(|(o, _)| o.kind == Kind::Brain).map(|(_, t)| *t).fold(0.0, f64::max);
        // Training does not take pain away, only the scream.
        let most = 0.85 + 0.55 * self.trained + 0.35 * self.ails.guts;
        match self.felt() {
            // A body breathes on for about a minute when the brain is whole.
            _ if !self.awake => if self.alive && brain < 0.3 && self.dark < 50.0 { Voice::Rattle } else { Voice::Silent },
            _ if throat => Voice::Gurgle,
            // No air, no scream.
            _ if self.stunned > 0.75 => Voice::Gasp,
            f if f > 0.3 && (self.oxygen < 0.6 || self.blood < 0.68 * self.full) => Voice::Whimper,
            // Half the air is half a scream at best.
            _ if self.ails.breath < 0.6 => Voice::Wheeze,
            _ if lung > 0.3 => Voice::Cough,
            f if f > 1.3 + 0.35 * self.trained => Voice::Shriek,
            f if f > most => Voice::Scream,
            f if f > 0.85 => if self.ails.guts > 0.3 { Voice::Moan } else { Voice::Strain },
            f if f > 0.4 => Voice::Moan,
            f if f > 0.12 => Voice::Grunt,
            _ => Voice::Calm,
        }
    }

    /// The wound that loses the most blood to the outside and can be pressed shut.
    pub fn worst(&self) -> Option<usize> {
        let lost = |b: &Bleed| b.flow * (1.0 - b.inside) * (1.0 - b.dressed);
        (0..self.bleeds.len()).filter(|&i| lost(&self.bleeds[i]) > 0.012).max_by(|&i, &j| lost(&self.bleeds[i]).total_cmp(&lost(&self.bleeds[j])))
    }

    /// First aid: everything on that part is bound up. A strap stops an arm or leg
    /// almost completely, a bandage on the trunk helps less, and nothing outside
    /// helps against bleeding inside or broken bones. `care`: 1 is somebody who
    /// learned it, others get only so far with one try.
    pub fn dress(&mut self, plan: &Plan, bleed: usize, care: f64) {
        let part = self.bleeds[bleed].part;
        let hold = match plan.parts[part].job { Job::Arm(_) | Job::Leg(_) => 0.95, Job::Trunk => 0.6, Job::Head => 0.5 };
        // Only what is outside counts for a strap: all of a limb lies outside it.
        for b in self.bleeds.iter_mut().filter(|b| b.part == part) {
            b.dressed = b.dressed.max(b.dressed + (hold - b.dressed) * care);
            if matches!(plan.parts[part].job, Job::Arm(_) | Job::Leg(_)) {
                b.inside = b.inside.min(0.05 + 0.3 * (1.0 - care));
            }
        }
    }

    /// Litres per minute that run out now, outside and inside.
    pub fn losing(&self, plan: &Plan) -> (f64, f64) {
        let p = self.pressure(plan);
        self.bleeds.iter().fold((0.0, 0.0), |s, b| (s.0 + b.flow * (1.0 - b.inside) * (1.0 - b.dressed.max(b.pressed)) * p, s.1 + b.flow * b.inside * p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan() -> Plan {
        Plan::load(include_str!("../../../content/body.txt")).unwrap()
    }

    /// A bullet from front to back through a part, beside or above its middle.
    fn shot(p: &Plan, part: &str, x: f64, y: f64, energy: f64) -> Path {
        Path { part: p.part(part).unwrap(), from: v3(x, y, -0.12), to: v3(x, y, 0.12), radius: 0.005, energy, through: true }
    }

    fn seconds_awake(p: &Plan, v: &mut Vitals) -> f64 {
        let mut t = 0.0;
        while v.awake && t < 3600.0 {
            v.live(p, 0.05);
            t += 0.05;
        }
        t
    }

    /// Shot through the heart, somebody can fight on for five to twenty seconds.
    #[test]
    fn a_shot_heart_leaves_seconds() {
        let p = plan();
        let mut v = Vitals::new(&p);
        v.hit(&p, &shot(&p, "chest", -0.02, 1.30, 1500.0));
        assert!(v.awake && v.arms == [1.0, 1.0]);
        let t = seconds_awake(&p, &mut v);
        assert!((5.0..20.0).contains(&t), "{t}");
    }

    /// A hit in the brain drops somebody at once; a graze of the arm does not
    /// make anybody faint.
    #[test]
    fn brain_and_graze() {
        let p = plan();
        let mut v = Vitals::new(&p);
        v.hit(&p, &shot(&p, "head", 0.0, 1.69, 900.0));
        assert!(!v.awake && !v.alive);
        let mut v = Vitals::new(&p);
        v.hit(&p, &Path { energy: 60.0, ..shot(&p, "right upper arm", 0.255, 1.3, 60.0) });
        assert!(seconds_awake(&p, &mut v) >= 3600.0 && v.arms[1] > 0.9, "{:?}", v.arms);
    }

    /// A torn leg artery kills in minutes; a strap around the leg in time saves.
    #[test]
    fn a_strap_saves_a_leg_wound() {
        let p = plan();
        let artery = p.organs.iter().find(|o| o.name == "right femoral artery").unwrap();
        let hit = Path { part: artery.part, from: artery.a + v3(0.0, -0.1, -0.1), to: artery.a + v3(0.0, -0.1, 0.1), radius: 0.006, energy: 600.0, through: true };
        let mut v = Vitals::new(&p);
        v.hit(&p, &hit);
        let alone = seconds_awake(&p, &mut v);
        assert!((60.0..420.0).contains(&alone), "{alone}");
        let mut v = Vitals::new(&p);
        v.hit(&p, &hit);
        for _ in 0..400 {
            v.live(&p, 0.05);
        }
        v.dress(&p, v.worst().unwrap(), 1.0);
        let helped = seconds_awake(&p, &mut v);
        assert!(helped > 3.0 * alone, "{helped} {alone}");
    }

    /// Who faints from a shot heart lies still at first, then jerks for some seconds
    /// and is quiet again. A brain that is hit convulses at once, and one that is
    /// gone does not.
    #[test]
    fn dying_brains_convulse() {
        let p = plan();
        let mut v = Vitals::new(&p);
        v.hit(&p, &shot(&p, "chest", -0.02, 1.30, 1500.0));
        seconds_awake(&p, &mut v);
        let (mut first, mut last, mut t) = (f64::MAX, 0.0, 0.0f64);
        while t < 60.0 {
            if v.spasm(3).is_some() {
                (first, last) = (t.min(first), t);
            }
            v.live(&p, 0.05);
            t += 0.05;
        }
        assert!((2.0..6.5).contains(&first) && (10.0..22.0).contains(&last), "{first} {last}");
        let mut v = Vitals::new(&p);
        (v.torn[p.organs.iter().position(|o| o.kind == Kind::Brain).unwrap()], v.luck) = (0.4, 0.05);
        v.storm(0.5, 0.75);
        v.live(&p, 0.3);
        assert!(v.spasm(0).is_some_and(|s| s.stiff == 1.0));
        v.fit = None;
        v.storm(1.0, 0.75);
        v.live(&p, 0.3);
        assert!(v.spasm(0).is_none());
    }

    /// With a third of the blood gone somebody is weak and slow, but awake.
    #[test]
    fn blood_loss_makes_weak_before_it_makes_faint() {
        let p = plan();
        let mut v = Vitals::new(&p);
        v.blood = 0.67 * v.full;
        v.live(&p, 0.05);
        assert!(v.awake && v.can_stand() && v.pace() < 0.75 && v.slowness() > 1.5 && v.shaking() > 2.0, "{} {}", v.pace(), v.slowness());
    }

    /// First aid does nothing against a torn liver, and does not mend bones.
    #[test]
    fn a_bandage_does_not_help_inside() {
        let p = plan();
        let go = |help: bool| {
            let mut v = Vitals::new(&p);
            v.hit(&p, &shot(&p, "belly", 0.07, 1.14, 1800.0));
            if help {
                v.dress(&p, v.worst().unwrap(), 1.0);
            }
            seconds_awake(&p, &mut v)
        };
        let (alone, helped) = (go(false), go(true));
        assert!(alone < 1500.0 && helped < alone * 1.5, "{alone} {helped}");
        let mut v = Vitals::new(&p);
        v.hit(&p, &Path { part: p.part("left thigh").unwrap(), from: v3(-0.09, 0.7, -0.1), to: v3(-0.09, 0.7, 0.1), radius: 0.006, energy: 900.0, through: true });
        assert!(!v.can_stand());
        for i in 0..v.bleeds.len() {
            v.dress(&p, i, 1.0);
        }
        assert!(!v.can_stand() && v.awake);
    }

    /// A torn nerve gives agony: screaming, and reactions that are much slower.
    #[test]
    fn nerves_make_people_scream() {
        let p = plan();
        let n = p.organs.iter().find(|o| o.name == "left arm nerve").unwrap();
        let mut v = Vitals::new(&p);
        v.hit(&p, &Path { part: n.part, from: n.a + v3(0.0, -0.1, -0.1), to: n.a + v3(0.0, -0.1, 0.1), radius: 0.006, energy: 300.0, through: true });
        assert!(matches!(v.voice(&p), Voice::Scream | Voice::Shriek) && v.slowness() > 1.8 && v.arms[0] < 0.1 && v.arms[1] == 1.0, "{:?} {}", v.voice(&p), v.slowness());
    }

    /// A crumb of lead only nicks the artery that a bullet tears through.
    #[test]
    fn crumbs_are_no_bullets() {
        let p = plan();
        let artery = p.organs.iter().find(|o| o.name == "belly artery").or_else(|| p.organs.iter().find(|o| o.flow > 5.0 && o.kind == Kind::Vessel)).unwrap();
        let losing = |radius: f64, energy: f64| {
            let mut v = Vitals::new(&p);
            let middle = (artery.a + artery.b) * 0.5;
            v.hit(&p, &Path { part: artery.part, from: middle + v3(0.0, 0.0, -0.1), to: middle + v3(0.0, 0.0, 0.1), radius, energy, through: false });
            v.bleeds.iter().filter(|b| b.artery).map(|b| b.flow).sum::<f64>()
        };
        let (crumb, bullet) = (losing(0.0016, 3.0), losing(0.005, 900.0));
        assert!(crumb < 0.1 * bullet && bullet > 1.0, "{crumb} {bullet}");
    }

    /// A fall from standing height hurts and breaks nothing. From the second floor
    /// it breaks a leg, and a brick on the head knocks somebody out for seconds.
    #[test]
    fn blows_break_bones_without_holes() {
        let p = plan();
        let drop = |high: f64, part: &str, mass: f64| {
            let mut v = Vitals::new(&p);
            v.bump(&p, p.part(part).unwrap(), mass * 9.81 * high);
            v
        };
        let (trip, fall, brick) = (drop(0.9, "left shin", 12.0), drop(5.0, "left shin", 12.0), drop(3.0, "head", 4.0));
        assert!(trip.legs[0] == 1.0 && trip.pain > 0.0 && !fall.can_stand() && fall.awake, "{} {}", trip.legs[0], fall.legs[0]);
        assert!(brick.stunned > 2.0 && brick.alive, "{}", brick.stunned);
    }

    /// A grenade at three metres leaves ringing ears and whole lungs; right beside
    /// it eardrums and lungs tear. A broken jaw takes the words away.
    #[test]
    fn blasts_hurt_ears_before_lungs() {
        let p = plan();
        let near = |far: f64| {
            let mut v = Vitals::new(&p);
            v.blast(&p, crate::blast::pressure(0.11, far));
            v
        };
        let (far, close) = (near(3.0), near(0.4));
        assert!(far.ringing > 3.0 && far.hearing == 1.0 && far.torn.iter().all(|t| *t == 0.0), "{far:?}");
        assert!(close.hearing < 0.5 && close.torn.iter().any(|t| *t > 0.5));
        let mut v = Vitals::new(&p);
        let i = p.organs.iter().position(|o| o.name == "jaw").unwrap();
        v.torn[i] = 1.0;
        assert!(v.speech(&p) < 0.2 && v.awake);
    }

    /// A rifle bullet that opens tears a hole as wide as a fist, a smooth one of the same energy
    /// less than half of that, and a pistol bullet that opens about two fingers.
    #[test]
    fn open_bullets_tear_flesh_away() {
        let (soft, hard, pistol) = (torn_away(1900.0, 0.22, 1.0), torn_away(1900.0, 0.22, 0.1), torn_away(450.0, 0.25, 1.0));
        assert!((0.021..0.033).contains(&soft) && hard < 0.5 * soft && (0.008..0.015).contains(&pistol), "{soft} {hard} {pistol}");
    }
}
