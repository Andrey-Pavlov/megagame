//! Blood on the ground. Drops make stains, many drops in one place a pool that
//! grows, a body that is dragged or crawls leaves a smear, and whoever steps into
//! a pool leaves footprints until the soles are dry. And hands that press a wound.

use crate::{folk::UP, world::{Event, Happening, World}};
use mechanics::{math::{angle_of, sin_cos}, space::{v3, V3, ZERO}};
use std::collections::BTreeMap;

/// Millilitres in one square of the map that run together to a pool.
const POOL: f64 = 22.0;
/// So much makes a sole wet, and so much of it is left after each step.
const WETS: f64 = 9.0;
const WEARS: f64 = 0.74;
/// A body leaves one smear per this many metres.
const DRAG: f64 = 0.2;

#[derive(Default)]
pub struct Stains {
    /// Per square of the map: millilitres, where it is, and the size that was told.
    pub wet: BTreeMap<usize, (f64, V3, f64)>,
}

/// What somebody carries along of it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Soles {
    foot: [V3; 2],
    wet: [f64; 2],
    dragged: Option<V3>,
}

impl World {
    /// Blood that comes to the ground here.
    pub(crate) fn soak(&mut self, at: V3, ml: f64) {
        let Some(stuff) = self.folk.blood else { return };
        let Some(i) = self.folk.map.at(at.x, at.z) else {
            self.events.push(Event { what: Happening::Splat, at, way: UP, size: ml, stuff, solid: None });
            return;
        };
        let s = self.folk.stains.wet.entry(i).or_insert((0.0, at, 0.0));
        s.0 += ml;
        if s.0 < POOL {
            self.events.push(Event { what: Happening::Splat, at, way: UP, size: ml, stuff, solid: None });
        } else if s.0 > s.2 * 1.15 {
            s.2 = s.0;
            let (size, at) = (s.0, s.1);
            self.events.push(Event { what: Happening::Pool, at, way: UP, size, stuff, solid: None });
        }
    }

    fn wet(&self, at: V3) -> f64 {
        self.folk.map.at(at.x, at.z).and_then(|i| self.folk.stains.wet.get(&i)).map_or(0.0, |s| s.0)
    }

    /// What this one leaves behind on the way.
    pub(crate) fn leave_marks(&mut self, who: usize) {
        let Some(stuff) = self.folk.blood else { return };
        let f = &self.folk.all[who];
        let mut soles = f.soles;
        if f.limp || f.down > 0.6 {
            // The part that bleeds most is pulled over the ground.
            let worst = f.vitals.worst().map(|i| &f.vitals.bleeds[i]);
            let spot = worst.map(|b| (self.on_body(who, b.part, b.at), b.flow * (1.0 - b.inside)));
            soles.dragged = match spot.filter(|s| s.0.y < 0.7) {
                None => None,
                Some((at, flow)) => {
                    let at = v3(at.x, 0.0, at.z);
                    let old = soles.dragged.unwrap_or(at);
                    let way = at - old;
                    if way.length() > DRAG {
                        let size = (8.0 + 40.0 * flow.sqrt() + 0.1 * self.wet(old)).min(60.0);
                        if way.length() < 1.2 {
                            self.events.push(Event { what: Happening::Smear, at: old + way * 0.5, way, size, stuff, solid: None });
                        }
                        Some(at)
                    } else {
                        Some(old)
                    }
                }
            };
            soles.wet = [1.0; 2].map(|w: f64| if spot.is_some() { w } else { soles.wet[0] });
        } else {
            soles.dragged = None;
            for k in 0..2 {
                let at = f.steps.at[k];
                if !f.steps.ready() || !f.steps.stands(k) || (at - soles.foot[k]).length() < 0.12 {
                    continue;
                }
                soles.foot[k] = at;
                let high = f.body.feet.y;
                if self.wet(at) > WETS {
                    soles.wet[k] = 1.0;
                } else if soles.wet[k] > 0.12 {
                    let (s, c) = sin_cos(f.yaw);
                    self.events.push(Event { what: Happening::Print, at: v3(at.x, high, at.z), way: v3(-s, 0.0, -c), size: soles.wet[k], stuff, solid: None });
                    soles.wet[k] *= WEARS;
                }
            }
        }
        self.folk.all[who].soles = soles;
    }

    /// The wound that hands go to by themselves: an open throat, torn eyes, a belly,
    /// or else what bleeds most. Part, and place on the body as it was built.
    pub(crate) fn sore(&self, who: usize) -> Option<(usize, V3)> {
        use mechanics::vitals::Kind;
        let (f, plan) = (&self.folk.all[who], &self.folk.all[who].plan);
        let v = &f.vitals;
        if v.numb > 0.0 {
            return None;
        }
        let torn = |want: &dyn Fn(&mechanics::vitals::Organ) -> bool| plan.organs.iter().zip(&v.torn).find(|(o, t)| **t > 0.3 && v.there[o.part] && want(o)).map(|(o, _)| (o.part, (o.a + o.b) * 0.5));
        let open = |part: usize| v.bleeds.iter().any(|b| b.part == part && b.dressed < 0.5);
        if v.ails.throat > 0.3 && open(2) {
            if let Some((p, at)) = torn(&|o| o.part == 2 && matches!(o.kind, Kind::Windpipe | Kind::Vessel)) {
                return Some((p, v3(at.x * 1.6, at.y, -0.07)));
            }
        }
        if let Some(e) = torn(&|o| o.kind == Kind::Eye).filter(|_| v.felt() > 0.3) {
            return Some(e);
        }
        let hurts = v.felt() > 0.5;
        let b = v.bleeds.iter().filter(|b| v.there[b.part] && b.dressed < 0.5 && (hurts && b.flow > 0.04 || b.part == 0 && v.ails.guts > 0.15)).max_by(|a, b| a.flow.total_cmp(&b.flow))?;
        Some((b.part, b.at))
    }

    /// A reeling head does not walk where it wants to.
    pub(crate) fn reel(&self, who: usize, wish: V3) -> V3 {
        let r = self.folk.all.get(who).map_or(0.0, |f| if f.down > 0.5 { 0.0 } else { f.vitals.ails.reels });
        if r < 0.08 {
            return wish;
        }
        let t = self.time as f64 * 1e-6 + who as f64 * 3.7;
        let wave = |a: f64, b: f64| 0.7 * sin_cos(a * t).0 + 0.5 * sin_cos(b * t + 1.3).0;
        let (s, c) = sin_cos(0.9 * r * wave(1.1, 2.7));
        let turned = v3(wish.x * c - wish.z * s, wish.y, wish.x * s + wish.z * c);
        turned + v3(wave(1.7, 3.1), 0.0, wave(1.3, 3.9)) * (0.45 * r)
    }

    /// Keeps the numbers of hands on wounds: blood runs slower under them.
    pub(crate) fn press(&mut self, who: usize, part: Option<usize>, hands: f64) {
        let f = &mut self.folk.all[who];
        let hold = (0.3 + 0.25 * f.skill.training) * hands;
        for b in &mut f.vitals.bleeds {
            b.pressed = if Some(b.part) == part { hold } else { 0.0 };
        }
    }
}

/// The turn that looks along this way.
pub fn towards(way: V3) -> f64 {
    let l = way.length().max(1e-9);
    if way == ZERO { 0.0 } else { angle_of(-way.x / l, -way.z / l) }
}
