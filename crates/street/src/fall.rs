//! What happens after a hit: solids fall apart into pieces, joints give way, and
//! what is no longer held comes down as a loose body.

use crate::{scene::{Solid, SolidId}, world::{Event, Happening, World}};
use mechanics::{
    chance::Chance, flight::GRAVITY, loose::{Body, Weight, BIG}, pierce::{self, Piece},
    space::{v3, V3, ZERO},
};

/// Something hit a solid. Place and direction are where the solid was built.
pub(crate) struct Blow {
    pub solid: SolidId,
    pub at: V3,
    /// Newton seconds.
    pub push: V3,
    pub shatter: bool,
    /// Where it lost material, if that is known.
    pub lost: Option<(V3, V3)>,
}

/// How far a joint moves before it breaks: mortar and glue, bolts and clips.
pub(crate) const GIVE: (f64, f64) = (0.00025, 0.003);
/// Nothing is thrown faster than this by a hit.
const FASTEST: f64 = 28.0;
/// Things lighter than this are dust and only drawn.
pub(crate) const SPECK: f64 = 0.005;
/// Solids with more pieces than this are only looked at where they were hit.
const LOOK_AROUND: usize = 40;
const MOST_BODIES: usize = 220;
const MOST_AWAKE: usize = 80;
const SHARDS: usize = 34;
const HEAVY: f64 = 8.0;

/// A solid that broke, and what may fall because of it.
pub(crate) struct Unsettled {
    look: Vec<SolidId>,
    pushes: Vec<(SolidId, V3, V3)>,
    body: Option<usize>,
    low: V3,
    high: V3,
}

impl World {
    /// Something changed at this solid: what lies on it must look again.
    pub(crate) fn touch_up(&mut self, id: SolidId) {
        let s = &self.scene.solids[id.0];
        if let Some(o) = s.owner {
            self.folk.touched.push(o.who);
        }
        if s.body.is_none() && s.liquid_of.is_none() {
            self.air.changed(s.low, s.high);
        }
        if !self.changed.contains(&id) {
            self.changed.push(id);
        }
    }

    pub(crate) fn new_solid(&mut self, like: SolidId, pieces: Vec<Piece>) -> SolidId {
        let s = &self.scene.solids[like.0];
        let (name, form, at, body, item) = (s.name.clone(), s.form, s.at, s.body, s.item);
        let owner = s.owner.map(|o| crate::folk::Owner { main: false, ..o });
        let grounded = item == 0;
        let id = self.scene.add(&name, form, at);
        self.scene.reshape(id, pieces);
        self.fire.splits.push((like, id));
        let s = &mut self.scene.solids[id.0];
        (s.body, s.cracked) = (body, 1);
        s.grounded &= grounded;
        s.item = item;
        s.owner = owner;
        if let Some(o) = owner {
            self.folk.all[o.who].solids.push(id);
        } else {
            self.scene.into_grid(id);
        }
        if body.is_none() {
            let s = &self.scene.solids[id.0];
            self.loose.scenery_changed(s.low, s.high);
        }
        self.touch_up(id);
        id
    }

    /// Bits that a crater throws out. The two biggest become real objects if they
    /// are heavy, and the others fly off as flakes.
    pub(crate) fn throw_chips(&mut self, from: SolidId, mut bits: Vec<Piece>, out: V3, energy: f64, luck: &mut Chance) {
        let density = self.scene.stuff_of(from).density;
        let mass = |p: &Piece| p.volume * density;
        bits.retain(|b| mass(b) > 0.0008);
        bits.sort_by(|a, b| mass(b).total_cmp(&mass(a)));
        let all: f64 = bits.iter().map(mass).sum();
        // About a hundredth of the energy goes into throwing them.
        let speed = (2.0 * 0.01 * energy / all.max(0.004)).sqrt().min(FASTEST);
        if self.scene.solids[from.0].owner.is_none() {
            let heavy = bits.iter().take(2).filter(|b| mass(b) > crate::crumbs::LIGHT).count();
            let light = bits.split_off(heavy);
            let way = self.scene.solids[from.0].body.map_or(out, |b| self.loose.bodies[b].table.of(out));
            self.flake_off(from, &light, 16, way * speed.min(9.0), speed.min(9.0) * 0.45, luck);
        }
        bits.retain(|b| mass(b) > SPECK);
        bits.truncate(2);
        for b in bits {
            let id = self.new_solid(from, vec![b]);
            let parent = self.scene.solids[id.0].body.take();
            let n = self.come_loose(vec![id], parent);
            let Some(n) = n else { continue };
            let turn = |l: &mut Chance| v3(l.next() - 0.5, l.next() - 0.5, l.next() - 0.5);
            let b = &mut self.loose.bodies[n];
            let way = parent.map_or(out, |_| b.table.of(out));
            b.speed += (way + turn(luck) * 0.7) * (speed * (0.5 + luck.next()));
            b.spin += turn(luck) * 60.0;
        }
    }

    /// Takes any flat-sided tool out of a solid, for example a laser beam. The tool
    /// is placed where the solid was built. Returns true when it hit something.
    pub fn cut(&mut self, id: SolidId, tool: &mechanics::carve::Tool) -> bool {
        let mut pieces = self.scene.pieces(id).to_vec();
        if pierce::cut(&mut pieces, tool, pierce::DUST).is_none() {
            return false;
        }
        self.scene.reshape(id, pieces);
        self.touch_up(id);
        self.blows.push(Blow { solid: id, at: ZERO, push: ZERO, shatter: false, lost: None });
        true
    }

    /// These solids are one body from now on.
    pub(crate) fn come_loose(&mut self, solids: Vec<SolidId>, parent: Option<usize>) -> Option<usize> {
        let weights: Vec<Weight> = solids.iter().map(|&s| self.scene.weigh(s)).collect();
        let w = Weight::sum(weights.iter());
        if let [one] = solids[..] {
            let s = &self.scene.solids[one.0];
            // A bit that broke off something, and not a small thing that is whole.
            if s.cracked > 0 && s.owner.is_none() && s.wall_of.is_none() && w.mass < crate::crumbs::LIGHT && self.scene.stuff_of(one).tension > 0.0 {
                let old = s.body;
                self.scene.solids[one.0].body = parent;
                let bits = self.scene.pieces(one).to_vec();
                let mut luck = Chance::new(one.0 as u64 ^ self.time);
                let all = self.flake_off(one, &bits, 6, ZERO, 0.25, &mut luck);
                self.flaked.extend(all.into_iter().map(|n| (one, n)));
                self.scene.solids[one.0].body = old;
                self.vanish(one);
                return None;
            }
        }
        if w.mass < SPECK {
            solids.iter().for_each(|&s| self.vanish(s));
            return None;
        }
        let mut parts: Vec<u32> = solids.iter().map(|s| s.0 as u32).collect();
        // What is inside a tank goes along.
        let mut wet: Vec<u32> = (0..self.liquids.len()).map(|i| self.liquids[i])
            .filter(|l| self.scene.solids[l.0].inside.is_some_and(|i| solids.contains(&i))).map(|l| l.0 as u32).collect();
        parts.append(&mut wet);
        let mut body = Body::new(parts.clone(), w, &self.scene);
        if let Some(p) = parent {
            let old = &self.loose.bodies[p];
            body = body.like(old);
            // Somebody's arm stays that arm, as long as it carries it.
            (body.group, body.keep) = (old.group, old.group != 0);
            body.led = old.led && solids.iter().any(|s| self.scene.solids[s.0].owner.is_some_and(|o| o.main));
            body.asleep = body.led;
        }
        let n = self.loose.add(body);
        for &p in &parts {
            let s = &mut self.scene.solids[p as usize];
            s.body = Some(n);
            if parent.is_none() {
                self.air.changed(s.low, s.high);
                self.loose.scenery_changed(s.low, s.high);
            }
        }
        self.moved_to.extend(parts.into_iter().map(|p| (n, SolidId(p as usize))));
        Some(n)
    }

    /// Furniture and the like: loose from the start, standing still.
    pub(crate) fn place_items(&mut self) {
        for n in 0..self.scene.items.len() {
            let all: Vec<SolidId> = (0..self.scene.solids.len()).map(SolidId)
                .filter(|s| self.scene.solids[s.0].item == n as u32 + 1).collect();
            if let Some(b) = self.come_loose(all, None) {
                self.loose.bodies[b].asleep = true;
                self.loose.bodies[b].keep = true;
            }
        }
    }

    pub(crate) fn vanish(&mut self, id: SolidId) {
        self.scene.cut_loose(id);
        self.scene.solids[id.0].gone = true;
        let s = &self.scene.solids[id.0];
        self.loose.scenery_changed(s.low, s.high);
        self.touch_up(id);
    }

    /// Once per millisecond: work out what all hits since then have done.
    pub(crate) fn settle_damage(&mut self) {
        if self.blows.is_empty() {
            return;
        }
        // When very much breaks at once, the rest waits for the next millisecond.
        // Nobody sees the difference, but one long moment would be a hitch.
        const MOST: usize = 9;
        let mut order: Vec<SolidId> = vec![];
        for b in &self.blows {
            if order.len() == MOST {
                break;
            }
            if !order.contains(&b.solid) {
                order.push(b.solid);
            }
        }
        order.sort();
        let (blows, later): (Vec<Blow>, Vec<Blow>) = std::mem::take(&mut self.blows).into_iter().partition(|b| order.binary_search(&b.solid).is_ok());
        self.blows = later;
        for solid in order {
            if self.scene.solids[solid.0].gone {
                continue;
            }
            let mine: Vec<&Blow> = blows.iter().filter(|b| b.solid == solid).collect();
            // Wood takes a blow by bending, if its joints hold.
            let mine: Vec<&Blow> = mine.into_iter().filter(|b| !self.strain(b)).collect();
            if !mine.is_empty() {
                self.break_up(solid, &mine);
            }
        }
        self.settle_all();
    }

    /// Looks once at what all these breaks together have left without support.
    /// Following the joints of half a house for every brick would take too long.
    pub(crate) fn settle_all(&mut self) {
        let all = std::mem::take(&mut self.unsettled);
        let mut looks: std::collections::BTreeMap<Option<usize>, Vec<SolidId>> = Default::default();
        for u in &all {
            looks.entry(u.body).or_default().extend(&u.look);
        }
        for (body, mut look) in looks {
            look.sort();
            look.dedup();
            self.let_go(&look, body);
        }
        for u in all {
            self.push_away(u);
        }
        self.flaked.clear();
    }

    fn break_up(&mut self, solid: SolidId, blows: &[&Blow]) {
        let s = &self.scene.solids[solid.0];
        let (body, at, low, high) = (s.body, s.at, s.low, s.high);
        let stuff = self.scene.stuff_of(solid).clone();
        let shatter = blows.iter().any(|b| b.shatter);
        let mut luck = Chance::new((solid.0 as u64) << 20 ^ self.time);
        let pieces = self.scene.pieces(solid).to_vec();
        let mut now = vec![solid];
        if shatter {
            let d = high - low;
            let flat = pieces.iter().flat_map(|p| &p.shape.faces).map(|f| (f.normal, area(&f.corners)))
                .fold((v3(0.0, 1.0, 0.0), 0.0), |b, f| if f.1 > b.1 { f } else { b }).0;
            let count = (d.length() * d.length() * 40.0).clamp(4.0, SHARDS as f64) as usize;
            let mut bits = pierce::shards(pieces, flat, count, &mut luck);
            // A pane: all its shards fly, and nothing of it stays.
            let heaviest = bits.iter().map(|b| b.volume).fold(0.0, f64::max) * stuff.density;
            if heaviest < crate::crumbs::LIGHT && self.scene.solids[solid.0].owner.is_none() {
                let push = blows.iter().fold(ZERO, |s, b| s + b.push);
                let speed = push * (1.0 / self.scene.mass(solid).max(SPECK));
                let speed = body.map_or(speed, |b| self.loose.bodies[b].table.of(speed));
                let speed = speed * (9.0 / speed.length().max(9.0));
                let middle = (low + high) * 0.5;
                let middle = body.map_or(middle, |b| self.loose.bodies[b].to_world(middle));
                let form = &self.scene.forms[self.scene.solids[solid.0].form.0];
                self.events.push(Event { what: Happening::Broke, at: middle, way: push.unit(), size: form.volume * 1e6, stuff: form.stuff, solid: Some(solid) });
                self.flake_off(solid, &bits, bits.len(), speed, 0.4 + speed.length() * 0.3, &mut luck);
                let others = self.scene.cut_loose(solid);
                self.vanish(solid);
                self.settle_down(vec![], others, vec![], body, low, high);
                return;
            }
            let first = bits.swap_remove(0);
            self.scene.reshape(solid, vec![first]);
            now.extend(bits.into_iter().map(|b| self.new_solid(solid, vec![b])).collect::<Vec<_>>());
            let middle = (low + high) * 0.5;
            let middle = body.map_or(middle, |b| self.loose.bodies[b].to_world(middle));
            let size = self.scene.forms[self.scene.solids[solid.0].form.0].volume * 1e6;
            let kind = self.scene.forms[self.scene.solids[solid.0].form.0].stuff;
            self.events.push(Event { what: Happening::Broke, at: middle, way: blows[0].push.unit(), size, stuff: kind, solid: Some(solid) });
        } else {
            // A few small holes in something big: look only around those.
            let around = if pieces.len() < LOOK_AROUND { None } else {
                blows.iter().try_fold(None, |all: Option<(V3, V3)>, b| b.lost.map(|(l, h)| Some(all.map_or((l, h), |a| (a.0.min(l), a.1.max(h)))))).flatten()
            };
            let whole = around.is_some_and(|(l, h)| l.x > h.x || pierce::joined_around(&pieces, l, h, stuff.tension <= 0.0));
            let groups = if whole { vec![(0..pieces.len()).collect()] } else { pierce::islands(&pieces, stuff.tension <= 0.0) };
            if groups.is_empty() {
                let others: Vec<SolidId> = self.scene.solids[solid.0].links.iter().map(|l| l.to).collect();
                self.vanish(solid);
                self.settle_down(vec![], others, vec![], body, low, high);
                return;
            }
            if groups.len() > 1 {
                let take = |g: &Vec<usize>| g.iter().map(|&i| pieces[i].clone()).collect::<Vec<_>>();
                self.scene.reshape(solid, take(&groups[0]));
                for g in &groups[1..] {
                    let bits = take(g);
                    let mass = bits.iter().map(|p| p.volume).sum::<f64>() * stuff.density;
                    if mass > SPECK * 0.4 {
                        now.push(self.new_solid(solid, bits));
                    }
                }
                self.touch_up(solid);
            }
        }
        let others = if shatter { self.scene.cut_loose(solid) } else { self.scene.hold_again(solid, &now) };

        // Which of the parts did each hit push?
        let mut pushes: Vec<(SolidId, V3, V3)> = vec![];
        for b in blows {
            let far: Vec<f64> = now.iter().map(|&n| crate::hold::distance(self.scene.pieces(n), b.at).0).collect();
            let least = far.iter().fold(f64::MAX, |a, b| a.min(*b));
            let hit: Vec<SolidId> = now.iter().zip(&far).filter(|(_, d)| **d < least + 0.012).map(|(n, _)| *n).collect();
            let mass: f64 = hit.iter().map(|&n| self.scene.mass(n)).sum();
            for n in hit {
                let m = self.scene.mass(n);
                let grown = self.scene.solids[n.0].owner.is_some();
                let push = b.push * (m / mass);
                let push = push * (FASTEST * m / push.length().max(1e-12)).min(1.0);
                pushes.push((n, b.at + at, push));
                // Mortar and bolts break when the thing moves too far.
                let give = if stuff.tension > 0.0 { GIVE.0 } else { GIVE.1 };
                let force = push.dot(push) / (2.0 * m * give);
                let holds: f64 = self.scene.solids[n.0].links.iter().map(|l| l.strength).sum();
                // Flesh and bone are grown together: only what is cut away comes off.
                if grown {
                    continue;
                }
                if force > holds {
                    self.scene.cut_loose(n);
                } else {
                    let weaker = 1.0 - 0.8 * force / holds.max(1.0);
                    self.scene.solids[n.0].links.iter_mut().for_each(|l| l.strength *= weaker);
                }
            }
        }
        self.settle_down(now, others, pushes, body, low, high);
    }

    /// After a solid became these: what is no longer held falls, pushed by the
    /// hits (place and newton seconds, where things were built).
    pub(crate) fn settle_down(&mut self, now: Vec<SolidId>, others: Vec<SolidId>, pushes: Vec<(SolidId, V3, V3)>, body: Option<usize>, low: V3, high: V3) {
        let mut look: Vec<SolidId> = now;
        look.extend(others);
        self.unsettled.push(Unsettled { look, pushes, body, low, high });
    }

    fn push_away(&mut self, u: Unsettled) {
        let Unsettled { pushes, body, low, high, .. } = u;
        for (n, p, push) in pushes {
            if let Some(b) = self.scene.solids[n.0].body {
                let b = &mut self.loose.bodies[b];
                let (at, push) = (b.to_world(p), b.table.of(push));
                b.push(at, push);
            } else if self.flaked.iter().any(|f| f.0 == n) {
                let speed = push * (1.0 / self.scene.mass(n).max(SPECK));
                let speed = body.map_or(speed, |b| self.loose.bodies[b].table.of(speed));
                let speed = speed * (9.0 / speed.length().max(9.0));
                for f in self.flaked.iter().filter(|f| f.0 == n) {
                    self.flakes.push(f.1, speed);
                }
            }
        }
        // Whatever rested on this has to look again.
        let e = v3(0.03, 0.03, 0.03);
        match body {
            None => self.loose.wake_near(low - e, high + e),
            Some(b) => {
                let (l, h) = (self.loose.bodies[b].low, self.loose.bodies[b].high);
                self.loose.wake_near(l - e, h + e);
            }
        }
    }

    /// Everything among these that nothing holds any more comes down.
    pub(crate) fn let_go(&mut self, look: &[SolidId], body: Option<usize>) {
        match body {
            None => {
                let mut fine = std::collections::HashSet::new();
                for &id in look {
                    let s = &self.scene.solids[id.0];
                    if fine.contains(&id) || s.gone || s.body.is_some() || s.liquid_of.is_some() {
                        continue;
                    }
                    if let Some(all) = self.scene.held_with(id, &mut fine) {
                        let (mut low, mut high) = (v3(1e9, 1e9, 1e9), v3(-1e9, -1e9, -1e9));
                        for a in &all {
                            let s = &self.scene.solids[a.0];
                            (low, high) = (low.min(s.low), high.max(s.high));
                        }
                        self.come_loose(all, None);
                        self.loose.wake_near(low, high);
                    }
                }
            }
            Some(b) => {
                let parts: Vec<u32> = self.loose.bodies[b].parts.iter().copied()
                    .chain(look.iter().map(|l| l.0 as u32).filter(|l| self.scene.solids[*l as usize].body == Some(b)))
                    .filter(|p| !self.scene.solids[*p as usize].gone && self.scene.solids[*p as usize].body == Some(b)).collect();
                let mut clumps = self.scene.clumps(&parts);
                // A big thing that loses a little stays the same body, and so does
                // the part of somebody that still has its flesh.
                let own = self.keep_together(&mut clumps);
                let most = (0..clumps.len()).max_by_key(|&i| clumps[i].len());
                if let Some(i) = own.or(most.filter(|&i| clumps[i].len() > BIG && clumps[i].len() * 20 > parts.len() * 19)) {
                    let rest = clumps.swap_remove(i);
                    let mut old = std::mem::take(&mut self.loose.bodies[b].parts);
                    old.sort();
                    let new = rest.iter().filter(|p| old.binary_search(p).is_err());
                    self.moved_to.extend(new.map(|&p| (b, SolidId(p as usize))));
                    let mass = rest.iter().map(|&p| self.scene.mass(SolidId(p as usize))).sum();
                    old.retain(|&p| self.scene.solids[p as usize].liquid_of.is_some());
                    self.loose.bodies[b].mass = mass;
                    self.loose.bodies[b].parts = rest;
                    self.loose.bodies[b].parts.extend(old);
                } else {
                    self.loose.bodies[b].alive = false;
                }
                for clump in clumps {
                    self.come_loose(clump.into_iter().map(|p| SolidId(p as usize)).collect(), Some(b));
                }
            }
        }
    }

    /// Which clump carries a part of somebody? Broken bones that still sit in its
    /// flesh go with it.
    fn keep_together(&self, clumps: &mut Vec<Vec<u32>>) -> Option<usize> {
        let owner = |p: u32| self.scene.solids[p as usize].owner;
        let mut own = clumps.iter().position(|c| c.iter().any(|&p| owner(p).is_some_and(|o| o.main)))?;
        let flesh = SolidId(*clumps[own].iter().find(|&&p| owner(p).is_some_and(|o| o.main)).unwrap() as usize);
        for i in (0..clumps.len()).rev().filter(|&i| i != own).collect::<Vec<_>>() {
            let inside = clumps[i].iter().all(|&p| {
                let s = &self.scene.solids[p as usize];
                s.owner.is_some_and(|o| !o.flesh) && crate::hold::distance(self.scene.pieces(flesh), (s.low + s.high) * 0.5 - s.at).0 < 0.02
            });
            if inside {
                let more = clumps.remove(i);
                own -= usize::from(i < own);
                clumps[own].extend(more);
            }
        }
        Some(own)
    }

    pub(crate) fn move_loose(&mut self, dt: f64) {
        if self.loose.moving() == 0 {
            return;
        }
        match &mut self.rapier {
            // It needs only half as many steps.
            Some(r) if (self.time as f64 * 1e-6 / dt).round() as u64 % 2 == 0 => r.step(&mut self.loose, &self.scene, GRAVITY, rigid::STEP),
            Some(_) => return,
            None => self.loose.step(&self.scene, GRAVITY, dt),
        }
        let mut shaken = vec![];
        let mut blows: Vec<(usize, f64)> = vec![];
        for t in std::mem::take(&mut self.loose.thuds) {
            let b = &self.loose.bodies[t.body];
            if !b.alive || b.parts.is_empty() {
                continue;
            }
            let id = SolidId(b.parts[0] as usize);
            // Somebody fell: what hits the ground or a wall first takes the blow.
            if let Some(o) = self.scene.solids[id.0].owner.filter(|o| o.main && b.group != 0 && t.speed > 2.0) {
                // Part of the body behind it pushes along. A head weighs five kilos.
                let mass = if o.part == 2 { 5.0 } else { (1.5 * b.mass).min(18.0) };
                let joules = 0.5 * mass * t.speed * t.speed;
                // Several corners of one part touch down at once: that is one blow.
                let old = blows.iter().find(|w| w.0 == t.body).map_or(0.0, |w| w.1);
                blows.push((t.body, joules.max(old)));
                let joules = (joules - old).max(0.0) - if old == 0.0 { self.padded(o.who, o.part) } else { 0.0 };
                let f = &mut self.folk.all[o.who];
                if f.vitals.there[o.part] {
                    f.vitals.bump(&self.folk.plan, o.part, joules);
                }
            }
            let b = &self.loose.bodies[t.body];
            let stuff = self.scene.stuff_of(id);
            let kind = self.scene.forms[self.scene.solids[id.0].form.0].stuff;
            let breaks = b.parts.len() == 1 && stuff.lands > 0.0 && t.speed > stuff.lands;
            if breaks && self.scene.solids[id.0].cracked < 3 && b.mass > 0.03 {
                // It lands too hard, and breaks across.
                let mut pieces = self.scene.pieces(id).to_vec();
                let s = &mut self.scene.solids[id.0];
                s.cracked += 1;
                let mut luck = Chance::new((id.0 as u64) << 8 ^ s.cracked as u64);
                let d = s.high - s.low;
                let across = v3(d.x * (luck.next() + 0.3), d.y * (luck.next() + 0.3), d.z * (luck.next() + 0.3)).unit();
                let middle = b.middle - s.at;
                let at = b.at;
                let mass = b.mass;
                pierce::crack_through(&mut pieces, middle, across);
                self.scene.reshape(id, pieces);
                self.touch_up(id);
                self.blows.push(Blow { solid: id, at: middle, push: ZERO, shatter: false, lost: None });
                self.events.push(Event { what: Happening::Landed, at, way: v3(0.0, 1.0, 0.0), size: mass, stuff: kind, solid: Some(id) });
            } else if t.speed > 1.2 && b.mass > 0.15 {
                let (at, size, stuff_tension) = (t.at, b.mass, stuff.tension);
                let crushed = 0.5 * size * t.speed * t.speed * 5e-8;
                self.dust(kind, at, v3(0.0, 1.0, 0.0), crushed);
                // Concrete and brick lose their corners when they land.
                if stuff_tension > 0.0 && size > 2.0 && t.speed > 2.0 && self.scene.solids[id.0].owner.is_none() {
                    let much = (size.min(400.0) * t.speed * t.speed * 2e-4).clamp(0.05, 0.4) / self.scene.stuff_of(id).density;
                    self.crumble(t.body, at, much, t.speed * 0.5);
                }
                let b = &self.loose.bodies[t.body];
                self.events.push(Event { what: Happening::Landed, at, way: v3(0.0, 1.0, 0.0), size, stuff: kind, solid: Some(id) });
                if b.mass > HEAVY && b.parts.len() > 1 && shaken.iter().filter(|s| **s == t.body).count() < 3 {
                    shaken.push(t.body);
                    self.shake(t.body, t.at, t.speed);
                }
            }
        }
        self.tidy();
    }

    /// A heavy thing landed: joints near the spot give way.
    fn shake(&mut self, n: usize, at: V3, speed: f64) {
        let b = &self.loose.bodies[n];
        let spot = b.to_built(at);
        let mass = b.mass;
        const REACH: f64 = 1.3;
        let mut parts = vec![];
        if b.parts.len() > BIG {
            let e = v3(REACH, REACH, REACH);
            self.scene.in_box_of(spot - e, spot + e, Some(n), &mut parts);
        } else {
            parts = b.parts.clone();
        }
        let mut broken = false;
        for p in parts {
            let id = SolidId(p as usize);
            let own = self.scene.mass(id);
            let s: &Solid = &self.scene.solids[p as usize];
            if s.links.is_empty() {
                continue;
            }
            let far = ((s.low + s.high) * 0.5 - spot).length() + 0.15;
            // The jolt spreads out from the spot.
            let give = if self.scene.stuff_of(id).tension > 0.0 { GIVE.0 } else { GIVE.1 } * 4.0;
            let force = own.min(mass) * speed * speed / (2.0 * give) * (0.25 / far).min(1.0).powi(2);
            let holds: f64 = s.links.iter().map(|l| l.strength).sum();
            if force <= holds && speed > 2.5 && self.scene.stuff_of(id).stiff > 0.0 {
                // Its joints hold, but wood under a heavy fall breaks across.
                let m = (s.low + s.high) * 0.5;
                let load = mass.min(own * 6.0) * speed * (0.5 / far).min(1.0);
                self.blows.push(Blow { solid: id, at: m - s.at, push: self.loose.bodies[n].way_to_built(v3(0.0, load, 0.0)), shatter: false, lost: None });
                continue;
            }
            if force > holds {
                self.scene.cut_loose(id);
                broken = true;
            }
        }
        if broken {
            self.let_go(&[], Some(n));
        }
    }

    /// Keeps the number of loose things bearable: the smallest ones that lie
    /// still are cleared away first.
    fn tidy(&mut self) {
        let b = &self.loose.bodies;
        let (mut still, mut awake) = (vec![], vec![]);
        for i in (0..b.len()).filter(|&i| b[i].alive && b[i].group == 0) {
            if b[i].asleep { still.push(i) } else { awake.push(i) }
        }
        let many = (still.len() + awake.len()).saturating_sub(MOST_BODIES);
        // Furniture that is only nudged does not count.
        let busy = awake.iter().filter(|&&i| !b[i].keep).count().saturating_sub(MOST_AWAKE);
        if many == 0 && busy == 0 {
            return;
        }
        for list in [&mut still, &mut awake] {
            list.retain(|&i| b[i].mass < 2.0 && !b[i].keep);
            list.sort_by(|&i, &j| b[i].mass.total_cmp(&b[j].mass));
        }
        // Too much moves: only fewer moving things help. Too much in all: those
        // that lie still go first.
        still.truncate(many);
        awake.truncate(busy.max(many - still.len()));
        for i in still.into_iter().chain(awake) {
            self.loose.bodies[i].alive = false;
            for p in std::mem::take(&mut self.loose.bodies[i].parts) {
                self.vanish(SolidId(p as usize));
            }
        }
    }

    /// The first solid on a line, big loose ones included.
    pub fn look(&self, from: V3, way: V3, most: f64) -> Option<(f64, SolidId)> {
        self.look_past(from, way, most, 0)
    }

    /// The same, but this group of bodies is not in the way.
    pub fn look_past(&self, from: V3, way: V3, most: f64, group: u32) -> Option<(f64, SolidId)> {
        let mut best = self.scene.look(from, way, most);
        for b in self.loose.bodies.iter().filter(|b| b.alive && b.reach > if b.group != 0 { 0.1 } else { 0.25 } && (group == 0 || b.group != group)) {
            let t = (b.at - from).dot(way).max(0.0);
            if t - b.reach > best.map_or(most, |b| b.0) || (from + way * t - b.at).length() > b.reach {
                continue;
            }
            let (a, z) = (b.to_built(from), b.to_built(from + way * most));
            let way_there = b.way_to_built(way);
            for &p in &b.parts {
                let id = SolidId(p as usize);
                let s = &self.scene.solids[id.0];
                // Most parts of a big thing are nowhere near the line.
                let (m, size) = ((s.low + s.high) * 0.5, (s.high - s.low).length() * 0.5);
                let beside = m - a - way_there * (m - a).dot(way_there);
                if s.liquid_of.is_some() || beside.dot(beside) > size * size + 1e-6 {
                    continue;
                }
                for q in self.scene.pieces(id) {
                    if let Some((f, _)) = q.within(a - s.at, z - s.at) {
                        if best.map_or(true, |b| f * most < b.0) {
                            best = Some((f * most, id));
                        }
                    }
                }
            }
        }
        best
    }

    /// Where a point of a solid is now, and which way something of it points.
    pub fn now_at(&self, solid: SolidId, built: V3, way: V3) -> (V3, V3) {
        match self.scene.solids[solid.0].body {
            Some(b) => (self.loose.bodies[b].to_world(built), self.loose.bodies[b].table.of(way)),
            None => (built, way),
        }
    }
}

pub(crate) fn area(c: &[V3]) -> f64 {
    (1..c.len() - 1).fold(ZERO, |s, i| s + (c[i] - c[0]).cross(c[i + 1] - c[0])).length()
}
