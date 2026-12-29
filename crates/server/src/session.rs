//! Turns lines of text into commands, and changes in the world into lines of
//! text. The list of messages is in protocol/messages.txt.

use sim::{content::Content, Command, EventKind, Flight, MaterialId, ProjectileId, WeaponId, World};

/// Never catch up more than this many steps at once. The rest is dropped, so
/// a slow PC gets slower motion, not bigger steps.
const MOST_STEPS: f64 = 2000.0;

pub struct Session {
    pub world: World,
    material: MaterialId,
    weapon: WeaponId,
    times_slower: f64,
    paused: bool,
    owed: f64,
    sent_slices: Vec<String>,
    sent_events: usize,
    sent_clock: String,
}

impl Session {
    pub fn new(content: Content) -> Result<Session, String> {
        let world = World::new(content)?;
        Ok(Session {
            material: world.content.material_id("ballistic gel")?,
            weapon: world.content.weapon_id("ak-103")?,
            world,
            times_slower: 1000.0,
            paused: false,
            owed: 0.0,
            sent_slices: vec![],
            sent_events: 0,
            sent_clock: String::new(),
        })
    }

    /// Carry out one line from the client. Unknown or broken lines do nothing.
    pub fn receive(&mut self, line: &str, out: &mut String) {
        let mut words = line.split_whitespace();
        let name = words.next().unwrap_or("");
        let value = words.next().and_then(|w| w.parse::<f64>().ok()).filter(|v| v.is_finite());
        let Some(value) = value else { return };
        match name {
            "new_block" => {
                self.world.command(Command::NewBlock { material: self.material, thickness: value });
                self.owed = 0.0;
                self.sent_events = 0;
                self.sent_clock.clear();
                self.sent_slices = vec![String::new(); self.world.block.slices.len()];
                let t = self.world.block.thickness;
                *out += &format!("block {t:.4} {} {}\n", sim::SLICE, sim::MUZZLE_GAP);
            }
            "fire" => self.world.command(Command::Fire { weapon: self.weapon, wobble: value }),
            "pace" => self.times_slower = value.clamp(1.0, 100_000.0),
            "pause" => self.paused = value != 0.0,
            _ => {}
        }
    }

    /// Let real time pass, then report only what changed.
    pub fn advance(&mut self, seconds: f64, out: &mut String) {
        if self.world.awake() && !self.paused {
            self.owed = (self.owed + seconds / self.times_slower / sim::STEP).min(MOST_STEPS);
            while self.owed >= 1.0 {
                self.world.step();
                self.owed -= 1.0;
            }
        }
        let clock = format!("clock {:.7} {}\n", self.world.time(), self.world.awake() as u8);
        if clock != self.sent_clock {
            for (i, p) in self.world.projectiles.iter().enumerate() {
                let id = ProjectileId(i);
                let flight = match p.flight {
                    Flight::Flying => "flying",
                    Flight::Stopped => "stopped",
                    Flight::Gone => "gone",
                };
                let (tilt, speed, energy) =
                    (self.world.tilt(id), self.world.speed(id), self.world.energy(id));
                *out += &format!(
                    "bullet {:.5} {:.5} {:.4} {tilt:.4} {speed:.2} {energy:.2} {flight}\n",
                    p.x, p.y, p.angle
                );
            }
            for (i, s) in self.world.block.slices.iter().enumerate() {
                let line = format!(
                    "slice {i} {:.5} {:.5} {:.5} {:.5} {:.3}\n",
                    s.centre, s.radius(), s.cut, s.widest, s.energy
                );
                if s.energy > 0.0 && line != self.sent_slices[i] {
                    *out += &line;
                    self.sent_slices[i] = line;
                }
            }
            *out += &clock;
            self.sent_clock = clock;
        }
        for e in &self.world.events[self.sent_events..] {
            let kind = match e.kind {
                EventKind::Fired => "fired",
                EventKind::EnteredBlock => "entered_block",
                EventKind::StartedTumbling => "started_tumbling",
                EventKind::TurnedSideways => "turned_sideways",
                EventKind::LeftBlock => "left_block",
                EventKind::StoppedInBlock => "stopped_in_block",
                EventKind::BlockSettled => "block_settled",
                EventKind::Refused => "refused",
            };
            *out += &format!(
                "event {kind} {:.7} {:.4} {:.1} {:.1}\n",
                e.time, e.depth, e.speed, e.energy
            );
        }
        self.sent_events = self.world.events.len();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> Session {
        let c = Content::load(
            include_str!("../../../content/materials.txt"),
            include_str!("../../../content/ammo.txt"),
            include_str!("../../../content/weapons.txt"),
        );
        Session::new(c.unwrap()).unwrap()
    }

    fn play(frame: f64, slower: &str) -> (Session, String) {
        let (mut s, mut out) = (session(), String::new());
        for line in ["new_block 0.5", slower, "fire 0.0035"] {
            s.receive(line, &mut out);
        }
        s.advance(frame, &mut out);
        while s.world.awake() {
            s.advance(frame, &mut out);
        }
        (s, out)
    }

    /// Every line sent matches the message list in protocol/messages.txt.
    #[test]
    fn messages_match_the_list() {
        let list = include_str!("../../../protocol/messages.txt");
        let sizes: Vec<(&str, usize)> = list
            .lines()
            .filter_map(|l| l.strip_prefix("down "))
            .map(|l| (l.split(' ').next().unwrap(), l.split(' ').count()))
            .collect();
        let (_, out) = play(1.0 / 60.0, "pace 1000");
        for line in out.lines() {
            let name = line.split(' ').next().unwrap();
            let size = sizes.iter().find(|(n, _)| *n == name).expect(name).1;
            assert_eq!(line.split(' ').count(), size, "{line}");
        }
        for name in ["block", "clock", "bullet", "slice", "event"] {
            assert!(out.lines().any(|l| l.starts_with(name)), "never sent {name}");
        }
    }

    /// Slow motion and a stuttering PC never change the outcome of a shot.
    #[test]
    fn slow_motion_does_not_change_the_result() {
        let normal = play(1.0 / 60.0, "pace 1000").0.world.fingerprint();
        assert_eq!(normal, play(1.0 / 7.0, "pace 1000").0.world.fingerprint());
        assert_eq!(normal, play(1.0 / 60.0, "pace 4000").0.world.fingerprint());
        assert_eq!(normal, play(5.0, "pace 1").0.world.fingerprint());
    }

    /// Paused means nothing moves, and nonsense from a client is ignored.
    #[test]
    fn pause_and_nonsense() {
        let (mut s, mut out) = (session(), String::new());
        for line in ["fire 0", "new_block NaN", "new_block", "hello 1", "", "new_block 0.5",
            "fire inf", "fire 0.01", "pause 1"] {
            s.receive(line, &mut out);
        }
        s.advance(10.0, &mut out);
        assert_eq!(s.world.steps, 0);
        s.receive("pause 0", &mut out);
        s.advance(1.0, &mut out);
        assert!(s.world.steps > 0);
    }
}
