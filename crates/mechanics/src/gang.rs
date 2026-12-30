//! Many small jobs done by several processor cores at once. The answers come back
//! in the order of the jobs, so the result never depends on how many cores a PC
//! has or how busy they are.

use std::{sync::atomic::{AtomicUsize, Ordering}, thread};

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
    // Each takes the next job that nobody has, so one slow job holds nobody up.
    let take = || {
        let mut done = vec![];
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            let Some(job) = jobs.get(i) else { return done };
            done.push((i, work(job)));
        }
    };
    let mut all: Vec<(usize, A)> = thread::scope(|s| {
        let others: Vec<_> = (1..hands).map(|_| s.spawn(take)).collect();
        let mut all = take();
        for o in others {
            all.extend(o.join().expect("a helper stopped"));
        }
        all
    });
    all.sort_by_key(|a| a.0);
    all.into_iter().map(|a| a.1).collect()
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
        assert_eq!(in_order(&jobs, 1, slow), jobs.iter().map(slow).collect::<Vec<_>>());
    }
}
