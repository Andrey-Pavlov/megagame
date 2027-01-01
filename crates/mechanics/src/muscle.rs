//! Limbs on joints, moved by muscles that are only so strong. Every limb wants to
//! be somewhere, and its muscle pulls it there. Weight, hits and the movement of
//! the body it hangs on pull as well. A strong limb follows closely, a tired one
//! sags, and one without muscles dangles. Nothing here knows about people: a crane,
//! a robot arm or a tail works the same.
//!
//! Limbs turn around their joints and can't come off them, so a joint never has a
//! gap, and a whole body costs next to nothing.

use crate::{flight::GRAVITY, space::{v3, Turn, V3, ZERO}};

/// One limb, as it was built.
#[derive(Clone, Copy, Debug)]
pub struct Limb {
    pub parent: Option<usize>,
    /// What it turns around, and the middle of its weight.
    pub joint: V3,
    pub middle: V3,
    pub mass: f64,
}

#[derive(Clone, Copy, Debug, Default)]
struct Load {
    /// Of the limb with everything that hangs on it.
    mass: f64,
    /// How hard it is to turn around its joint, when it is stretched out.
    turning: f64,
}

/// All limbs of one sort of body. Parents come before what hangs on them.
#[derive(Clone, Debug, Default)]
pub struct Frame {
    pub limbs: Vec<Limb>,
    loads: Vec<Load>,
}

impl Frame {
    pub fn new(limbs: Vec<Limb>) -> Frame {
        let hangs_on = |mut i: usize, on: usize| loop {
            if i == on {
                return true;
            }
            match limbs[i].parent {
                Some(p) => i = p,
                None => return false,
            }
        };
        let loads = (0..limbs.len()).map(|on| {
            limbs.iter().enumerate().filter(|(i, _)| hangs_on(*i, on)).fold(Load::default(), |l, (_, b)| {
                let r = b.middle - limbs[on].joint;
                // A limb is a rod rather than a point: a bit more than its middle tells.
                Load { mass: l.mass + b.mass, turning: l.turning + b.mass * (r.dot(r) * 1.25 + 0.002) }
            })
        }).collect();
        Frame { limbs, loads }
    }
}

/// How quickly a muscle corrects (1/s), and what joints rub.
const QUICK: f64 = 34.0;
const RUB: f64 = 1.6;
/// The body can jerk a limb only so hard (m/s per second).
const JERK: f64 = 80.0;

#[derive(Clone, Debug, Default)]
pub struct Muscles {
    pub turn: Vec<Turn>,
    pub spin: Vec<V3>,
    /// Where each joint is.
    pub at: Vec<V3>,
    /// How hard each muscle works: 1 is all it has.
    pub work: Vec<f64>,
    /// A muscle that was hit does not answer for a moment: 1 not at all.
    numb: Vec<f64>,
    moved: Vec<V3>,
    want: Vec<Turn>,
}

/// The turn that leads from one to the other, as an axis times an angle.
pub fn apart(from: Turn, to: Turn) -> V3 {
    let q = Turn { w: from.w, v: -from.v }.then(to);
    let v = if q.w < 0.0 { -q.v } else { q.v };
    let s = v.dot(v);
    // Two times the arc sine, good enough up to half a turn.
    v * (2.0 * (1.0 + s * (0.1667 + s * (0.075 + 0.33 * s * s))))
}

impl Muscles {
    /// Everything stands still in this pose.
    pub fn start(turn: Vec<Turn>, at: Vec<V3>) -> Muscles {
        let n = turn.len();
        Muscles { want: turn.clone(), turn, at, spin: vec![ZERO; n], work: vec![0.0; n], numb: vec![0.0; n], moved: vec![ZERO; n] }
    }

    /// The joint of this limb, where its parent carries it now.
    pub fn joint(&self, f: &Frame, i: usize) -> V3 {
        match f.limbs[i].parent {
            Some(p) => self.at[p] + self.turn[p].table().of(f.limbs[i].joint - f.limbs[p].joint),
            None => self.at[i],
        }
    }

    /// A point of a limb, given where it was built.
    pub fn point(&self, f: &Frame, i: usize, built: V3) -> V3 {
        self.at[i] + self.turn[i].table().of(built - f.limbs[i].joint)
    }

    /// One step of one limb. Call it for all, parents first. `strength` is the most
    /// its muscle can do, in newton metres. `root`: where the first joint is.
    pub fn pull(&mut self, f: &Frame, i: usize, want: Turn, strength: f64, root: Option<V3>, dt: f64) {
        let at = root.unwrap_or_else(|| self.joint(f, i));
        let moved = (at - self.at[i]) * (1.0 / dt);
        let jerk = (moved - self.moved[i]) * (1.0 / dt);
        let jerk = if jerk.length() > JERK { jerk.unit() * JERK } else { jerk };
        (self.at[i], self.moved[i]) = (at, moved);
        let load = &f.loads[i];
        // Everything beyond the joint pulls where it is now.
        let mut middle = ZERO;
        for (k, l) in f.limbs.iter().enumerate().skip(i) {
            let mut p = Some(k);
            while p.is_some_and(|p| p > i) {
                p = f.limbs[p.unwrap()].parent;
            }
            if p == Some(i) {
                // What hangs further out is found from this limb, as it was last time.
                let place = if k == i { self.turn[i].table().of(l.middle - f.limbs[i].joint) } else { self.point(f, k, l.middle) - self.at[i] };
                middle += place * (l.mass / load.mass);
            }
        }
        let weight = middle.cross((v3(0.0, -GRAVITY, 0.0) - jerk) * load.mass);
        let to = apart(self.want[i], want) * (1.0 / dt);
        let to = if to.length() > 25.0 { to.unit() * 25.0 } else { to };
        self.want[i] = want;
        let most = strength.max(0.0) * (1.0 - 0.95 * self.numb[i]);
        self.numb[i] = (self.numb[i] - dt / 0.16).max(0.0);
        let mut muscle = ((apart(self.turn[i], want) * QUICK + (to - self.spin[i]) * 2.0) * QUICK) * load.turning - weight;
        let size = muscle.length();
        if size > most {
            muscle = muscle * (most / size);
        }
        self.work[i] = if most > 0.0 { (size / most).min(1.0) } else { 0.0 };
        let limp = (1.0 - most / (30.0 * load.turning)).max(0.0);
        let old = self.spin[i];
        self.spin[i] = old * (1.0 - RUB * limp * dt) + (muscle + weight) * (dt / load.turning);
        let quick = self.spin[i].length();
        if quick > 40.0 {
            self.spin[i] = self.spin[i] * (40.0 / quick);
        }
        self.turn[i] = self.turn[i].spun(self.spin[i], dt);
    }

    /// Something hits a limb (newton seconds). It turns, and what its joint can't
    /// take goes on to the limb it hangs on. Gives what arrives at the very first.
    pub fn hit(&mut self, f: &Frame, mut i: usize, mut at: V3, mut push: V3) -> V3 {
        // Nerves need a tenth of a second and more to answer.
        self.numb[i] = (self.numb[i] + push.length() / f.loads[i].mass).min(1.0);
        loop {
            let r = at - self.at[i];
            let spin = r.cross(push) * (1.0 / f.loads[i].turning);
            self.spin[i] += spin;
            let Some(p) = f.limbs[i].parent else { return push };
            // What the limb takes up itself, its parent does not feel.
            let middle = self.point(f, i, f.limbs[i].middle) - self.at[i];
            let took = spin.cross(middle) * f.loads[i].mass;
            let took = if took.length() > push.length() { took.unit() * push.length() } else { took };
            (at, push, i) = (self.at[i], push - took, p);
        }
    }

    /// Something turns a limb, without pushing it (newton metre seconds).
    pub fn twist(&mut self, f: &Frame, i: usize, twist: V3) {
        self.spin[i] += twist * (1.0 / f.loads[i].turning);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::PI;

    /// An arm of two parts that hangs down from a shoulder.
    fn arm() -> (Frame, Muscles) {
        let f = Frame::new(vec![
            Limb { parent: None, joint: ZERO, middle: v3(0.0, -0.14, 0.0), mass: 2.2 },
            Limb { parent: Some(0), joint: v3(0.0, -0.29, 0.0), middle: v3(0.0, -0.45, 0.0), mass: 1.6 },
        ]);
        let m = Muscles::start(vec![Turn::NONE; 2], vec![ZERO, v3(0.0, -0.29, 0.0)]);
        (f, m)
    }

    fn run(f: &Frame, m: &mut Muscles, want: Turn, strength: f64, seconds: f64) {
        for _ in 0..(seconds / 0.004) as usize {
            m.pull(f, 0, want, strength, Some(ZERO), 0.004);
            m.pull(f, 1, want, strength, None, 0.004);
        }
    }

    fn hand(f: &Frame, m: &Muscles) -> V3 {
        m.point(f, 1, v3(0.0, -0.6, 0.0))
    }

    /// Strong muscles hold an arm straight out. With a tenth of that strength it
    /// sags, and without any it swings down and hangs.
    #[test]
    fn a_weak_arm_sags() {
        let out = Turn::about(v3(1.0, 0.0, 0.0), PI / 2.0);
        let ends = |strength: f64| {
            let (f, mut m) = arm();
            run(&f, &mut m, out, 80.0, 1.0);
            assert!(hand(&f, &m).y.abs() < 0.01 && hand(&f, &m).length() > 0.59, "{:?}", hand(&f, &m));
            run(&f, &mut m, out, strength, 8.0);
            (hand(&f, &m).y, m.spin[0].length())
        };
        assert!(ends(80.0).0.abs() < 0.01);
        let (weak, none) = (ends(5.0), ends(0.0));
        assert!(weak.0 < -0.2 && weak.0 > -0.58, "{weak:?}");
        assert!(none.0 < -0.59 && none.1 < 0.3, "{none:?}");
    }

    /// A bullet through the forearm flicks it away; the muscles bring it back in
    /// under half a second. A hanging arm swings when its owner starts to run.
    #[test]
    fn hits_flick_a_limb_away() {
        let out = Turn::about(v3(1.0, 0.0, 0.0), PI / 2.0);
        let (f, mut m) = arm();
        run(&f, &mut m, out, 80.0, 1.0);
        let before = hand(&f, &m);
        let left = m.hit(&f, 1, before * 0.9, v3(3.0, 0.0, 0.0));
        assert!(left.length() < 3.0 + 1e-9);
        let mut far = 0.0f64;
        for _ in 0..25 {
            run(&f, &mut m, out, 80.0, 0.004);
            far = far.max((hand(&f, &m) - before).length());
        }
        run(&f, &mut m, out, 80.0, 0.4);
        assert!(far > 0.03 && (hand(&f, &m) - before).length() < 0.02, "{far} {:?}", hand(&f, &m) - before);
        let (f, mut m) = arm();
        let mut back = 0.0f64;
        for k in 0..100 {
            let t = k as f64 * 0.004;
            m.pull(&f, 0, Turn::NONE, 0.0, Some(v3(4.0 * t * t, 0.0, 0.0)), 0.004);
            m.pull(&f, 1, Turn::NONE, 0.0, None, 0.004);
            back = back.min(hand(&f, &m).x - m.at[0].x);
        }
        assert!(back < -0.1, "{back}");
    }
}
