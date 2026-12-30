//! Things that people put in or over a hole to keep gas in: a metal plate, foam
//! that hardens, or a balloon. Whether it holds follows from the size of the
//! hole, the pressure on it, how well it was put there, heat and time.
//!
//! That patches seal small holes by hand was tested by Ockels and others (SAE
//! paper 941593, holes up to 10 cm2). Foam that hardens in seconds does not
//! exist yet: the strengths are estimates.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stuff {
    Plate,
    Foam,
    Balloon,
}

#[derive(Clone, Copy, Debug)]
pub struct Plug {
    pub stuff: Stuff,
    /// Half the width of the hole, metres.
    pub radius: f64,
    /// How well it was put there, 0 to 1.
    pub care: f64,
    /// Seconds since somebody began.
    pub age: f64,
}

/// Pascal at which hard foam lets go of metal, how deep it fills a hole, and seconds until it is hard.
const GRIPS: f64 = 1e5;
const DEEP: f64 = 0.06;
const HARDENS: f64 = 4.0;
/// Newton that a metre of the balloon's cloth stands.
const CLOTH: f64 = 1.4e4;
/// Pascal that a clamped plate stands over a hole of a metre wide.
const PLATE: f64 = 6e4;

impl Plug {
    /// The most pressure that it stands now.
    pub fn stands(&self) -> f64 {
        let r = self.radius.max(1e-3);
        match self.stuff {
            // Glued along the rim: a wide hole pushes harder than its rim can hold.
            Stuff::Foam => GRIPS * 2.0 * DEEP / r * (0.3 + 0.7 * self.care) * (self.age / HARDENS).min(1.0),
            // Sharp edges cut into the cloth of a careless one.
            Stuff::Balloon => 2.0 * CLOTH / r * (0.25 + 0.75 * self.care),
            Stuff::Plate => PLATE / r * (0.4 + 0.6 * self.care),
        }
    }

    pub fn holds(&self, pressure: f64, kelvin: f64) -> bool {
        let melts = match self.stuff { Stuff::Foam => 480.0, Stuff::Balloon => 430.0, Stuff::Plate => 1200.0 };
        pressure < self.stands() && kelvin < melts
    }

    /// Seconds of work before it closes the hole, for somebody practised.
    pub fn takes(stuff: Stuff, plate: f64) -> f64 {
        match stuff { Stuff::Plate => plate, Stuff::Foam => 0.5 * plate, Stuff::Balloon => 0.25 * plate }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hard foam holds in a hole like a fist and is blown out of one like a
    /// bucket, or out of any when it is still soft. A balloon closes the bucket.
    #[test]
    fn size_and_time_decide() {
        let plug = |stuff, radius, age| Plug { stuff, radius, care: 0.8, age };
        assert!(plug(Stuff::Foam, 0.05, 4.0).holds(1e5, 293.0));
        assert!(!plug(Stuff::Foam, 0.05, 0.4).holds(1e5, 293.0) && !plug(Stuff::Foam, 0.15, 9.0).holds(1e5, 293.0));
        assert!(plug(Stuff::Balloon, 0.15, 1.0).holds(1e5, 293.0) && !plug(Stuff::Balloon, 0.4, 1.0).holds(1e5, 293.0));
        assert!(!plug(Stuff::Balloon, 0.15, 1.0).holds(1e5, 600.0));
        let careless = Plug { care: 0.0, ..plug(Stuff::Balloon, 0.15, 1.0) };
        assert!(!careless.holds(1e5, 293.0));
    }
}
