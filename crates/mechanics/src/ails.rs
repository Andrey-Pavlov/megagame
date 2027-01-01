//! How wounds show from outside. `vitals` says what is torn; this says what
//! anybody would see and hear: somebody bent over a belly wound, short of breath,
//! pale, reeling, no longer making sense. Nothing here is a script for a wound, and
//! nothing says who is a soldier: any living body in any game can use it.
//!
//! Pulse, breath and state of mind against lost blood follow the four classes of
//! blood loss that hospitals teach (under 15%, to 30%, to 40%, and more).

use crate::vitals::{Job, Kind, Plan, Vitals};

#[derive(Clone, Copy, Debug)]
pub struct Ails {
    /// Torn bowels, liver, kidneys: 0 none, 1 destroyed.
    pub guts: f64,
    /// Air that gets in, 1 is two whole lungs.
    pub breath: f64,
    /// An open throat: windpipe or a big neck vessel.
    pub throat: f64,
    /// The spine is cut below the neck: nothing is felt or moved from there on.
    pub back: bool,
    /// How clear the head is: 1 awake and quick, 0 about to faint.
    pub clear: f64,
    /// Skin without blood.
    pub pale: f64,
    /// Beats and breaths a minute.
    pub pulse: f64,
    pub breaths: f64,
    /// How much somebody reels on their feet.
    pub reels: f64,
}

impl Default for Ails {
    fn default() -> Self {
        Ails { guts: 0.0, breath: 1.0, throat: 0.0, back: false, clear: 1.0, pale: 0.0, pulse: 75.0, breaths: 15.0, reels: 0.0 }
    }
}

impl Ails {
    pub fn of(v: &Vitals, plan: &Plan) -> Ails {
        let torn = |want: &dyn Fn(Kind, Job) -> bool| plan.organs.iter().zip(&v.torn).filter(|(o, _)| want(o.kind, plan.parts[o.part].job)).map(|(_, t)| *t).fold(0.0, f64::max);
        let lost = 1.0 - v.blood / v.full;
        let breath = v.breath(plan);
        let clear = ((0.44 - lost) / 0.2).clamp(0.0, 1.0).min(v.oxygen) * (1.0 - 0.3 * v.dizzy.min(1.5));
        let beats = if v.alive { (75.0 + 30.0 * v.adrenaline + 15.0 * v.felt() + 160.0 * lost + 25.0 * (1.0 - breath)).min(185.0) } else { 0.0 };
        Ails {
            guts: torn(&|k, j| k == Kind::Gut && j == Job::Trunk),
            breath,
            throat: torn(&|k, j| k == Kind::Windpipe || k == Kind::Vessel && j == Job::Head),
            back: torn(&|k, j| k == Kind::Cord && j != Job::Head) > 0.5,
            clear,
            pale: (lost / 0.36).max(1.0 - v.oxygen).clamp(0.0, 1.0),
            pulse: beats,
            breaths: if v.alive { (14.0 + 6.0 * v.adrenaline + 50.0 * lost + 30.0 * (1.0 - breath)).min(45.0) } else { 0.0 },
            reels: (0.55 * v.dizzy).max(1.0 - clear).min(1.0),
        }
    }

    /// Share of the pace that is left with such a body: nobody runs upright with an
    /// open belly, with one lung, or with the world turning around them.
    pub fn slows(&self) -> f64 {
        (1.0 - 0.5 * self.guts) * (0.45 + 0.55 * self.breath) * (1.0 - 0.35 * self.reels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{space::v3, vitals::{Path, Voice}};

    fn plan() -> Plan {
        Plan::load(include_str!("../../../content/body.txt")).unwrap()
    }

    fn shot(p: &Plan, part: &str, x: f64, y: f64, energy: f64) -> Path {
        Path { part: p.part(part).unwrap(), from: v3(x, y, -0.12), to: v3(x, y, 0.12), radius: 0.005, energy, through: true }
    }

    /// Who loses blood gets a faster pulse, quick breath and a pale face first, is
    /// confused after a third, and has no clear thought left after four tenths.
    #[test]
    fn blood_loss_shows() {
        let p = plan();
        let at = |lost: f64| {
            let mut v = Vitals::new(&p);
            v.blood = v.full * (1.0 - lost);
            Ails::of(&v, &p)
        };
        let (a, b, c, d) = (at(0.1), at(0.25), at(0.35), at(0.45));
        assert!(a.pulse < 100.0 && a.clear > 0.99 && a.breaths < 20.0, "{a:?}");
        assert!((100.0..122.0).contains(&b.pulse) && b.clear > 0.8 && (20.0..30.0).contains(&b.breaths), "{b:?}");
        assert!((120.0..141.0).contains(&c.pulse) && (0.2..0.7).contains(&c.clear) && c.breaths > 29.0 && c.pale > 0.9, "{c:?}");
        assert!(d.pulse > 140.0 && d.clear < 0.05, "{d:?}");
    }

    /// The same bullet does something else in every part of the body: a belly wound
    /// bends and slows, a lung takes breath and voice, the spine takes the legs and
    /// their pain, a thigh gives way at once.
    #[test]
    fn every_part_suffers_its_own_way() {
        let p = plan();
        let hurt = |part: &str, x: f64, y: f64, trained: f64| {
            let mut v = Vitals::new(&p);
            (v.trained, v.luck) = (trained, 0.3);
            v.hit(&p, &shot(&p, part, x, y, 1200.0));
            v
        };
        let after = |mut v: Vitals, s: usize| {
            for _ in 0..s * 20 {
                v.live(&p, 0.05);
            }
            v
        };
        let belly = after(hurt("belly", 0.03, 1.0, 0.5), 20);
        assert!(belly.ails.guts > 0.3 && belly.pace() < 0.75 && belly.can_stand(), "{:?} {}", belly.ails, belly.pace());
        let lung = after(hurt("chest", 0.085, 1.33, 0.5), 90);
        assert!(lung.ails.breath < 0.85 && matches!(lung.voice(&p), Voice::Wheeze | Voice::Cough | Voice::Whimper), "{:?} {:?}", lung.ails, lung.voice(&p));
        let back = hurt("belly", 0.0, 1.1, 0.5);
        assert!(back.ails.back && back.legs == [0.0; 2] && back.arms == [1.0; 2], "{:?}", back.ails);
        // Past the bone: the leg works again after a second.
        let leg = hurt("left thigh", -0.135, 0.7, 0.5);
        assert!(leg.carry()[0] < 0.3 && leg.legs[0] > 0.8, "{:?} {:?}", leg.carry(), leg.legs);
        assert!(after(leg, 1).carry()[0] > 0.8);
    }

    /// A broken arm makes an untrained person scream, while a trained one in the same
    /// pain keeps the teeth together. Nobody stays silent when a nerve is torn too.
    #[test]
    fn training_holds_back_the_scream() {
        let p = plan();
        let broken = |trained: f64, nerve: bool| {
            let mut v = Vitals::new(&p);
            v.trained = trained;
            v.hit(&p, &shot(&p, "left upper arm", -0.215, 1.25, 1000.0));
            v.agony = if nerve { 1.5 } else { 0.5 };
            (v.adrenaline, v.stunned) = (0.5, 0.0);
            v.voice(&p)
        };
        assert_eq!((broken(0.0, false), broken(1.0, false)), (Voice::Scream, Voice::Strain));
        assert!(matches!(broken(1.0, true), Voice::Scream | Voice::Shriek));
    }

    /// Some flesh wounds are noticed only after a while: first hardly any pain, then
    /// all of it at once.
    #[test]
    fn some_wounds_are_noticed_late() {
        let p = plan();
        let mut late = 0;
        for i in 0..40 {
            let mut v = Vitals::new(&p);
            v.luck = (i as f64 + 0.5) / 40.0;
            v.hit(&p, &shot(&p, "left thigh", -0.135, 0.7, 500.0));
            if v.numb <= 0.0 {
                continue;
            }
            late += 1;
            let (before, mut t) = (v.felt(), 0.0);
            while !v.noticed && t < 60.0 {
                v.live(&p, 0.05);
                t += 0.05;
            }
            assert!(before < 0.2 && v.noticed && v.felt() > before && (2.0..30.0).contains(&t), "{before} {t}");
        }
        assert!((8..28).contains(&late), "{late}");
    }
}
