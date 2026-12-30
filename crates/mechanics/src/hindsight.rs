//! What would have happened if: keeps a copy of a game at every decision and
//! plays it again from there with other choices. Because the same start and the
//! same orders always give the same result, this is no guess: it is what would
//! really have happened. Works for any game whose state can be copied.

use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};

/// A game that can be copied and played on without a screen.
pub trait Replay: Clone + Send + Sync + 'static {
    type Order: Clone + PartialEq + Send + Sync + 'static;
    type Outcome: Send + 'static;
    /// Number of the step that comes next.
    fn now(&self) -> u64;
    fn obey(&mut self, order: &Self::Order);
    /// One step. False when the game is over.
    fn step(&mut self) -> bool;
    fn outcome(&self) -> Self::Outcome;
}

/// One decision: how it was just before, what was ordered (perhaps nothing),
/// and what else could have been ordered.
#[derive(Clone)]
pub struct Moment<G: Replay> {
    pub at: u64,
    pub before: Arc<G>,
    pub given: Vec<(u64, G::Order)>,
    pub instead: Vec<Vec<G::Order>>,
    /// Number of the question that it answers, if the game asked one.
    pub question: Option<u32>,
}

/// All decisions of one game, in the order in which they came up.
#[derive(Clone)]
pub struct Log<G: Replay> {
    pub moments: Vec<Moment<G>>,
    /// Orders within this many steps are one decision.
    pub together: u64,
    /// Copies cost memory: no more decisions than this are kept apart, and twice
    /// as many questions.
    pub most: usize,
}

impl<G: Replay> Log<G> {
    pub fn new(together: u64, most: usize) -> Log<G> {
        Log { moments: vec![], together, most }
    }

    /// The player is asked something. Saying nothing counts as an answer.
    pub fn asked(&mut self, game: &G, question: u32, answers: Vec<Vec<G::Order>>) {
        if self.moments.len() < 2 * self.most {
            self.moments.push(Moment { at: game.now(), before: Arc::new(game.clone()), given: vec![], instead: answers, question: Some(question) });
        }
    }

    /// Call just before an order is carried out. `instead` is only worked out
    /// for the first order of a decision.
    pub fn ordered(&mut self, game: &G, order: G::Order, question: Option<u32>, instead: impl FnOnce() -> Vec<Vec<G::Order>>) {
        let now = game.now();
        if let Some(m) = question.and_then(|q| self.moments.iter_mut().find(|m| m.question == Some(q))) {
            m.given.push((now, order));
            return;
        }
        let full = self.moments.iter().filter(|m| m.question.is_none()).count() >= self.most;
        if let Some(m) = self.moments.iter_mut().rev().find(|m| m.question.is_none()) {
            if full || now <= m.at + self.together {
                m.given.push((now, order));
                return;
            }
        }
        self.moments.push(Moment { at: now, before: Arc::new(game.clone()), given: vec![(now, order)], instead: instead(), question: None });
    }

    /// Everything that was ordered outside decision `n`, after it came up.
    fn others(&self, n: usize) -> Vec<(u64, G::Order)> {
        let from = self.moments[n].at;
        self.moments.iter().enumerate().filter(|(k, _)| *k != n).flat_map(|(_, m)| &m.given).filter(|o| o.0 >= from).cloned().collect()
    }

    /// Plays decision `n` again with other orders, and all other decisions as they were.
    pub fn again(&self, n: usize, orders: &[G::Order]) -> Job<G> {
        let m = &self.moments[n];
        // At the same step what is tried comes first.
        let mut list: Vec<(u64, G::Order)> = orders.iter().map(|o| (m.at, o.clone())).collect();
        list.extend(self.others(n));
        list.sort_by_key(|o| o.0);
        Job { moment: n, choice: 0, before: m.before.clone(), orders: list }
    }

    /// Every decision with every other choice; choice 0 is to do nothing.
    /// Doing nothing comes first for all, because it tells the most.
    pub fn jobs(&self) -> Vec<Job<G>> {
        let mut jobs = vec![];
        for (n, m) in self.moments.iter().enumerate().filter(|(_, m)| !m.given.is_empty()) {
            debug_assert_eq!(m.at, m.before.now());
            jobs.push(self.again(n, &[]));
        }
        let most = self.moments.iter().map(|m| m.instead.len()).max().unwrap_or(0);
        for k in 0..most {
            for (n, m) in self.moments.iter().enumerate() {
                let Some(choice) = m.instead.get(k) else { continue };
                jobs.push(Job { choice: k + 1, ..self.again(n, choice) });
            }
        }
        jobs
    }
}

/// One game that is played again.
pub struct Job<G: Replay> {
    pub moment: usize,
    pub choice: usize,
    before: Arc<G>,
    orders: Vec<(u64, G::Order)>,
}

impl<G: Replay> Job<G> {
    pub fn play(self) -> G::Outcome {
        let mut game = G::clone(&self.before);
        drop(self.before);
        let mut next = 0;
        loop {
            while let Some((_, o)) = self.orders.get(next).filter(|o| o.0 <= game.now()) {
                game.obey(o);
                next += 1;
            }
            if !game.step() {
                return game.outcome();
            }
        }
    }
}

/// Plays them all on some processor cores. The answers (decision, choice,
/// outcome) come in as they are ready. Whoever drops the receiver stops it.
pub fn study<G: Replay>(jobs: Vec<Job<G>>, cores: usize) -> Receiver<(usize, usize, G::Outcome)> {
    let (send, receive) = channel();
    let jobs = Arc::new(Mutex::new(jobs.into_iter()));
    for _ in 0..cores.max(1) {
        let (jobs, send) = (jobs.clone(), send.clone());
        std::thread::spawn(move || loop {
            let Some(job) = jobs.lock().ok().and_then(|mut j| j.next()) else { return };
            let (moment, choice) = (job.moment, job.choice);
            if send.send((moment, choice, job.play())).is_err() {
                return;
            }
        });
    }
    receive
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tank that leaks one litre per step until the tap (order true) is shut.
    #[derive(Clone)]
    struct Tank {
        step: u64,
        shut: bool,
        left: i32,
    }

    impl Replay for Tank {
        type Order = bool;
        type Outcome = i32;
        fn now(&self) -> u64 {
            self.step
        }
        fn obey(&mut self, order: &bool) {
            self.shut = *order;
        }
        fn step(&mut self) -> bool {
            self.left -= !self.shut as i32;
            self.step += 1;
            self.step < 100
        }
        fn outcome(&self) -> i32 {
            self.left
        }
    }

    /// Shutting a leaking tap at step 60 keeps 40 litres more than doing nothing,
    /// and shutting it when the question came at step 20 would have kept 80;
    /// playing the player's own choice again gives exactly the real result.
    #[test]
    fn other_choices_are_played_again() {
        let mut log = Log::new(5, 8);
        let mut t = Tank { step: 0, shut: false, left: 100 };
        loop {
            if t.step == 20 {
                log.asked(&t, 7, vec![vec![true]]);
            }
            if t.step == 60 {
                log.ordered(&t, true, Some(7), Vec::new);
                t.obey(&true);
            }
            if !t.step() {
                break;
            }
        }
        assert_eq!(t.outcome(), 40);
        let mut all: Vec<(usize, usize, i32)> = study(log.jobs(), 2).iter().collect();
        all.sort();
        assert_eq!(all, [(0, 0, 0), (0, 1, 80)]);
        let mut same = log.again(0, &[]);
        same.orders = log.moments[0].given.clone();
        assert_eq!(same.play(), 40);
    }

    /// Orders close together are one decision, later ones another.
    #[test]
    fn quick_orders_are_one_decision() {
        let mut log = Log::new(5, 2);
        for step in [1, 4, 30, 80] {
            log.ordered(&Tank { step, shut: false, left: 0 }, true, None, || vec![vec![false]]);
        }
        assert_eq!(log.moments.iter().map(|m| m.given.len()).collect::<Vec<_>>(), [2, 2]);
    }
}
