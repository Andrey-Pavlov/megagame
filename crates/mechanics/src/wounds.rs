//! Wounds in short, for games with many people: how fast somebody bleeds, what
//! else is hurt, what first aid does, and who pulls through afterwards. For one
//! body in full, with organs and limbs, there is `vitals`.
//!
//! Checked: with 30 to 40% of the blood gone people are confused, beyond 40%
//! they sink away (ATLS classes of shock). Of people without training 16 in 100
//! stop a bad bleeding correctly, after a course 88 in 100, and both need about
//! 45 seconds (randomised trial of bleeding control training, 2018 to 2019,
//! PMC6583882). How much a splinter tears, and what a sick bay still saves, are estimates.

use crate::chance::Chance;

/// Litres in a body, and shares of it after which somebody faints and dies.
pub const BLOOD: f64 = 5.0;
pub const FAINTS: f64 = 0.4;
const DIES: f64 = 0.5;
/// Litres per minute from the worst wound that somebody survives at first.
const WORST: f64 = 2.0;
/// A wound this bad takes somebody off their feet.
const LAMES: f64 = 0.5;
/// Seconds to stop a bleeding, and the share that still gets through a hand
/// pressed on it, a good dressing and a bad one.
pub const DRESSES: f64 = 45.0;
const PRESSED: f64 = 0.4;
const GOOD: f64 = 0.01;
const POOR: f64 = 0.6;
/// Being carried makes it bleed this many times faster.
const SHAKEN: f64 = 1.5;
/// Litres per minute that stop by themselves.
const CLOTS: f64 = 0.03;
/// Burns and torn lungs: worse than this kills without a bed, and worse than that with one too.
const NEEDS_BED: f64 = 0.5;
const HOPELESS: f64 = 0.9;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wound {
    /// Litres per minute, and litres gone.
    pub bleeding: f64,
    pub lost: f64,
    /// Burns and lungs, 0 to 1. Nothing outside a bed helps against it.
    pub harm: f64,
    /// Cannot walk any more, only crawl.
    pub lame: bool,
    /// Somebody has put on a dressing, and a bed in a sick bay has done the rest.
    pub dressed: bool,
    pub treated: bool,
    /// During this step: a hand pressed on it, or carried.
    pub pressed: bool,
    pub moved: bool,
}

impl Wound {
    /// A splinter or a fall. How bad: 0 a scratch, 1 just not deadly at once.
    pub fn tear(&mut self, bad: f64) {
        let bad = bad.clamp(0.0, 1.0);
        self.bleeding += WORST * bad * bad;
        self.lame |= bad > LAMES;
        (self.dressed, self.treated) = (false, false);
    }

    /// Burns, or lungs torn by a blast. Counts as the worst of it.
    pub fn harm(&mut self, much: f64) {
        if much > self.harm {
            self.harm = much.min(1.0);
            self.lame |= much > LAMES;
            self.treated = false;
        }
    }

    pub fn step(&mut self, seconds: f64) {
        let pressure = (1.0 - self.lost / BLOOD).max(0.0);
        if self.bleeding <= CLOTS {
            self.bleeding = 0.0;
        }
        let rate = self.bleeding * if self.pressed { PRESSED } else { 1.0 } * if self.moved { SHAKEN } else { 1.0 };
        self.lost += rate * pressure * seconds / 60.0;
        (self.pressed, self.moved) = (false, false);
    }

    pub fn any(&self) -> bool {
        self.bleeding > 0.0 || self.harm > 0.0 || self.lost > 0.0
    }

    pub fn fainted(&self) -> bool {
        self.lost > FAINTS * BLOOD
    }

    pub fn dead(&self) -> bool {
        self.lost > DIES * BLOOD
    }

    /// Bleeds so that it will not stop by itself. After a bad dressing somebody has to try again.
    pub fn open(&self) -> bool {
        self.bleeding > CLOTS
    }

    /// Belongs in a bed.
    pub fn serious(&self) -> bool {
        !self.treated && (self.bleeding > CLOTS || self.harm > NEEDS_BED || self.lost > 0.3 * BLOOD)
    }

    /// Puts on a dressing. Good or bad: see `dresses_well`.
    pub fn dress(&mut self, well: bool) {
        self.bleeding *= if well { GOOD } else { POOR };
        self.dressed = true;
    }

    /// Surgery, blood and rest.
    pub fn treat(&mut self) {
        self.bleeding = 0.0;
        self.treated = true;
    }

    /// Minutes until it is too late if nobody helps.
    pub fn minutes(&self) -> f64 {
        if self.bleeding <= CLOTS {
            return f64::INFINITY;
        }
        // The pressure sinks along with the blood.
        BLOOD / self.bleeding * ((BLOOD - self.lost).max(0.0) / (BLOOD * (1.0 - DIES))).ln().max(0.0)
    }
}

/// Whether first aid by somebody with this training, 0 to 1, works, for a draw from 0 to 1.
pub fn dresses_well(skill: f64, draw: f64) -> bool {
    draw < 0.16 + 0.72 * skill
}

/// Seconds to bring somebody to a bed, and that somebody keeps that bed.
const BRINGS: f64 = 90.0;
const KEEPS: f64 = 1200.0;
/// How long it goes on afterwards, in seconds, and the length of one look.
const AFTER: f64 = 3600.0;
const LOOK: f64 = 5.0;

/// Seconds until the others hear of somebody who bleeds out of their sight.
const HEARS: f64 = 60.0;

/// The hour after the danger is over: everybody who can still stand helps, the
/// worst bleeding first, and medics bring people to the beds. Whoever is not there yet has to
/// hear of it and walk. Wounds and helpers (training, 0 to 1) come with the place where they are;
/// `far`: seconds from a place to one of the wounded. Who of the wounded lives?
pub fn afterwards(wounds: &[(Wound, usize)], helpers: &[(f64, usize)], beds: usize, far: &dyn Fn(usize, usize) -> f64) -> Vec<bool> {
    let places: Vec<usize> = wounds.iter().map(|w| w.1).collect();
    let wounds: Vec<Wound> = wounds.iter().map(|w| w.0).collect();
    let mut list = wounds.to_vec();
    let mut chance = Chance::new(wounds.len() as u64 * 31 + 7);
    let mut stands: Vec<usize> = vec![];
    let mut sorted = helpers.to_vec();
    // The best come first.
    sorted.sort_by(|a, b| b.0.total_cmp(&a.0));
    stands.extend(sorted.iter().map(|h| h.1));
    let mut helpers: Vec<(f64, f64, Option<(usize, bool)>)> = sorted.iter().map(|h| (h.0, 0.0, None)).collect();
    let mut free_at = vec![0.0; beds];
    let mut time = 0.0;
    while time < AFTER && list.iter().any(|w| !w.dead() && (w.open() || w.serious())) {
        for h in 0..helpers.len() {
            let (skill, until, task) = helpers[h];
            if let Some((n, to_bed)) = task {
                if time < until {
                    list[n].pressed = !to_bed && time >= until - DRESSES;
                    continue;
                }
                if to_bed {
                    list[n].treat();
                } else {
                    list[n].dress(dresses_well(skill, chance.next()));
                }
                helpers[h].2 = None;
                stands[h] = places[n];
            }
            let taken: Vec<usize> = helpers.iter().filter_map(|h| h.2.map(|t| t.0)).collect();
            // Nobody sets out for somebody who would be dead by then.
            let walk = |n: usize| if places[n] == stands[h] { 0.0 } else { far(stands[h], places[n]) };
            let waiting = |n: &usize| !list[*n].dead() && !taken.contains(n) && (places[*n] == stands[h] || time >= HEARS) && walk(*n) / 60.0 < list[*n].minutes().min(AFTER / 60.0);
            let worst = (0..list.len()).filter(waiting).filter(|n| list[*n].open()).min_by(|a, b| list[*a].minutes().total_cmp(&list[*b].minutes()));
            if let Some(n) = worst {
                helpers[h] = (skill, time + walk(n) + DRESSES, Some((n, false)));
            } else if let Some(b) = (0..beds).find(|b| free_at[*b] <= time) {
                let next = (0..list.len()).filter(waiting).filter(|n| list[*n].serious() && list[*n].harm < HOPELESS)
                    .min_by(|a, b| list[*a].minutes().total_cmp(&list[*b].minutes()).then(list[*b].harm.total_cmp(&list[*a].harm)));
                if let Some(n) = next {
                    helpers[h] = (skill, time + walk(n) + BRINGS, Some((n, true)));
                    free_at[b] = time + walk(n) + BRINGS + KEEPS;
                }
            }
        }
        list.iter_mut().filter(|w| !w.dead()).for_each(|w| w.step(LOOK));
        time += LOOK;
    }
    list.iter().map(|w| !w.dead() && (w.treated && w.harm < HOPELESS || w.harm <= NEEDS_BED && !w.open())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hurt(bad: f64) -> Wound {
        let mut w = Wound::default();
        w.tear(bad);
        w
    }

    fn minutes_alive(mut w: Wound, each: impl Fn(&mut Wound)) -> f64 {
        let mut t = 0.0;
        while !w.dead() && t < 3600.0 {
            each(&mut w);
            w.step(1.0);
            t += 1.0;
        }
        t / 60.0
    }

    /// The worst wound kills within minutes, a scratch never does, and the forecast agrees with what happens.
    #[test]
    fn bad_wounds_kill_within_minutes() {
        let worst = minutes_alive(hurt(1.0), |_| {});
        assert!(worst > 1.0 && worst < 4.0, "{worst}");
        assert!((hurt(1.0).minutes() - worst).abs() < 0.1);
        assert!(hurt(0.1).minutes().is_infinite());
        assert!(!hurt(0.3).lame && hurt(0.8).lame);
    }

    /// A hand on the wound buys time, being carried costs time.
    #[test]
    fn pressing_helps_and_moving_hurts() {
        let rest = minutes_alive(hurt(0.8), |_| {});
        assert!(minutes_alive(hurt(0.8), |w| w.pressed = true) > 2.0 * rest);
        assert!(minutes_alive(hurt(0.8), |w| w.moved = true) < 0.8 * rest);
    }

    /// Somebody faints before dying, and a dressing in time prevents both.
    #[test]
    fn a_dressing_in_time_saves() {
        let mut w = hurt(1.0);
        while !w.fainted() {
            w.step(1.0);
        }
        assert!(!w.dead());
        let mut w = hurt(0.8);
        w.step(30.0);
        w.dress(true);
        assert!(minutes_alive(w, |_| {}) >= 60.0);
    }

    /// As in the trial: 16 of 100 without training do it right, 88 of 100 with it.
    #[test]
    fn training_stops_the_bleeding() {
        let mut chance = Chance::new(5);
        let mut share = |skill| (0..4000).filter(|_| dresses_well(skill, chance.next())).count() as f64 / 4000.0;
        assert!((share(0.0) - 0.16).abs() < 0.02);
        assert!((share(1.0) - 0.88).abs() < 0.02);
    }

    /// In the hour afterwards medics save more than others, and without beds the badly burnt die.
    #[test]
    fn medics_and_beds_save_people() {
        let mut list: Vec<Wound> = (0..12).map(|n| hurt(0.55 + 0.04 * n as f64)).collect();
        for n in 0..4 {
            let mut w = Wound::default();
            w.harm(0.6 + 0.05 * n as f64);
            list.push(w);
        }
        let list: Vec<(Wound, usize)> = list.into_iter().map(|w| (w, 0)).collect();
        let saved = |helpers: &[f64], beds| afterwards(&list, &helpers.iter().map(|h| (*h, 0)).collect::<Vec<_>>(), beds, &|_, _| 0.0).iter().filter(|l| **l).count();
        let (nobody, guests, medics, no_beds) = (saved(&[], 8), saved(&[0.1; 3], 0), saved(&[1.0; 3], 8), saved(&[1.0; 3], 0));
        assert!(nobody < guests && guests < no_beds && no_beds < medics, "{nobody} {guests} {no_beds} {medics}");
        assert_eq!(saved(&[1.0; 3], 8), medics);
    }

    /// A medic who is there already saves somebody whom the same medic cannot save from far away.
    #[test]
    fn who_is_near_saves_more() {
        let list: Vec<(Wound, usize)> = (0..3).map(|_| (hurt(0.9), 0)).collect();
        let saved = |place| afterwards(&list, &[(1.0, place); 3], 8, &|_, _| 90.0).iter().filter(|l| **l).count();
        assert!(saved(0) > saved(1), "{} and {}", saved(0), saved(1));
    }
}
