//! Spent bullets stay in what stopped them: they go along when it moves, and
//! drop when the material around them is gone.

use crate::{hold::nearer, scene::{BulletId, SolidId}, world::World};
use mechanics::{flight::GRAVITY, space::{v3, V3}};

const MOST: usize = 200;
const HELD: f64 = 0.016;

pub(crate) struct Resting {
    bullet: BulletId,
    /// What it sits in or lies on, and where that was built. None: it falls.
    on: Option<(SolidId, V3, V3)>,
    speed: f64,
    still: bool,
}

impl World {
    fn holder(&self, at: V3, reach: f64) -> Option<SolidId> {
        let e = v3(reach, reach, reach);
        let mut near = vec![];
        self.scene.in_box(at - e, at + e, &mut near);
        for n in self.loose.near(at - e, at + e) {
            near.extend(self.loose.bodies[n].parts.iter().copied());
        }
        near.into_iter().map(|i| SolidId(i as usize))
            .filter(|s| !self.scene.solids[s.0].gone && self.scene.solids[s.0].liquid_of.is_none())
            .find(|s| self.gap_to(*s, at) < reach)
    }

    fn gap_to(&self, id: SolidId, at: V3) -> f64 {
        let s = &self.scene.solids[id.0];
        let built = s.body.map_or(at, |b| self.loose.bodies[b].to_built(at));
        nearer(self.scene.pieces(id), built - s.at, 2.0 * HELD).0
    }

    fn stay(&self, id: SolidId, at: V3, axis: V3) -> (SolidId, V3, V3) {
        match self.scene.solids[id.0].body.map(|b| &self.loose.bodies[b]) {
            Some(b) => (id, b.to_built(at), b.way_to_built(axis)),
            None => (id, at, axis),
        }
    }

    pub(crate) fn come_to_rest(&mut self, bullet: BulletId) {
        self.resting.push(Resting { bullet, on: None, speed: 0.0, still: false });
        if self.resting.len() > MOST {
            self.resting.remove(0);
        }
    }

    pub(crate) fn follow_bullets(&mut self, dt: f64) {
        let mut all = std::mem::take(&mut self.resting);
        let look = self.time % 100_000 == 0;
        for r in &mut all {
            let t = self.bullets[r.bullet.0].t;
            let (mut at, mut axis) = (t.at, t.axis);
            if r.still && at.y < 0.01 && r.on.is_none() {
                continue;
            }
            if let Some((id, a, w)) = r.on {
                if !self.scene.solids[id.0].gone {
                    (at, axis) = self.now_at(id, a, w);
                }
                if (look || self.scene.solids[id.0].gone) && self.gap_to(id, at) > HELD {
                    r.on = self.holder(at, HELD).map(|n| self.stay(n, at, axis));
                    r.speed = 0.0;
                }
            } else if r.speed == 0.0 {
                // Just stopped, or just let go.
                r.on = self.holder(at, HELD).map(|n| self.stay(n, at, axis));
                r.speed = 1e-6;
                r.still = r.on.is_none() && at.y < 0.01;
            } else {
                r.speed += GRAVITY * dt;
                let step = r.speed * dt;
                let below = self.look(at, v3(0.0, -1.0, 0.0), step + 0.004);
                if let Some((far, id)) = below {
                    at.y -= (far - 0.004).max(0.0);
                    axis = v3(axis.x + 1e-3, 0.0, axis.z).unit();
                    r.on = Some(self.stay(id, at, axis));
                } else {
                    at.y -= step;
                    if at.y < 0.004 {
                        at.y = 0.004;
                        axis = v3(axis.x + 1e-3, 0.0, axis.z).unit();
                        r.still = true;
                    }
                }
            }
            let b = &mut self.bullets[r.bullet.0];
            if (b.t.at - at).length() > 1e-4 || (b.t.axis - axis).length() > 1e-3 {
                (b.t.at, b.t.axis) = (at, axis);
                b.dent.follow(axis);
                self.shifted.push(r.bullet);
            }
        }
        self.resting = all;
    }
}

impl World {
    /// For tests: what a spent bullet sits in, or that it falls or lies still.
    pub fn sits_in(&self, bullet: BulletId) -> String {
        self.resting.iter().find(|r| r.bullet == bullet).map_or("not resting".into(), |r| match r.on {
            Some((id, ..)) => {
                let s = &self.scene.solids[id.0];
                format!("{} gone {} body {:?} gap {:.3}", s.name, s.gone, s.body, self.gap_to(id, self.bullets[bullet.0].t.at))
            }
            None => format!("nothing, speed {:.2}, still {}", r.speed, r.still),
        })
    }
}
