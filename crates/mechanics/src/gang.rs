//! Many small jobs done by several processor cores at once. The answers come back
//! in the order of the jobs, so the result never depends on how many cores a PC
//! has or how busy they are.

use std::{panic::{catch_unwind, AssertUnwindSafe}, sync::{atomic::{AtomicUsize, Ordering}, mpsc, Condvar, Mutex, OnceLock}, thread};

/// Helpers that stay around. Starting a new one for every few jobs takes longer
/// than the jobs themselves, most of all on Windows.
struct Helpers {
    work: Mutex<Work>,
    start: Condvar,
    done: Condvar,
    /// Held by whoever gives out work now.
    boss: Mutex<()>,
}

#[derive(Default)]
struct Work {
    /// What to do. Only there while `together` waits for it.
    job: Option<&'static (dyn Fn() + Sync)>,
    wanted: usize,
    busy: usize,
    broken: bool,
}

impl Helpers {
    fn get() -> &'static Helpers {
        static ALL: OnceLock<Helpers> = OnceLock::new();
        static STARTED: OnceLock<()> = OnceLock::new();
        let all = ALL.get_or_init(|| Helpers { work: Mutex::default(), start: Condvar::new(), done: Condvar::new(), boss: Mutex::new(()) });
        STARTED.get_or_init(|| (1..cores()).for_each(|_| {
            thread::spawn(|| Helpers::get().help());
        }));
        all
    }

    fn help(&self) {
        let mut w = self.work.lock().unwrap();
        loop {
            let Some(job) = w.job.filter(|_| w.wanted > 0) else {
                w = self.start.wait(w).unwrap();
                continue;
            };
            w.wanted -= 1;
            w.busy += 1;
            drop(w);
            let fine = catch_unwind(AssertUnwindSafe(job)).is_ok();
            w = self.work.lock().unwrap();
            w.broken |= !fine;
            w.busy -= 1;
            if w.busy == 0 {
                self.done.notify_all();
            }
        }
    }

    /// Runs the same function here and in some helpers, until all are done with it.
    /// Helpers that were too late to begin are not waited for.
    fn together(&self, helpers: usize, f: &(dyn Fn() + Sync)) {
        // Somebody else has them: then it is done here alone.
        let Ok(_boss) = self.boss.try_lock() else { return f() };
        // SAFETY: the helpers only use `f` between taking it, while `job` is there,
        // and `busy` going down again. This function takes `job` away and waits
        // for `busy` to be zero before it ends, also when `f` panics.
        let job: &'static (dyn Fn() + Sync) = unsafe { std::mem::transmute(f) };
        {
            let mut w = self.work.lock().unwrap();
            (w.job, w.wanted, w.broken) = (Some(job), helpers, false);
        }
        for _ in 0..helpers {
            self.start.notify_one();
        }
        let mine = catch_unwind(AssertUnwindSafe(f));
        let mut w = self.work.lock().unwrap();
        (w.job, w.wanted) = (None, 0);
        while w.busy > 0 {
            w = self.done.wait(w).unwrap();
        }
        let broken = w.broken;
        drop(w);
        if let Err(e) = mine {
            drop(_boss);
            std::panic::resume_unwind(e);
        }
        assert!(!broken, "a helper stopped");
    }
}

/// Cores to use: one stays free for the picture, and more than four hardly helps.
fn cores() -> usize {
    static KNOWN: AtomicUsize = AtomicUsize::new(0);
    match KNOWN.load(Ordering::Relaxed) {
        0 => {
            let n = thread::available_parallelism().map_or(1, |n| n.get()).saturating_sub(1).clamp(1, 4);
            KNOWN.store(n, Ordering::Relaxed);
            n
        }
        n => n,
    }
}

/// Does every job and gives the answers in the same order. With fewer than
/// `worth` jobs it is not worth waking other cores.
pub fn in_order<J: Sync, A: Send>(jobs: &[J], worth: usize, work: impl Fn(&J) -> A + Sync) -> Vec<A> {
    let hands = cores().min(jobs.len());
    if jobs.len() < worth || hands < 2 {
        return jobs.iter().map(work).collect();
    }
    let next = AtomicUsize::new(0);
    let found = Mutex::new(Vec::with_capacity(jobs.len()));
    // Each takes the next job that nobody has, so one slow job holds nobody up.
    Helpers::get().together(hands - 1, &|| {
        let mut done = vec![];
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            let Some(job) = jobs.get(i) else { break };
            done.push((i, work(job)));
        }
        found.lock().unwrap().append(&mut done);
    });
    let mut all: Vec<(usize, A)> = found.into_inner().unwrap();
    all.sort_by_key(|a| a.0);
    all.into_iter().map(|a| a.1).collect()
}

/// Changes every thing in a list, several at once. Each one only sees itself.
pub fn each<T: Send>(list: &mut [T], worth: usize, work: impl Fn(&mut T) + Sync) {
    let jobs: Vec<Mutex<&mut T>> = list.iter_mut().map(Mutex::new).collect();
    in_order(&jobs, worth, |j| work(&mut j.lock().unwrap()));
}

/// One longer job that is done next to everything else, and picked up at a fixed
/// moment later. Whoever picks it up waits for it, so a busy PC gives the same
/// result as a quick one.
#[derive(Default)]
pub struct Beside<T> {
    hand: Option<(mpsc::Sender<Box<dyn FnOnce() -> T + Send>>, mpsc::Receiver<T>)>,
    away: bool,
}

impl<T: Send + 'static> Beside<T> {
    pub fn new() -> Self {
        Beside { hand: None, away: false }
    }

    pub fn start(&mut self, job: impl FnOnce() -> T + Send + 'static) {
        assert!(!self.away, "the last job was not picked up");
        let hand = self.hand.get_or_insert_with(|| {
            let (send, jobs) = mpsc::channel::<Box<dyn FnOnce() -> T + Send>>();
            let (done, found) = mpsc::channel();
            // Ends by itself when nobody can give it jobs any more.
            thread::spawn(move || while jobs.recv().is_ok_and(|j| done.send(j()).is_ok()) {});
            (send, found)
        });
        hand.0.send(Box::new(job)).expect("the helper stopped");
        self.away = true;
    }

    /// The result, if a job was started. Waits until it is done.
    pub fn take(&mut self) -> Option<T> {
        std::mem::take(&mut self.away).then(|| self.hand.as_ref().unwrap().1.recv().expect("the helper stopped"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A thousand jobs shared by all cores give the same answers, in the same
    /// order, as one core doing them one by one.
    #[test]
    fn order_does_not_depend_on_cores() {
        let jobs: Vec<u64> = (0..1000).collect();
        let slow = |j: &u64| (0..(*j * 37) % 500).fold(*j, |a, b| a.wrapping_mul(31).wrapping_add(b));
        let right = jobs.iter().map(slow).collect::<Vec<_>>();
        // Again and again, and by several at once: the helpers are shared.
        thread::scope(|s| {
            for _ in 0..3 {
                s.spawn(|| (0..200).for_each(|_| assert_eq!(in_order(&jobs, 1, slow), right)));
            }
        });
    }
}
