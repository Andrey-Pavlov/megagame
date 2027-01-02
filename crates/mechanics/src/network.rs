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

    /// Adds the lines of another network along the same points.
    pub fn join(&mut self, other: Network) {
        for s in other.stretches {
            if !self.stretches.iter().any(|o| (o.a.min(o.b), o.a.max(o.b)) == (s.a.min(s.b), s.a.max(s.b))) {
                self.stretches.push(s);
            }
        }
        for s in other.sources {
            if !self.sources.contains(&s) {
                self.sources.push(s);
            }
        }
        self.refresh();
    }

    /// How many whole stretches every point lies behind the closest source, if any. What the
    /// line carries comes from the end with the smaller number.
    pub fn behind(&self) -> Vec<Option<u32>> {
        let mut next = vec![vec![]; self.fed.len()];
        for s in self.stretches.iter().filter(|s| !s.cut) {
            next[s.a as usize].push(s.b);
            next[s.b as usize].push(s.a);
        }
        let mut out = vec![None; self.fed.len()];
        let mut queue: VecDeque<(u32, u32)> = self.sources.iter().map(|s| (*s, 0)).collect();
        while let Some((p, far)) = queue.pop_front() {
            if out[p as usize].is_none() {
                out[p as usize] = Some(far);
                queue.extend(next[p as usize].iter().map(|q| (*q, far + 1)));
            }
        }
        out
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

    /// With a second source at the other end and a second cable, one cut hurts nobody.
    #[test]
    fn a_backup_line_helps() {
        let one: Vec<(u32, u32)> = (0..4).map(|i| (i, i + 1)).collect();
        let two = [(0, 5), (5, 2), (2, 6), (6, 4)];
        let mut n = Network::lay(7, &one, vec![0], &[2, 4]);
        n.join(Network::lay(7, &two, vec![4], &[2, 0]));
        n.stretches[1].cut = true;
        n.refresh();
        assert!(n.fed[2] && n.fed[4]);
        n.sources.clear();
        n.refresh();
        assert!(!n.fed[2]);
    }

    /// What a line carries flows away from its source, and takes the other way round after a cut.
    #[test]
    fn flow_goes_away_from_the_source() {
        let ring: Vec<(u32, u32)> = (0..6).map(|i| (i, (i + 1) % 6)).collect();
        let mut n = Network { stretches: ring.iter().map(|&(a, b)| Stretch { a, b, cut: false }).collect(), sources: vec![0], fed: vec![false; 7] };
        assert_eq!(n.behind(), [Some(0), Some(1), Some(2), Some(3), Some(2), Some(1), None]);
        n.stretches[0].cut = true;
        assert_eq!(n.behind()[1], Some(5));
        n.sources.clear();
        assert!(n.behind().iter().all(|b| b.is_none()));
    }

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
