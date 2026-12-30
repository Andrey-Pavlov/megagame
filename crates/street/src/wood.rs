//! Wood in the scene: blows bend it between its supports. It swings back, stays
//! bent a little, or breaks into jagged ends and splinters.

use crate::{fall::{Blow, SPECK}, scene::SolidId, world::{Event, Happening, World}};
use mechanics::{chance::Chance, pierce::{self, Piece}, space::{V3, ZERO}, timber::{self, Beam, Grain}};

pub const BEND_TICK: u64 = 2_000;
/// More than this at once cannot be followed by eye; the rest breaks at once.
const MOST: usize = 24;
/// Things with more damage than this only break, they do not bend.
const PIECES: usize = 70;

/// One part that is bending. Lengths are measured along its grain.
pub struct Strain {
    pub solid: SolidId,
    base: Vec<Piece>,
    grain: Grain,
    way: V3,
    ends: (f64, f64, f64),
    free: (bool, bool),
    /// How far it is bent now, how fast, and how far it can go.
    pub bent: f64,
    quick: f64,
    most: f64,
    /// Turns of its swing per second, times two pi.
    swing: f64,
    shown: f64,
    /// It has stretched too far to become straight again.
    stays: f64,
}

impl World {
    pub fn bending(&self) -> usize {
        self.strained.len()
    }

    /// Boards that lie side by side bend together: they do not support each other.
    fn beside(&self, other: SolidId, grain: Grain) -> bool {
        self.scene.stuff_of(other).stiff > 0.0
            && Grain::of(&self.scene.forms[self.scene.solids[other.0].form.0].pieces).along.dot(grain.along).abs() > 0.97
    }

    /// Lets wood take this blow by bending. False: it cannot, so the blow has
    /// to do its work in another way.
    pub(crate) fn strain(&mut self, b: &Blow) -> bool {
        let m = self.scene.stuff_of(b.solid);
        if m.stiff <= 0.0 || m.tears <= 0.0 || b.shatter || b.push == ZERO {
            return false;
        }
        let (density, stiff, tears, o) = (m.density, m.stiff, m.tears, self.scene.solids[b.solid.0].at);
        if let Some(s) = self.strained.iter_mut().find(|s| s.solid == b.solid) {
            // It is bending already: this comes on top.
            let mass = s.base.iter().map(|p| p.shape.volume()).sum::<f64>() * density * 0.45;
            s.quick += b.push.dot(s.way) / mass;
            return true;
        }
        let pieces = self.scene.pieces(b.solid);
        let grain = Grain::of(&self.scene.forms[self.scene.solids[b.solid.0].form.0].pieces);
        let push = b.push - grain.along * b.push.dot(grain.along);
        let way = push.unit();
        let (low, high) = timber::extent(pieces, grain.along);
        let at = grain.along.dot(b.at).clamp(low, high);
        // The supports nearest to the blow on both sides.
        let links = &self.scene.solids[b.solid.0].links;
        let mut from = (f64::MIN, true);
        let mut to = (f64::MAX, true);
        for l in links.iter().filter(|l| !self.beside(l.to, grain)) {
            let s = grain.along.dot(l.here - o);
            if s < at - 0.04 { from = (from.0.max(s), false) }
            if s > at + 0.04 { to = (to.0.min(s), false) }
        }
        let held = !links.is_empty();
        let (from, to) = ((from.0.max(low), from.1 && held), (to.0.min(high), to.1 && held));
        let span = to.0 - from.0;
        let thick = timber::extent(pieces, way);
        let across = timber::extent(pieces, grain.along.cross(way));
        let beam = Beam { span, thick: thick.1 - thick.0, wide: across.1 - across.0, density, stiff, tears };
        // Short thick blocks do not bend.
        if from.1 && to.1 || span < 5.0 * beam.thick || beam.thick < 0.002 || span < 0.15 {
            return false;
        }
        let bends = beam.bends(push.length());
        let most = beam.most().min(0.35 * span);
        if held {
            // Do the joints give way before the wood does?
            let holds: f64 = links.iter().map(|l| l.strength).sum();
            if beam.spring() * bends.min(most) > holds {
                return false;
            }
        }
        if bends < 0.25 * most {
            // It only trembles. Loose things still have to be thrown.
            return held;
        }
        let quick = push.length() / beam.moving();
        if !held || self.strained.len() >= MOST || pieces.len() > PIECES {
            if bends > most {
                self.snaps.push((b.solid, b.at, way * quick.min(20.0)));
            }
            return held;
        }
        let peak = if from.1 { from.0 } else if to.1 { to.0 } else { at.clamp(from.0 + 0.2 * span, to.0 - 0.2 * span) };
        self.strained.push(Strain {
            solid: b.solid, base: pieces.to_vec(), grain, way, ends: (from.0, peak, to.0), free: (from.1, to.1),
            bent: 0.0, quick: quick.min(60.0), most, swing: (beam.spring() / beam.moving()).sqrt(), shown: 0.0, stays: 0.0,
        });
        true
    }

    pub(crate) fn bend_wood(&mut self) {
        let dt = BEND_TICK as f64 * 1e-6;
        let mut all = std::mem::take(&mut self.strained);
        all.retain_mut(|s| {
            let solid = &self.scene.solids[s.solid.0];
            if solid.gone || solid.body.is_some() || self.scene.pieces(s.solid).len() > PIECES * 4 {
                return false;
            }
            // Followed exactly, however stiff it is, and it calms down quickly.
            let (sin, cos) = mechanics::math::sin_cos(s.swing * dt);
            let off = s.bent - s.stays;
            let calm = 1.0 - 9.0 * dt;
            let was = s.bent;
            s.bent = s.stays + (off * cos + s.quick / s.swing * sin) * calm;
            s.quick = (s.quick * cos - off * s.swing * sin) * calm;
            let furthest = (s.quick / s.swing).hypot(s.bent - s.stays);
            let over = s.bent.abs() > s.most || (was.abs() + s.bent.abs()) * 0.5 > s.most * 0.98 || s.swing * dt > 1.0 && furthest > s.most;
            if over {
                let bent = timber::bend(&s.base, s.grain.along, s.ends, s.way * (s.most * 0.55), s.free);
                self.scene.reshape(s.solid, bent);
                let spot = s.grain.along * s.ends.1;
                let quick = furthest * s.swing;
                self.snaps.push((s.solid, spot, s.way * quick.min(20.0)));
                return false;
            }
            if s.stays == 0.0 && furthest > 0.6 * s.most {
                // Some fibres have torn: it will not be straight again.
                s.stays = 0.3 * furthest * s.quick.signum();
            }
            let calm = furthest < 0.04 * s.most;
            if (s.bent - s.shown).abs() > (0.08 * s.most).max(0.002) || calm {
                s.shown = if calm { s.stays } else { s.bent };
                let bent = timber::bend(&s.base, s.grain.along, s.ends, s.way * s.shown, s.free);
                self.scene.reshape(s.solid, if s.shown == 0.0 { s.base.clone() } else { bent });
                self.touch_up(s.solid);
            }
            if calm && s.stays != 0.0 {
                self.blows.push(Blow { solid: s.solid, at: ZERO, push: ZERO, shatter: false });
            }
            !calm
        });
        all.append(&mut self.strained);
        self.strained = all;
        for _ in 0..3 {
            let Some((solid, at, speed)) = self.snaps.pop() else { break };
            self.snap(solid, at, speed);
        }
        self.settle_all();
    }

    /// Breaks wood across: two jagged ends, and splinters that fly off.
    pub(crate) fn snap(&mut self, solid: SolidId, at: V3, speed: V3) {
        let s = &self.scene.solids[solid.0];
        if s.gone {
            return;
        }
        let (body, o, low, high) = (s.body, s.at, s.low, s.high);
        let density = self.scene.stuff_of(solid).density;
        let grain = Grain::of(&self.scene.forms[s.form.0].pieces);
        let stuff = self.scene.forms[s.form.0].stuff;
        let pieces = self.scene.pieces(solid).to_vec();
        let ends = timber::extent(&pieces, grain.along);
        if ends.1 - ends.0 < 0.12 {
            return;
        }
        let mut luck = Chance::new((solid.0 as u64) << 20 ^ self.time ^ 0x77);
        // The nails to the boards beside it tear out around the break.
        let near = |l: &crate::scene::Link| (grain.along.dot(l.here - o) - grain.along.dot(at)).abs() < 0.7;
        let torn: Vec<SolidId> = self.scene.solids[solid.0].links.iter().filter(|l| near(l) && self.beside(l.to, grain)).map(|l| l.to).collect();
        self.scene.solids[solid.0].links.retain(|l| !(torn.contains(&l.to) && near(l)));
        for t in torn {
            self.scene.solids[t.0].links.retain(|l| l.to != solid || (grain.along.dot(l.there - o) - grain.along.dot(at)).abs() >= 0.7);
        }
        let mut parts = timber::snap(pieces, grain, at, &mut luck);
        parts.retain(|p| !p.is_empty());
        let mass = |p: &[Piece]| p.iter().map(|p| p.shape.volume()).sum::<f64>() * density;
        let Some(first) = (0..parts.len()).max_by(|&a, &b| mass(&parts[a]).total_cmp(&mass(&parts[b]))) else { return };
        parts.swap(0, first);
        let mut now = vec![solid];
        let mut free = vec![];
        for (i, p) in parts.drain(..).enumerate() {
            // What came off inside an end crumbles away with it.
            let groups = pierce::islands(&p, false);
            for (k, g) in groups.iter().enumerate() {
                let bits: Vec<Piece> = g.iter().map(|&n| p[n].clone()).collect();
                if i == 0 && k == 0 {
                    self.scene.reshape(solid, bits);
                } else if mass(&bits) > SPECK * 0.6 {
                    let id = self.new_solid(solid, bits);
                    now.push(id);
                    if k > 0 || i > 1 {
                        free.push(id);
                    }
                }
            }
        }
        self.touch_up(solid);
        let others = self.scene.hold_again(solid, &now);
        for &f in &free {
            self.scene.cut_loose(f);
        }
        let middle = at + o;
        let pushes = now.iter().map(|&n| {
            let m = self.scene.weigh(n).mass;
            let share = if free.contains(&n) { 0.6 + 0.8 * luck.next() } else { 0.25 };
            let aside = (grain.along * (luck.next() - 0.5) + grain.flat * (luck.next() - 0.5)) * 0.5 * speed.length();
            let s = &self.scene.solids[n.0];
            (n, middle.max(s.low).min(s.high), (speed + aside) * (m * share))
        }).collect();
        let spot = body.map_or(middle, |b| self.loose.bodies[b].to_world(middle));
        self.events.push(Event { what: Happening::Chips, at: spot, way: speed.unit(), size: 90.0, stuff, solid: Some(solid) });
        self.dust(stuff, spot, speed.unit(), 6e-6);
        self.settle_down(now, others, pushes, body, low, high);
    }
}
