//! Light bits that come off walls, panes and furniture. They are not loose bodies:
//! their whole flight is worked out once (`mechanics::flakes`).

use crate::{scene::SolidId, world::World};
use mechanics::{
    blast, chance::Chance, flakes::{Chunk, Stop}, flight::GRAVITY, pierce::{self, Piece}, space::{v3, Turn, V3, ZERO},
};

/// What is lighter than this, and broke off something, becomes a flake.
pub(crate) const LIGHT: f64 = 0.25;
/// Kilograms of one flake, about.
const FLAKE: f64 = 0.05;
/// Flights worked out per millisecond.
const PER_TICK: usize = 5;
/// How far a blast lifts flakes that lie around.
const REACH: f64 = 4.0;

fn any(luck: &mut Chance) -> V3 {
    v3(luck.next() - 0.5, luck.next() - 0.5, luck.next() - 0.5) * 2.0
}

impl World {
    /// Bits of a solid fly off as flakes, `speed` faster than it moves itself.
    /// Returns their numbers.
    pub(crate) fn flake_off(&mut self, id: SolidId, bits: &[Piece], most: usize, speed: V3, wild: f64, luck: &mut Chance) -> Vec<usize> {
        let density = self.scene.stuff_of(id).density;
        let s = &self.scene.solids[id.0];
        let stuff = self.scene.forms[s.form.0].stuff.0 as u32;
        let body = s.body.map(|b| &self.loose.bodies[b]);
        let all: f64 = bits.iter().map(|p| p.volume).sum();
        let mut out = vec![];
        for p in bits.iter().filter(|p| p.volume * density > 0.0008) {
            let middle = (p.low + p.high) * 0.5 + s.at;
            let (at, turn, own) = body.map_or((middle, Turn::NONE, ZERO), |b| (b.to_world(middle), b.turn, b.speed_at(b.to_world(middle))));
            let share = (most as f64 * p.volume / all).ceil().max(1.0) as usize;
            for c in Chunk::of(at, p.high - p.low, p.volume, turn).split(FLAKE / density, share, luck) {
                let quick = 0.4 + 1.2 * luck.next();
                out.extend(self.flakes.add(Chunk { speed: own + speed * quick + any(luck) * wild, stuff, ..c }));
            }
        }
        out
    }

    /// A corner that hit something hard breaks off, about this many cubic metres.
    pub(crate) fn crumble(&mut self, body: usize, at: V3, much: f64, speed: f64) {
        let b = &self.loose.bodies[body];
        let (spot, out) = (b.to_built(at), b.way_to_built((at - b.at).unit()));
        let gap = |p: u32| crate::hold::distance(self.scene.pieces(SolidId(p as usize)), spot - self.scene.solids[p as usize].at).0;
        let near = b.parts.iter().take(12).map(|&p| (gap(p), p)).min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let Some((_, p)) = near.filter(|n| n.0 < 0.03) else { return };
        let id = SolidId(p as usize);
        if self.scene.pieces(id).len() > 40 || self.scene.solids[p as usize].wall_of.is_some() {
            return;
        }
        let mut luck = Chance::new(self.time ^ (p as u64) << 20);
        let d = mechanics::math::cube_root(much);
        let tool = pierce::crater(spot - self.scene.solids[p as usize].at + out * (0.3 * d), out, 1.3 * d, 1.6 * d, 6, &mut luck);
        let (mut pieces, mut bits) = (self.scene.pieces(id).to_vec(), vec![]);
        if pierce::cut_out(&mut pieces, &tool, 8e-9, &mut bits).is_some() && !pieces.is_empty() {
            self.scene.reshape(id, pieces);
            self.touch_up(id);
            self.flake_off(id, &bits, 8, v3(0.0, speed * 0.4, 0.0), speed, &mut luck);
        }
    }

    /// Where a flake on its way from a to b is stopped.
    fn flake_hits(&self, a: V3, b: V3) -> Option<Stop> {
        let floor = mechanics::loose::Place::floor(&self.scene, b.x, b.z);
        let ground = (b.y < floor).then(|| Stop { part: ((a.y - floor) / (a.y - b.y).max(1e-9)).clamp(0.0, 1.0), normal: v3(0.0, 1.0, 0.0), on: None, shakes: false });
        let (way, far) = ((b - a).unit(), (b - a).length());
        let Some((d, id)) = self.look(a, way, far * ground.map_or(1.0, |g| g.part)) else { return ground };
        let s = &self.scene.solids[id.0];
        let (at, turned) = (a + way * d, s.body.map(|n| &self.loose.bodies[n]));
        let (built, there) = turned.map_or((at, way), |b| (b.to_built(at), b.way_to_built(way)));
        let normal = pierce::facing(self.scene.pieces(id), built - s.at, there);
        Some(Stop { part: d / far.max(1e-9), normal: turned.map_or(normal, |b| b.table.of(normal)), on: Some(id.0 as u32), shakes: s.owner.is_some() })
    }

    /// Once per millisecond.
    pub(crate) fn fly_flakes(&mut self) {
        let now = self.time as f64 * 1e-6;
        if self.time % 100_000 == 0 {
            // What they lay on is gone, or moves.
            for i in 0..self.flakes.all.len() {
                let f = &self.flakes.all[i];
                let Some(on) = f.on.filter(|_| now > f.began + f.ends) else { continue };
                let s = &self.scene.solids[on as usize];
                if s.gone || s.body.is_some_and(|b| !self.loose.bodies[b].asleep && self.loose.bodies[b].speed.length() > 0.2) {
                    self.flakes.stir(i, v3(0.0, 0.3, 0.0), GRAVITY);
                }
            }
        }
        if self.flakes.idle() {
            return;
        }
        let mut flakes = std::mem::take(&mut self.flakes);
        flakes.launch(PER_TICK, now, GRAVITY, |a, b| self.flake_hits(a, b), &mut Chance::new(self.time ^ 0xf1a));
        self.flakes = flakes;
    }

    /// A blast lifts the flakes that lie around it.
    pub(crate) fn blow_flakes(&mut self, from: V3, charge: f64) {
        let now = self.time as f64 * 1e-6;
        let mut luck = Chance::new(self.time ^ 0xb10);
        for i in 0..self.flakes.all.len() {
            let f = &self.flakes.all[i];
            let at = f.arcs.last().unwrap().at;
            let far = (at - from).length();
            if far < REACH && now > f.began + f.ends {
                let c = &f.chunk;
                let quick = blast::shove(charge, far.max(0.3)) * c.size.x * c.size.z * 0.5 / (c.bulk() * self.scene.stuff[c.stuff as usize].density).max(1e-4);
                let way = ((at - from).unit() + v3(0.0, 0.6, 0.0) + any(&mut luck) * 0.3).unit();
                if quick > 0.5 {
                    self.flakes.stir(i, way * quick.min(11.0), GRAVITY);
                }
            }
        }
    }
}
