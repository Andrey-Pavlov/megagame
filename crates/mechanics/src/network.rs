//! Lines that carry something from sources to users: power cables, fuel pipes,
//! air ducts, water mains. When a stretch is cut, everything behind the cut
//! goes without, unless there is another way round.

use std::collections::VecDeque;

#[derive(Clone, Debug)]
pub struct Stretch {
    pub a: u32,
    pub b: u32,
    pub cut: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Network {
    pub stretches: Vec<Stretch>,
    pub sources: Vec<u32>,
    /// Points that can be reached from a source now.
    pub fed: Vec<bool>,
}

impl Network {
    /// Lays the shortest lines from the sources to every user along the given
    /// ways. Users share lines where they can.
    pub fn lay(points: usize, ways: &[(u32, u32)], sources: Vec<u32>, users: &[u32]) -> Network {
        let mut next = vec![vec![]; points];
        for &(a, b) in ways {
            next[a as usize].push(b);
            next[b as usize].push(a);
        }
        let mut from = vec![u32::MAX; points];
        let mut queue: VecDeque<u32> = sources.iter().copied().collect();
        for s in &sources {
            from[*s as usize] = *s;
        }
        while let Some(p) = queue.pop_front() {
            for &q in &next[p as usize] {
                if from[q as usize] == u32::MAX {
                    from[q as usize] = p;
                    queue.push_back(q);
                }
            }
        }
        let mut laid = std::collections::BTreeSet::new();
        for &u in users {
            let mut p = u;
            while from[p as usize] != u32::MAX && from[p as usize] != p && laid.insert((from[p as usize], p)) {
                p = from[p as usize];
            }
        }
        let stretches = laid.into_iter().map(|(a, b)| Stretch { a, b, cut: false }).collect();
        let mut n = Network { stretches, sources, fed: vec![false; points] };
        n.refresh();
        n
    }

    /// Call after cutting stretches or losing sources.
    pub fn refresh(&mut self) {
        self.fed.iter_mut().for_each(|f| *f = false);
        for s in &self.sources {
            self.fed[*s as usize] = true;
        }
        // Lines are short lists, so going over them until nothing changes is quick.
        loop {
            let mut changed = false;
            for s in self.stretches.iter().filter(|s| !s.cut) {
                let (a, b) = (self.fed[s.a as usize], self.fed[s.b as usize]);
                if a != b {
                    self.fed[s.a as usize] = true;
                    self.fed[s.b as usize] = true;
                    changed = true;
                }
            }
            if !changed {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cutting a cable darkens only what lies behind the cut.
    #[test]
    fn a_cut_line_feeds_nothing_behind_it() {
        let ways: Vec<(u32, u32)> = (0..9).map(|i| (i, i + 1)).collect();
        let mut n = Network::lay(10, &ways, vec![0], &[4, 9]);
        assert!(n.fed[4] && n.fed[9]);
        n.stretches[5].cut = true;
        n.refresh();
        assert!(n.fed[4] && !n.fed[9]);
    }
}
