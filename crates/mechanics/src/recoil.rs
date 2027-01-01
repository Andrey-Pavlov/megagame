//! A kicking tool held by a person: a rifle, a nail gun, a fire hose. The kick
//! pushes the tool, the arms push back like springs, and the arms push the body.

/// How the tool is built and held. Lengths in metres, masses in kilograms.
#[derive(Clone, Copy, Debug)]
pub struct Hold {
    pub mass: f64,
    /// Resistance of tool and arms to turning around the shoulder.
    pub inertia: f64,
    /// How far the kick acts above and beside the shoulder.
    pub above: f64,
    pub beside: f64,
    /// How stiff the arms and the body are, as natural swings (radians per second).
    pub arms: f64,
    pub body: f64,
    pub body_inertia: f64,
}

/// One direction: tool relative to the body, and the body itself.
#[derive(Clone, Copy, Debug, Default)]
struct Swing {
    tool: f64,
    tool_rate: f64,
    body: f64,
    body_rate: f64,
}

const ARM_DAMPING: f64 = 0.65;
const BODY_DAMPING: f64 = 0.9;

impl Swing {
    fn step(&mut self, h: &Hold, firm: f64, dt: f64) {
        let w = h.arms * firm;
        let pull = -h.inertia * (w * w * self.tool + 2.0 * ARM_DAMPING * w * self.tool_rate);
        let b = h.body * firm;
        self.tool_rate += pull / h.inertia * dt;
        self.body_rate += (-pull / h.body_inertia
            - b * b * self.body
            - 2.0 * BODY_DAMPING * b * self.body_rate) * dt;
        self.tool += self.tool_rate * dt;
        self.body += self.body_rate * dt;
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Recoil {
    up: Swing,
    side: Swing,
    back: f64,
    back_rate: f64,
}

impl Recoil {
    /// A push backwards along the barrel, in newton seconds.
    pub fn kick(&mut self, h: &Hold, push: f64) {
        self.up.tool_rate += push * h.above / h.inertia;
        self.side.tool_rate += push * h.beside / h.inertia;
        self.back_rate += push / h.mass;
    }

    /// `firm`: 1 standing, more when crouched or braced.
    /// Something turns the tool in the hands (newton metre seconds).
    pub fn shove(&mut self, h: &Hold, up: f64, side: f64) {
        self.up.tool_rate += up / h.inertia;
        self.side.tool_rate += side / h.inertia;
    }

    pub fn step(&mut self, h: &Hold, firm: f64, dt: f64) {
        self.up.step(h, firm, dt);
        self.side.step(h, firm, dt);
        let w = 1.6 * h.arms * firm;
        self.back_rate -= (w * w * self.back + 2.0 * 0.8 * w * self.back_rate) * dt;
        self.back += self.back_rate * dt;
    }

    /// Up and sideways angle of the tool, and how far it moved back.
    pub fn tool(&self) -> (f64, f64, f64) {
        (self.up.tool + self.up.body, self.side.tool + self.side.body, self.back)
    }

    /// Up and sideways angle of the person's upper body.
    pub fn body(&self) -> (f64, f64) {
        (self.up.body, self.side.body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOLD: Hold = Hold {
        mass: 6.0, inertia: 0.9, above: 0.045, beside: 0.01, arms: 11.0, body: 3.5, body_inertia: 6.0,
    };

    fn highest(kicks: usize) -> f64 {
        let (mut r, mut top) = (Recoil::default(), 0.0f64);
        for ms in 0..3000 {
            if ms % 100 == 0 && ms / 100 < kicks {
                r.kick(&HOLD, 6.7);
            }
            r.step(&HOLD, 1.0, 1e-3);
            top = top.max(r.tool().0);
        }
        assert!(r.tool().0.abs() < 1e-3, "it did not come back");
        top
    }

    /// One shot lifts the muzzle about a degree and it comes back down. A burst
    /// climbs clearly higher.
    #[test]
    fn a_burst_climbs() {
        let (one, ten) = (highest(1), highest(10));
        assert!((0.008..0.03).contains(&one), "{one}");
        assert!(ten > 1.6 * one, "{one} {ten}");
    }
}
