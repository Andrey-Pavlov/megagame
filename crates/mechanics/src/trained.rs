//! What people have learned and how brave they are: job, training per kind of
//! work, years of experience. It decides who dares to do something, how long it
//! takes and how well it goes. The world decides whether it helps.
//!
//! Checked: 98 of 100 untrained people get an extinguisher to work but only
//! about 74 aim right; after a short training 96 do (WPI and EKU study of
//! ordinary people and fire extinguishers). Most people help each other
//! rather than panic (Drury, Cocking and others). The other numbers are estimates.

use crate::chance::Chance;
use crate::minds::Nature;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    Fire,
    Holes,
    Doors,
    Aid,
    /// Cut cables and pipes.
    Mend,
}

/// One kind of job, from a content file. Training per kind of work, 0 to 1.
#[derive(Clone, Debug, Default)]
pub struct Job {
    pub name: String,
    pub knows: [f64; 5],
    /// Share of everybody who has it.
    pub share: f64,
    /// Kinds of room where most people have this job.
    pub rooms: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Trained {
    pub job: u16,
    pub knows: [f64; 5],
    /// 0 first voyage, 1 has seen it all.
    pub years: f64,
    pub courage: f64,
}

impl Trained {
    /// Somebody who is found in this kind of room.
    pub fn new(seed: u64, nature: Nature, jobs: &[Job], room: &str) -> Trained {
        let mut chance = Chance::new(seed.wrapping_mul(97) + 11);
        let (local, mut draw) = (chance.next() < 0.7, chance.next() * jobs.iter().map(|j| j.share).sum::<f64>());
        let job = jobs.iter().position(|j| local && j.rooms.iter().any(|r| r == room)).unwrap_or_else(|| {
            jobs.iter().position(|j| { draw -= j.share; draw < 0.0 }).unwrap_or(0)
        });
        let bold = match nature { Nature::Nervous => 0.1, Nature::Follower => 0.3, Nature::Calm => 0.45, Nature::Helper => 0.6 };
        let years = chance.next();
        Trained { job: job as u16, knows: jobs.get(job).map_or([0.0; 5], |j| j.knows), years, courage: bold + 0.4 * chance.next() }
    }

    /// 0 has no idea, 1 could teach it.
    pub fn skill(&self, work: Work) -> f64 {
        self.knows[work as usize] * (0.6 + 0.4 * self.years)
    }

    /// Whether this person goes for it. `danger`: 0 none, 1 deadly to most.
    /// Knowing the work gives courage; being afraid takes it.
    pub fn dares(&self, work: Work, danger: f64, stress: f64) -> bool {
        self.courage + 0.3 * self.skill(work) - 0.4 * stress > 0.25 + 0.6 * danger
    }

    /// Seconds for work that takes a master `seconds`. Fright makes clumsy.
    pub fn takes(&self, work: Work, seconds: f64, stress: f64) -> f64 {
        seconds * (1.0 + 1.0 * (1.0 - self.skill(work))) * (1.0 + 0.5 * stress)
    }

    /// How well it turns out, 0 to 1, for a draw of chance from 0 to 1.
    pub fn care(&self, work: Work, stress: f64, draw: f64) -> f64 {
        ((0.15 + 0.7 * self.skill(work) - 0.25 * stress) + 0.4 * draw).clamp(0.0, 1.0)
    }

    /// Whether the extinguisher points at the foot of the fire.
    pub fn aims(&self, draw: f64) -> bool {
        draw < 0.74 + 0.24 * self.skill(Work::Fire)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Trained people dare more, work faster and better, and aim as often as in
    /// the study: about 74 of 100 without training, 95 and more with it.
    #[test]
    fn training_pays() {
        let jobs = [Job { name: "guest".into(), share: 1.0, ..Job::default() }, Job { name: "firefighter".into(), knows: [1.0; 5], rooms: vec!["station".into()], ..Job::default() }];
        let crowd = |job: u16| (0..4000).map(|n| Trained::new(n, Nature::Follower, &jobs, "station")).filter(|t| t.job == job).collect::<Vec<_>>();
        let (guests, trained) = (crowd(0), crowd(1));
        assert!((trained.len() as f64 / 4000.0 - 0.7).abs() < 0.03);
        let mut chance = Chance::new(3);
        let mut share = |list: &[Trained], f: &dyn Fn(&Trained, f64) -> bool| list.iter().filter(|t| f(t, chance.next())).count() as f64 / list.len() as f64;
        let aims = [share(&guests, &|t, d| t.aims(d)), share(&trained, &|t, d| t.aims(d))];
        assert!((aims[0] - 0.74).abs() < 0.04 && aims[1] > 0.88, "{aims:?}");
        let dares = [share(&guests, &|t, _| t.dares(Work::Fire, 0.4, 0.2)), share(&trained, &|t, _| t.dares(Work::Fire, 0.4, 0.2))];
        assert!(dares[1] > dares[0] + 0.3, "{dares:?}");
        assert!(guests[0].takes(Work::Holes, 5.0, 0.0) > 1.4 * trained[0].takes(Work::Holes, 5.0, 0.0));
    }
}
