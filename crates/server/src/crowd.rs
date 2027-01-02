//! The people of a battle as lines of text and packed numbers.

use mechanics::{space::{V3, ZERO}, vitals::Voice};
use std::fmt::Write;
use street::{folk::Shout, kit::Busy, sense::Threat, World};

fn packed(name: &str, numbers: &[f32], out: &mut String) {
    let bytes: Vec<u8> = numbers.iter().flat_map(|v| v.to_le_bytes()).collect();
    let _ = write!(out, "{name} ");
    if bytes.is_empty() {
        out.push('-');
    }
    crate::pack::base64(&bytes, out);
    out.push('\n');
}

fn push(list: &mut Vec<f32>, p: V3) {
    list.extend(p.array().map(|v| v as f32));
}

/// What the screen knows about the people so far.
#[derive(Default)]
pub struct Crowd {
    /// Per person and part: the loose body that is that part.
    pub limbs: Vec<Vec<usize>>,
    is: Vec<bool>,
    wounds: Vec<Vec<(f32, bool)>>,
    voices: Vec<(Voice, i32)>,
    lines: [String; 4],
    dangers: bool,
    arc: bool,
}

impl Crowd {
    pub fn new(w: &World) -> Crowd {
        let body = |id: &street::scene::SolidId| w.scene.solids[id.0].body.unwrap_or(usize::MAX);
        let all = &w.folk.all;
        let limbs: Vec<Vec<usize>> = all.iter().map(|f| f.mains.iter().map(body).collect()).collect();
        let mut is = vec![false; w.loose.bodies.len()];
        limbs.iter().flatten().for_each(|&b| is[b] = true);
        Crowd {
            limbs,
            is,
            wounds: vec![vec![]; all.len()],
            voices: vec![(Voice::Calm, 100); all.len()],
            ..Default::default()
        }
    }

    pub fn is_limb(&self, body: usize) -> bool {
        self.is.get(body).copied().unwrap_or(false)
    }

    /// After a wound another piece may carry a part. Gives the bodies that carried
    /// one before.
    pub fn follow(&mut self, w: &World, out: &mut String) -> Vec<(usize, usize)> {
        let mut changed = vec![];
        for (who, (f, limbs)) in w.folk.all.iter().zip(&mut self.limbs).enumerate() {
            for (part, (id, old)) in f.mains.iter().zip(limbs).enumerate() {
                let Some(now) = w.scene.solids[id.0].body.filter(|b| b != old) else { continue };
                let _ = writeln!(out, "limb {now} {who} {part}");
                self.is.resize(self.is.len().max(now + 1), false);
                (self.is[*old], self.is[now]) = (false, true);
                changed.push((std::mem::replace(old, now), now));
            }
        }
        changed
    }

    pub fn describe(&self, w: &World, out: &mut String) {
        for (who, (f, limbs)) in w.folk.all.iter().zip(&self.limbs).enumerate() {
            let s = &f.stature;
            let _ = writeln!(out, "fighter {who} {} {} {} {:.4} {:.4} {:.4} {:.4}", f.side, w.folk.kinds[f.kind].name, limbs.len(), s.tall, s.stout, s.shoulders, s.head);
            for (part, body) in limbs.iter().enumerate() {
                let _ = writeln!(out, "limb {body} {who} {part}");
            }
        }
    }

    pub fn report(&mut self, w: &mut World, focus: f64, out: &mut String) {
        if self.limbs.is_empty() {
            return;
        }
        let mut poses = Vec::with_capacity(self.limbs.len() * 88);
        let mut people = Vec::with_capacity(self.limbs.len() * 13);
        for (who, (f, limbs)) in w.folk.all.iter().zip(&self.limbs).enumerate() {
            for &b in limbs {
                // A point goes to: place + turn of where it was built.
                let b = &w.loose.bodies[b];
                push(&mut poses, b.at - b.turn.table().of(b.middle));
                poses.push(b.alive as u8 as f32);
                push(&mut poses, b.turn.v);
                poses.push(b.turn.w as f32);
            }
            let back = f.recoil.tool().2;
            let gun = if f.armed && !f.limp || f.cramp > 0 { f.gun as f32 } else { -1.0 };
            push(&mut people, if who == 0 && !f.limp { w.view().muzzle } else { f.shoulder + f.barrel * (w.guns[f.gun].reach - back - f.tuck.0) });
            people.push(gun);
            push(&mut people, f.barrel);
            people.push(if !f.vitals.alive { 2.0 } else if !f.vitals.awake { 1.0 } else { 0.0 });
            push(&mut people, f.body.feet);
            people.push(w.held(who).map_or(0.0, |a| ((a.warm - 150.0) / 250.0).clamp(0.0, 1.0)) as f32);
            people.push(f.vitals.ails.pale as f32);
        }
        packed("parts", &poses, out);
        packed("people", &people, out);
        self.wounds(w, out);
        self.voices(w, out);
        self.player(w, focus, out);
        let mut d = vec![];
        for x in &w.dangers {
            push(&mut d, x.at);
            d.extend([match x.what { Threat::Bullet(_) => 0.0, Threat::Aimed(_) => 1.0, Threat::Fuse(_) => 2.0 }, x.time as f32, x.miss as f32, x.joules as f32]);
            let way = match x.what {
                Threat::Bullet(b) => w.bullets[b.0].t.speed,
                Threat::Aimed(i) => w.folk.all[i].barrel,
                Threat::Fuse(_) => ZERO,
            };
            push(&mut d, way);
        }
        if !d.is_empty() || self.dangers {
            packed("danger", &d, out);
        }
        self.dangers = !d.is_empty();
        // The grenade in the player's hand.
        let toss = w.folk.all.first().and_then(|f| f.toss);
        if let Some(t) = toss {
            let state = if !t.held { 3 } else if !t.safe { 2 } else { 1 };
            let burned = w.fuses.iter().find(|f| f.body == t.body).map_or(0.0, |f| w.time.saturating_sub(f.lit) as f64 * 1e-6);
            // Only roughly: nobody has a clock for it, and `World::arc` stays a secret too.
            *out += &format!("arc {state} {}\n", burned.floor());
        } else if self.arc {
            *out += "arc 0 0\n";
        }
        self.arc = toss.is_some();
    }

    /// Where somebody bleeds, how much, and what is bound up.
    fn wounds(&mut self, w: &World, out: &mut String) {
        for (who, f) in w.folk.all.iter().enumerate() {
            for (i, b) in f.vitals.bleeds.iter().enumerate() {
                let now = (b.flow as f32, b.dressed > 0.0);
                let old = self.wounds[who].get(i);
                if old.is_some_and(|o| o.1 == now.1) {
                    continue;
                }
                let _ = writeln!(out, "wound {who} {i} {} {:.4} {:.4} {:.4} {:.3} {} {}", b.part, b.at.x, b.at.y, b.at.z, b.flow, b.artery as u8, now.1 as u8);
                if old.is_some() { self.wounds[who][i] = now } else { self.wounds[who].push(now) }
            }
        }
    }

    fn voices(&mut self, w: &mut World, out: &mut String) {
        let name = |v: Voice| match v {
            Voice::Calm => "calm",
            Voice::Grunt => "grunt",
            Voice::Moan => "moan",
            Voice::Strain => "strain",
            Voice::Wheeze => "wheeze",
            Voice::Sob => "sob",
            Voice::Scream => "scream",
            Voice::Gurgle => "gurgle",
            Voice::Shriek => "shriek",
            Voice::Cough => "cough",
            Voice::Gasp => "gasp",
            Voice::Whimper => "whimper",
            Voice::Rattle => "rattle",
            Voice::Silent => "silent",
        };
        for (who, f) in w.folk.all.iter().enumerate() {
            let now = (f.voice, (f.vitals.speech(&f.plan) * 10.0) as i32);
            if now != self.voices[who] {
                self.voices[who] = now;
                let _ = writeln!(out, "voice {who} {} {:.1}", name(now.0), now.1 as f64 * 0.1);
            }
        }
        for (who, s) in std::mem::take(&mut w.folk.shouts) {
            let what = match s {
                Shout::Contact => "contact",
                Shout::Flank => "flank",
                Shout::Grenade => "grenade",
                Shout::Throwing => "throwing",
                Shout::Reload => "reload",
                Shout::Covering => "covering",
                Shout::Pinned => "pinned",
                Shout::Advance => "advance",
                Shout::FallBack => "fall_back",
                Shout::Lost => "lost",
                Shout::Deaf => "deaf",
                Shout::Helping => "helping",
                Shout::Hit => "hit",
                Shout::ManDown => "man_down",
                Shout::Medic => "medic",
                Shout::Arm => "arm",
                Shout::Leg => "leg",
                Shout::Belly => "belly",
                Shout::Eyes => "eyes",
                Shout::Chest => "chest",
                Shout::Neck => "neck",
                Shout::Back => "back",
                Shout::Notice => "notice",
                Shout::Fine => "fine",
                Shout::Limb => "limb",
                Shout::Dying => "dying",
                Shout::Agony => "agony",
                Shout::Curse => "curse",
                Shout::Pray => "pray",
                Shout::Family => "family",
            };
            // Training reports a wound; without it there is only the scream.
            let f = &w.folk.all[who];
            let calm = f.vitals.felt() < 0.25 + 1.1 * f.skill.training && f.resolve.broken.is_none();
            let _ = writeln!(out, "shout {who} {what} {}", if calm { "calm" } else { "raw" });
        }
    }

    /// How the player is, and what is in the hands.
    fn player(&mut self, w: &World, focus: f64, out: &mut String) {
        let f = &w.folk.all[0];
        let v = &f.vitals;
        let (outside, inside) = v.losing(&f.plan);
        let state = if !v.alive { 2 } else { !v.awake as u8 };
        let me = format!("health {state} {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} {:.1} {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} {:.0}\n", v.blood / v.full, v.oxygen, v.felt(),
            v.sight, v.smeared, v.hearing, v.ringing, v.stunned, v.arms[0], v.arms[1], v.legs[0], v.legs[1], outside, inside,
            f.aids.map_or(-1.0, |a| a.0 as f64));
        let gear = w.held(0).map_or("gear - 0 0 0 0 0 0 0 0 -\n".into(), |a| {
            let busy = match f.busy { None if a.spent && a.rounds > 0 => "waiting".into(), None => "0".into(), Some((b, t)) => format!("{}{t:.1}", match b { Busy::Reload => "reloading:", Busy::Clear => "clearing:", Busy::Swap(_) => "changing:", Busy::Bolt => "bolt:", Busy::Load(_) => "reloading:" }) };
            let other = f.arms.iter().enumerate().find(|(i, _)| *i != f.held).map_or("-".into(), |(_, a)| w.guns[a.gun].name.replace(' ', "_"));
            format!("gear {} {} {} {} {:.0} {} {} {busy} {} {other}\n", w.guns[a.gun].name.replace(' ', "_"), a.rounds, w.guns[a.gun].magazine, a.spares, a.warm, a.jammed as u8, a.broken as u8, f.mind.grenades)
        });
        let left = |s: u8| w.folk.all.iter().filter(|f| f.side == s && f.vitals.awake).count();
        let near = w.lying_near(w.player.body.feet, 2.2).map_or("-".into(), |l| w.guns[w.folk.lying[l].arm.gun].name.replace(' ', "_"));
        let sides = format!("sides {} {} {near} {} {focus:.2}\n", left(0), left(1), w.sheltered());
        let a = &v.ails;
        let ails = format!("ails {:.1} {:.2} {:.1} {} {:.1} {:.1} {:.0} {}\n", a.guts, a.breath, a.throat, a.back as u8, a.clear, a.reels, a.pulse / 5.0, (v.numb > 0.0) as u8);
        for (old, new) in self.lines.iter_mut().zip([me, gear, sides, ails]) {
            if *old != new {
                *out += &new;
                *old = new;
            }
        }
    }
}
