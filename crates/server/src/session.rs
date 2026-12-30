//! Turns lines of text into commands, and changes in the world into lines of
//! text. The list of messages is in protocol/messages.txt.

use sim::{
    content::Content, BlockId, Command, EventKind, Flight, MaterialId, ProjectileId, WeaponId, World,
};

/// Never catch up more than this much time or this many steps at once. The rest
/// is dropped, so a slow PC gets slower motion, not bigger steps.
const MOST_SECONDS: f64 = 0.05;
const MOST_STEPS: u32 = 8_000;
const MOST_BLOCKS: usize = 20;

pub struct Session {
    pub world: World,
    material: MaterialId,
    weapon: WeaponId,
    times_slower: f64,
    paused: bool,
    owed: f64,
    /// The last line sent for each slice of each block.
    sent_slices: Vec<Vec<String>>,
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
        let numbers: Option<Vec<f64>> =
            words.map(|w| w.parse::<f64>().ok().filter(|v| v.is_finite())).collect();
        let Some(numbers) = numbers else { return };
        match (name, &numbers[..]) {
            ("clear", []) => {
                self.world.command(Command::Clear);
                self.owed = 0.0;
                self.sent_events = 0;
                self.sent_clock.clear();
                self.sent_slices.clear();
                *out += "clear\n";
            }
            ("add_block", &[distance, thickness]) if self.world.blocks.len() < MOST_BLOCKS => {
                self.world.command(Command::AddBlock { material: self.material, thickness, distance });
                if let Some(b) = self.world.blocks.last() {
                    let id = self.world.blocks.len() - 1;
                    self.sent_slices.push(vec![String::new(); b.slices.len()]);
                    *out += &format!(
                        "block {id} {:.4} {:.4} {} {}\n",
                        b.distance, b.thickness, sim::SLICE, sim::BLOCK_HEIGHT
                    );
                }
            }
            ("fire", &[block, wobble, at]) if block >= 0.0 => {
                let block = BlockId(block as usize);
                self.world.command(Command::Fire { weapon: self.weapon, block, wobble, at });
            }
            ("pace", &[slower]) => self.times_slower = slower.clamp(1.0, 100_000.0),
            ("pause", &[on]) => self.paused = on != 0.0,
            _ => {}
        }
    }

    /// Let real time pass, then report only what changed.
    pub fn advance(&mut self, seconds: f64, out: &mut String) {
        if self.world.awake() && !self.paused {
            self.owed = (self.owed + seconds).min(MOST_SECONDS);
            let mut left = MOST_STEPS;
            while self.world.awake() {
                let slower = if self.world.impact() { self.times_slower } else { 1.0 };
                let cost = self.world.next_step() as f64 * sim::STEP * slower;
                if cost > self.owed {
                    break;
                }
                if left == 0 {
                    self.owed = 0.0;
                    break;
                }
                left -= 1;
                self.owed -= cost;
                self.world.step();
            }
        }
        let slow = self.world.impact() && self.times_slower > 1.0;
        let clock =
            format!("clock {:.7} {} {}\n", self.world.time(), self.world.awake() as u8, slow as u8);
        if clock != self.sent_clock {
            for (i, p) in self.world.projectiles.iter().enumerate() {
                let id = ProjectileId(i);
                let flight = match p.flight {
                    Flight::Waiting => continue,
                    Flight::Flying => "flying",
                    Flight::Stopped => "stopped",
                    Flight::Gone => "gone",
                };
                let (tilt, speed, energy) =
                    (self.world.tilt(id), self.world.speed(id), self.world.energy(id));
                *out += &format!(
                    "bullet {} {:.5} {:.5} {:.4} {tilt:.4} {speed:.2} {energy:.2} {flight}\n",
                    p.target.0, p.at.x, p.at.y, p.angle
                );
            }
            for (b, block) in self.world.blocks.iter().enumerate() {
                for (i, s) in block.slices.iter().enumerate().filter(|(_, s)| s.energy > 0.0) {
                    let line = format!(
                        "slice {b} {i} {:.5} {:.5} {:.5} {:.5} {:.3}\n",
                        s.centre, s.radius(), s.cut, s.widest, s.energy
                    );
                    if line != self.sent_slices[b][i] {
                        *out += &line;
                        self.sent_slices[b][i] = line;
                    }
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
                "event {kind} {} {:.7} {:.4} {:.1} {:.1}\n",
                e.block.map_or(-1, |b| b.0 as i64), e.time, e.depth, e.speed, e.energy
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
        for line in ["clear", "add_block 100 0.5", "add_block 0.5 0.3", slower, "fire 0 0.0035 0",
            "fire 1 0.02 0.1"] {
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
        for name in ["clear", "block", "clock", "bullet", "slice", "event"] {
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

    /// In real time, a bullet from 1 km needs about 3 seconds to arrive on screen.
    #[test]
    fn flight_plays_in_real_time() {
        let (mut s, mut out) = (session(), String::new());
        for line in ["clear", "add_block 1000 0.5", "pace 1000", "fire 0 0.0035 0"] {
            s.receive(line, &mut out);
        }
        let mut seconds = 0.0;
        while !s.world.impact() {
            s.advance(1.0 / 60.0, &mut out);
            seconds += 1.0 / 60.0;
        }
        assert!((2.8..3.0).contains(&seconds), "{seconds}");
    }

    /// Paused means nothing moves, and nonsense from a client is ignored.
    #[test]
    fn pause_and_nonsense() {
        let (mut s, mut out) = (session(), String::new());
        for line in ["fire 0 0 0", "add_block NaN 1", "add_block", "hello 1", "", "add_block 1 0.5",
            "fire 7 0 0", "fire -1 0 0", "fire 0 inf 0", "fire 0 0.01 0", "pause 1"] {
            s.receive(line, &mut out);
        }
        s.advance(10.0, &mut out);
        assert_eq!(s.world.steps, 0);
        assert_eq!((s.world.blocks.len(), s.world.projectiles.len()), (1, 1));
        s.receive("pause 0", &mut out);
        s.advance(1.0, &mut out);
        assert!(s.world.steps > 0);
    }
}
