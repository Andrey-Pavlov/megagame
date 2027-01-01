//! What holds what. Solids are joined by mortar, glue or bolts. When a joint
//! breaks, everything that no longer has a way to the ground, or no longer
//! stands in balance, becomes a loose body with its own weight.

use crate::scene::{Link, Scene, SolidId};
use mechanics::{pierce::{contact, Piece}, space::{v3, V3, ZERO}};
use std::collections::BinaryHeap;

/// Mortar and glue bridge a gap of this size; bolts and brackets this much.
const JOINT_GAP: f64 = 0.0025;
const BOLT_GAP: f64 = 0.045;
const MOST_BOLTS: usize = 6;
/// A bolt holds as long as there is material this close to it.
const AROUND_BOLT: f64 = 0.002;
/// Looking further than this many solids for balance makes no sense: a house.
const MOST_IN_BALANCE: usize = 400;

/// How far a point is from the material. Zero when inside.
pub fn distance(pieces: &[Piece], p: V3) -> (f64, V3) {
    nearer(pieces, p, f64::MAX)
}

/// The same when only what is closer than this matters: then it is much quicker.
pub fn nearer(pieces: &[Piece], p: V3, most: f64) -> (f64, V3) {
    let mut best = (most, p);
    for q in pieces {
        let gap = |v: f64, l: f64, h: f64| (l - v).max(v - h).max(0.0);
        let far = v3(gap(p.x, q.low.x, q.high.x), gap(p.y, q.low.y, q.high.y), gap(p.z, q.low.z, q.high.z)).length();
        if far >= best.0 {
            continue;
        }
        match q.shape.nearest(p) {
            None => return (0.0, p),
            Some(n) if (n - p).length() < best.0 => best = ((n - p).length(), n),
            _ => {}
        }
    }
    best
}

impl Scene {
    fn gap(&self, a: SolidId, b: SolidId) -> f64 {
        let (a, b) = (&self.solids[a.0], &self.solids[b.0]);
        (a.low - b.high).max(b.low - a.high).array().into_iter().fold(f64::MIN, f64::max)
    }

    /// Everything that could hold these two together, from their real shapes.
    fn joints(&self, a: SolidId, b: SolidId, reach: f64) -> Vec<Link> {
        let (sa, sb) = (self.stuff_of(a), self.stuff_of(b));
        if self.solids[a.0].item != self.solids[b.0].item {
            return vec![];
        }
        if sa.bond > 0.0 || sb.bond > 0.0 {
            let (size, m) = if self.gap(a, b) > JOINT_GAP { (0.0, ZERO) } else { self.touching(a, b) };
            if size > 0.0 {
                let bond = [sa.bond, sb.bond].into_iter().filter(|b| *b > 0.0).fold(f64::MAX, f64::min);
                return vec![Link { to: b, here: m, there: m, strength: size * bond, glued: true }];
            }
        }
        let strength = sa.bolt.min(sb.bolt);
        if strength <= 0.0 || sa.bond > 0.0 && sb.bond > 0.0 {
            return vec![];
        }
        // Bolts and clips: at points of either one that come close to the other.
        let mut found: Vec<(V3, V3)> = vec![];
        for (from, to, swap) in [(a, b, false), (b, a, true)] {
            let (of, ot) = (self.solids[from.0].at, self.solids[to.0].at);
            let e = v3(reach, reach, reach);
            let (low, high) = (self.solids[to.0].low - e, self.solids[to.0].high + e);
            for f in self.pieces(from).iter().flat_map(|p| &p.shape.faces) {
                for i in 0..f.corners.len() {
                    let (p, q) = (f.corners[i] + of, f.corners[(i + 1) % f.corners.len()] + of);
                    let n = ((q - p).length() / 0.15) as usize;
                    for k in 0..=n {
                        let p = p + (q - p) * (k as f64 / (n + 1) as f64);
                        let out = p.x < low.x || p.y < low.y || p.z < low.z || p.x > high.x || p.y > high.y || p.z > high.z;
                        if out || found.iter().any(|f| (if swap { f.1 } else { f.0 } - p).length() < 0.04) {
                            continue;
                        }
                        let (d, there) = distance(self.pieces(to), p - ot);
                        if d <= reach {
                            found.push(if swap { (there + ot, p) } else { (p, there + ot) });
                        }
                    }
                }
            }
        }
        // Keep the ones furthest apart.
        while found.len() > MOST_BOLTS {
            let near = |i: usize| (0..found.len()).filter(|&j| j != i)
                .map(|j| (found[i].0 - found[j].0).length()).fold(f64::MAX, f64::min);
            let worst = (0..found.len()).map(|i| (i, near(i))).fold((0, f64::MAX), |b, n| if n.1 < b.1 { n } else { b }).0;
            found.swap_remove(worst);
        }
        found.into_iter().map(|(here, there)| Link { to: b, here, there, strength, glued: false }).collect()
    }

    /// How much surface of two solids lies against each other, and its middle.
    fn touching(&self, a: SolidId, b: SolidId) -> (f64, V3) {
        let (sa, sb) = (&self.solids[a.0], &self.solids[b.0]);
        let shift = sa.at - sb.at;
        // Whole bricks meet in the same few ways again and again.
        let key = (sa.own.is_none() && sb.own.is_none())
            .then(|| (sa.form.0, sb.form.0, shift.array().map(|v| (v * 1e6).round() as i64)));
        if let Some(k) = key.and_then(|k| self.met.lock().unwrap().get(&k).copied()) {
            return (k.0, k.1 + sb.at);
        }
        let (mut size, mut middle) = (0.0, ZERO);
        for p in self.pieces(a) {
            for q in self.pieces(b) {
                let (l, h) = ((p.low + shift).max(q.low), (p.high + shift).min(q.high));
                if l.x > h.x + JOINT_GAP || l.y > h.y + JOINT_GAP || l.z > h.z + JOINT_GAP {
                    continue;
                }
                let c = if shift == ZERO { contact(p, q, JOINT_GAP, 1e-6) } else { contact(&moved(p, shift), q, JOINT_GAP, 1e-6) };
                size += c;
                middle += (l + h) * (0.5 * c);
            }
        }
        let m = if size > 0.0 { middle * (1.0 / size) } else { ZERO };
        if let Some(k) = key {
            self.met.lock().unwrap().insert(k, (size, m));
        }
        (size, m + sb.at)
    }

    /// Everything that has a way to the ground, whatever its balance.
    fn standing(&self) -> Vec<bool> {
        let mut held: Vec<bool> = self.solids.iter().map(|s| s.grounded).collect();
        let mut next: Vec<usize> = (0..held.len()).filter(|&i| held[i]).collect();
        while let Some(i) = next.pop() {
            for l in &self.solids[i].links {
                if !std::mem::replace(&mut held[l.to.0], true) {
                    next.push(l.to.0);
                }
            }
        }
        held
    }

    fn join(&mut self, a: SolidId, links: Vec<Link>) {
        for l in links {
            let back = Link { to: a, here: l.there, there: l.here, ..l.clone() };
            self.solids[l.to.0].links.push(back);
            self.solids[a.0].links.push(l);
        }
    }

    /// Works out once how everything is held. Parts that touch nothing are
    /// bolted to whatever is nearest.
    pub fn tie_together(&mut self) {
        let mut near = vec![];
        for i in 0..self.solids.len() {
            let a = SolidId(i);
            if self.solids[i].liquid_of.is_some() {
                continue;
            }
            near.clear();
            let e = v3(BOLT_GAP, BOLT_GAP, BOLT_GAP);
            self.in_box(self.solids[i].low - e, self.solids[i].high + e, &mut near);
            near.sort();
            for &j in near.iter().filter(|&&j| j as usize > i) {
                let links = self.joints(a, SolidId(j as usize), BOLT_GAP);
                self.join(a, links);
            }
        }
        for reach in [0.09, 0.2, 0.5, 2.0] {
            loop {
                let held = self.standing();
                let mut done = true;
                for i in (0..held.len()).filter(|&i| !held[i] && self.solids[i].liquid_of.is_none() && self.solids[i].item == 0) {
                    near.clear();
                    let e = v3(reach, reach, reach);
                    self.in_box(self.solids[i].low - e, self.solids[i].high + e, &mut near);
                    near.sort();
                    let links = near.iter().filter(|j| held[**j as usize])
                        .map(|&j| self.joints(SolidId(i), SolidId(j as usize), reach)).find(|l| !l.is_empty());
                    if let Some(links) = links {
                        self.join(SolidId(i), links);
                        done = false;
                        break;
                    }
                }
                if done {
                    break;
                }
            }
        }
    }

    /// Bolts and brackets that bridge a gap can be cut there too. The tool is
    /// placed where things were built. True: something was cut.
    pub fn sever(&mut self, id: SolidId, tool: &mechanics::carve::Tool) -> bool {
        let through = |l: &Link| {
            let (mut from, mut to) = (0.0f64, 1.0f64);
            for (n, limit) in tool {
                let (a, b) = (n.dot(l.here) - limit, n.dot(l.there) - limit);
                match (a > 0.0, b > 0.0) {
                    (true, true) => return false,
                    (true, false) => from = from.max(a / (a - b)),
                    (false, true) => to = to.min(a / (a - b)),
                    _ => {}
                }
            }
            from <= to
        };
        let links = std::mem::take(&mut self.solids[id.0].links);
        let (cut, keep): (Vec<Link>, Vec<Link>) = links.into_iter().partition(|l| !l.glued && through(l));
        self.solids[id.0].links = keep;
        for l in &cut {
            self.solids[l.to.0].links.retain(|b| b.to != id || b.glued || !(b.here == l.there && b.there == l.here));
        }
        !cut.is_empty()
    }

    pub fn cut_loose(&mut self, id: SolidId) -> Vec<SolidId> {
        let links = std::mem::take(&mut self.solids[id.0].links);
        let mut others: Vec<SolidId> = links.iter().map(|l| l.to).collect();
        others.sort();
        others.dedup();
        for o in &others {
            self.solids[o.0].links.retain(|l| l.to != id);
        }
        others
    }

    /// After damage: which old joints of `was` still hold these solids, which
    /// are what is left of it? Returns the neighbours that lost something.
    pub fn hold_again(&mut self, was: SolidId, now: &[SolidId]) -> Vec<SolidId> {
        let old = std::mem::take(&mut self.solids[was.0].links);
        let mut others: Vec<SolidId> = old.iter().map(|l| l.to).collect();
        others.sort();
        others.dedup();
        for &o in &others {
            self.solids[o.0].links.retain(|l| l.to != was);
            let of = |glued: bool| old.iter().filter(move |l| l.to == o && l.glued == glued);
            if let Some(before) = of(true).next() {
                for &n in now {
                    let mut fresh = self.joints(n, o, BOLT_GAP);
                    // What was glued does not get bolted; what was weakened stays weak.
                    fresh.retain(|l| l.glued);
                    fresh.iter_mut().for_each(|l| l.strength = l.strength.min(before.strength));
                    self.join(n, fresh);
                }
            }
            for l in of(false).cloned().collect::<Vec<_>>() {
                let there = distance(self.pieces(o), l.there - self.solids[o.0].at).0 < AROUND_BOLT;
                let holder = now.iter().find(|n| distance(self.pieces(**n), l.here - self.solids[n.0].at).0 < AROUND_BOLT);
                if let (true, Some(&n)) = (there, holder) {
                    self.join(n, vec![l]);
                }
            }
        }
        others
    }

    /// Looks for the way down to the ground, lowest things first. None: it is
    /// held. Otherwise everything that comes down together with it.
    pub fn held(&self, start: SolidId) -> Option<Vec<SolidId>> {
        self.held_with(start, &mut std::collections::HashSet::new())
    }

    /// The same, and notes what else turned out to be held along the way.
    pub fn held_with(&self, start: SolidId, fine: &mut std::collections::HashSet<SolidId>) -> Option<Vec<SolidId>> {
        let (mut marks, round) = {
            let mut m = self.marks.lock().unwrap();
            m.0 += 1;
            m.1.resize(self.solids.len(), 0);
            (std::mem::take(&mut m.1), m.0)
        };
        let mut seen = vec![start];
        marks[start.0] = round;
        let mut next = BinaryHeap::new();
        let height = |id: SolidId| std::cmp::Reverse((self.solids[id.0].low.y * 1e4) as i64);
        next.push((height(start), start));
        let (mut grounded, mut big) = (false, false);
        while let Some((_, id)) = next.pop() {
            let s = &self.solids[id.0];
            grounded |= s.grounded;
            if big || grounded && seen.len() > MOST_IN_BALANCE {
                big = true;
                break;
            }
            for l in &s.links {
                // Something that is known to stand holds whatever hangs on it.
                big |= fine.contains(&l.to);
                if marks[l.to.0] != round {
                    marks[l.to.0] = round;
                    seen.push(l.to);
                    next.push((height(l.to), l.to));
                }
            }
        }
        self.marks.lock().unwrap().1 = marks;
        if big {
            fine.extend(seen);
            return None;
        }
        seen.sort();
        if grounded && self.balanced(&seen) {
            fine.extend(seen);
            return None;
        }
        Some(seen)
    }

    /// The chain of solids through which this one stands on the ground, to find
    /// out why something does not fall. Empty when there is none.
    pub fn chain(&self, start: SolidId) -> Vec<SolidId> {
        let mut from = vec![usize::MAX; self.solids.len()];
        from[start.0] = start.0;
        let mut list = std::collections::VecDeque::from([start.0]);
        while let Some(mut a) = list.pop_front() {
            if self.solids[a].grounded {
                let mut all = vec![SolidId(a)];
                while from[a] != a {
                    a = from[a];
                    all.push(SolidId(a));
                }
                return all;
            }
            for l in &self.solids[a].links {
                if from[l.to.0] == usize::MAX {
                    from[l.to.0] = a;
                    list.push_back(l.to.0);
                }
            }
        }
        vec![]
    }

    /// Is the middle of its weight above the feet it stands on?
    fn balanced(&self, all: &[SolidId]) -> bool {
        let mut feet = vec![];
        for id in all.iter().filter(|i| self.solids[i.0].grounded) {
            let o = self.solids[id.0].at;
            feet.extend(self.pieces(*id).iter().flat_map(|p| p.shape.points()).map(|p| p + o).filter(|p| p.y < 0.012));
        }
        let (mass, sum) = all.iter().map(|&id| self.solids[id.0].weight.unwrap_or_else(|| self.dry_weight(id)))
            .fold((0.0, ZERO), |(m, s), w| (m + w.mass, s + w.middle * w.mass));
        let m = sum * (1.0 / mass.max(1e-9));
        // Balanced unless all feet lie to one side of it.
        let mut around: Vec<(f64, f64)> = feet.iter().map(|p| (p.x - m.x, p.z - m.z)).collect();
        if around.iter().any(|p| p.0.abs() < 1e-3 && p.1.abs() < 1e-3) {
            return true;
        }
        // Sorted by direction, the largest open angle must stay below half a turn.
        let key = |p: &(f64, f64)| {
            let k = p.0 / (p.0.abs() + p.1.abs());
            if p.1 >= 0.0 { 1.0 - k } else { 3.0 + k }
        };
        around.sort_by(|a, b| key(a).total_cmp(&key(b)));
        around.len() > 2 && (0..around.len()).all(|i| {
            let (a, b) = (around[i], around[(i + 1) % around.len()]);
            let same = (key(&a) - key(&b)).abs() < 1e-9;
            same || a.0 * b.1 - a.1 * b.0 > 0.0
        })
    }

    /// Parts of a loose body that still hang together.
    pub fn clumps(&self, parts: &[u32]) -> Vec<Vec<u32>> {
        let mut m = self.marks.lock().unwrap();
        m.0 += 2;
        let (wanted, seen) = (m.0 - 1, m.0);
        let marks = &mut m.1;
        marks.resize(self.solids.len(), 0);
        for &p in parts.iter().filter(|p| self.solids[**p as usize].liquid_of.is_none()) {
            marks[p as usize] = wanted;
        }
        let mut all = vec![];
        for &first in parts {
            if marks[first as usize] != wanted {
                continue;
            }
            marks[first as usize] = seen;
            let (mut clump, mut i) = (vec![first], 0);
            while i < clump.len() {
                for l in &self.solids[clump[i] as usize].links {
                    if marks[l.to.0] == wanted {
                        marks[l.to.0] = seen;
                        clump.push(l.to.0 as u32);
                    }
                }
                i += 1;
            }
            clump.sort();
            all.push(clump);
        }
        all
    }
}

fn moved(p: &Piece, by: V3) -> Piece {
    let mut p = p.clone();
    for f in &mut p.change().faces {
        f.limit += f.normal.dot(by);
        f.corners.iter_mut().for_each(|c| *c += by);
    }
    (p.low, p.high) = (p.low + by, p.high + by);
    p
}
