//! Things that bend, stay bent and snap: joints with weight, held together by
//! springy bars. Works for vehicles, masts, cranes, pipes or ship hulls.

use crate::space::{V3, ZERO};

#[derive(Clone, Copy, Debug)]
pub struct Joint {
    pub at: V3,
    pub speed: V3,
    pub push: V3,
    pub mass: f64,
    /// Lies still with everything around it: it neither moves nor costs time.
    pub held: bool,
}

/// How a bar behaves. Forces in newton, the rest are shares of its length.
#[derive(Clone, Copy, Debug)]
pub struct BarKind {
    /// Newton per metre of stretch, for a bar one metre long.
    pub stiffness: f64,
    /// 0 = rings forever, 1 = stops at once.
    pub damping: f64,
    /// Stretch or squeeze it survives without staying bent.
    pub springs_back: f64,
    /// Lasting change of length at which it snaps.
    pub snaps: f64,
    /// How much stronger it gets while it is being bent.
    pub hardens: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Bar {
    pub a: u32,
    pub b: u32,
    pub kind: u8,
    pub made: f64,
    pub rest: f64,
    pub force_per_metre: f64,
    pub damp: f64,
    pub snapped: bool,
}

impl Bar {
    /// Lasting change of length, as a share.
    pub fn bent(&self) -> f64 {
        (self.rest - self.made).abs() / self.made
    }
}

#[derive(Clone, Debug, Default)]
pub struct Frame {
    pub joints: Vec<Joint>,
    pub bars: Vec<Bar>,
    pub kinds: Vec<BarKind>,
    pub snapped: usize,
}

impl Frame {
    pub fn add_joint(&mut self, at: V3, mass: f64) -> u32 {
        self.joints.push(Joint { at, speed: ZERO, push: ZERO, mass, held: false });
        self.joints.len() as u32 - 1
    }

    /// Joint masses must be final, because the damping depends on them.
    pub fn add_bar(&mut self, a: u32, b: u32, kind: u8) {
        let (p, q) = (&self.joints[a as usize], &self.joints[b as usize]);
        let made = (p.at - q.at).length();
        let k = self.kinds[kind as usize];
        let force_per_metre = k.stiffness / made;
        let both = p.mass * q.mass / (p.mass + q.mass);
        let damp = 2.0 * k.damping * (force_per_metre * both).sqrt();
        self.bars.push(Bar { a, b, kind, made, rest: made, force_per_metre, damp, snapped: false });
    }

    /// Adds the pull of every bar, and lets overloaded bars bend or snap.
    pub fn pull(&mut self) {
        for bar in &mut self.bars {
            if bar.snapped {
                continue;
            }
            let (a, b) = (&self.joints[bar.a as usize], &self.joints[bar.b as usize]);
            if a.held && b.held {
                continue;
            }
            let line = b.at - a.at;
            let length = line.length().max(1e-6);
            let way = line * (1.0 / length);
            let kind = &self.kinds[bar.kind as usize];
            let mut stretch = length - bar.rest;
            // Bending it more only makes it stronger, so this is the least it holds.
            if stretch.abs() > kind.springs_back * bar.made && stretch.abs() > kind.springs_back * bar.made * (1.0 + kind.hardens * bar.bent()) {
                let limit = kind.springs_back * bar.made * (1.0 + kind.hardens * bar.bent());
                bar.rest += stretch - limit.copysign(stretch);
                stretch = limit.copysign(stretch);
                if bar.bent() > kind.snaps {
                    bar.snapped = true;
                    self.snapped += 1;
                    continue;
                }
            }
            let pull = way * (bar.force_per_metre * stretch + bar.damp * (b.speed - a.speed).dot(way));
            self.joints[bar.a as usize].push += pull;
            self.joints[bar.b as usize].push -= pull;
        }
    }

    pub fn go(&mut self, gravity: f64, dt: f64) {
        for j in &mut self.joints {
            if j.held {
                j.push = ZERO;
                continue;
            }
            j.speed += j.push * (dt / j.mass);
            j.speed.y -= gravity * dt;
            j.at += j.speed * dt;
            j.push = ZERO;
        }
    }

    pub fn mass(&self) -> f64 {
        self.joints.iter().map(|j| j.mass).sum()
    }

    /// Centre of weight, average speed and spin (radians per second).
    pub fn motion(&self) -> (V3, V3, V3) {
        use crate::space::M3;
        let m = self.mass();
        let (mut at, mut speed) = (ZERO, ZERO);
        for j in &self.joints {
            at += j.at * (j.mass / m);
            speed += j.speed * (j.mass / m);
        }
        let (mut weight, mut turning) = (M3::NONE, ZERO);
        for j in &self.joints {
            let r = j.at - at;
            weight = weight.plus(M3::turning_weight(j.mass, r));
            turning += r.cross(j.speed - speed) * j.mass;
        }
        (at, speed, weight.undo().of(turning))
    }

    /// Movement energy left when the common movement is taken out.
    pub fn energy(&self) -> f64 {
        self.joints.iter().map(|j| 0.5 * j.mass * j.speed.dot(j.speed)).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space::v3;

    fn squeeze(by: f64) -> Bar {
        let mut f = Frame::default();
        f.kinds.push(BarKind { stiffness: 1e6, damping: 0.3, springs_back: 0.01, snaps: 0.3, hardens: 2.0 });
        let (a, b) = (f.add_joint(ZERO, 5.0), f.add_joint(v3(1.0, 0.0, 0.0), 5.0));
        f.add_bar(a, b, 0);
        f.joints[1].at.x -= by;
        f.pull();
        for _ in 0..4000 {
            f.go(0.0, 0.0002);
            f.pull();
        }
        f.bars[0]
    }

    /// A small squeeze springs back, a big one leaves a dent, a huge one snaps the bar.
    #[test]
    fn bends_then_snaps() {
        assert_eq!(squeeze(0.005).bent(), 0.0);
        let dented = squeeze(0.1);
        assert!(dented.bent() > 0.05 && !dented.snapped);
        assert!(squeeze(0.5).snapped);
    }
}
