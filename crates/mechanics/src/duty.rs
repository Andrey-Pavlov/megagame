//! Teams that look after things by themselves. News of trouble takes a while to
//! reach them: quickly by radio, slowly when somebody has to run. After that
//! they go where hands are missing, the nearest first, and do not all crowd
//! into one place. An order from above only spares them the wait.
//!
//! The times are estimates.

/// How news gets out of a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// Somebody there calls by radio.
    Radio,
    /// Nobody can speak, but an alarm on a panel still works.
    Panel,
    /// The lines are dead, so somebody runs or shouts.
    Runner,
    /// Nobody there and no lines: found by chance.
    Chance,
}

impl Reach {
    pub fn new(awake: bool, lines: bool) -> Reach {
        match (awake, lines) { (true, true) => Reach::Radio, (false, true) => Reach::Panel, (true, false) => Reach::Runner, _ => Reach::Chance }
    }

    /// Seconds until the team knows.
    pub fn takes(self) -> f64 {
        match self { Reach::Radio => 8.0, Reach::Panel => 12.0, Reach::Runner => 25.0, Reach::Chance => 60.0 }
    }
}

/// Seconds of way that a place counts as farther when all but the last pair of hands are there,
/// and when somebody has been told to go elsewhere first.
const CROWD: f64 = 10.0;
const LATER: f64 = 20.0;

/// What one team has heard, per place.
#[derive(Clone, Debug, Default)]
pub struct News {
    /// 0 nothing yet, 1 they know.
    heard: Vec<f64>,
}

impl News {
    /// Call this again and again for every place, with the seconds since the last time.
    pub fn look(&mut self, place: usize, trouble: bool, reach: Reach, seconds: f64) {
        if self.heard.len() <= place {
            self.heard.resize(place + 1, 0.0);
        }
        self.heard[place] = if trouble { (self.heard[place] + seconds / reach.takes()).min(1.0) } else { 0.0 };
    }

    pub fn known(&self, place: usize) -> bool {
        self.heard.get(place).is_some_and(|h| *h >= 1.0)
    }
}

/// Places that still need people, with the seconds of way that each one counts as
/// farther. Every entry: place, hands that it needs, hands that are there, and
/// whether an order says that it goes first.
pub fn goals(places: &[(u32, usize, usize, bool)]) -> Vec<(u32, f64)> {
    let ordered = places.iter().any(|p| p.3 && p.2 < p.1);
    places.iter().filter(|p| p.2 < p.1).map(|p| (p.0, CROWD * p.2 as f64 / p.1 as f64 + if ordered && !p.3 { LATER } else { 0.0 })).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A team hears of trouble soon by radio, later from a runner, and forgets it when it is over.
    #[test]
    fn news_travels_at_the_speed_of_its_way() {
        let after = |reach: Reach, seconds: f64| {
            let mut n = News::default();
            (0..(seconds / 0.5) as usize).for_each(|_| n.look(3, true, reach, 0.5));
            n
        };
        assert!(after(Reach::Radio, 9.0).known(3) && !after(Reach::Radio, 6.0).known(3));
        assert!(!after(Reach::Runner, 9.0).known(3) && after(Reach::Runner, 26.0).known(3));
        let mut n = after(Reach::Radio, 9.0);
        n.look(3, false, Reach::Radio, 0.5);
        assert!(!n.known(3) && !n.known(7));
        assert!(Reach::new(true, true).takes() < Reach::new(false, false).takes());
    }

    /// Nobody goes where enough people are, a place with helpers counts as farther than one without, and an order comes first.
    #[test]
    fn hands_go_where_they_are_missing() {
        let g = goals(&[(1, 2, 2, false), (2, 2, 1, false), (3, 2, 0, false)]);
        assert_eq!(g.iter().map(|g| g.0).collect::<Vec<_>>(), [2, 3]);
        assert!(g[0].1 > g[1].1);
        let g = goals(&[(1, 2, 0, false), (2, 2, 1, true)]);
        assert!(g[0].1 > g[1].1);
    }
}
