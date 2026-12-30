//! The space ships and the can for the screen. The messages are listed in
//! protocol/messages.txt.

use crate::wire::{floats, ids};
use mechanics::compartments::NORMAL;
use mechanics::governor::Governor;
use mechanics::crew::State;
use mechanics::evacuate::Berth;
use ships::rescue::{self, Order, Outcome, Rescue};
use ships::{Content, Kind, Start, World};
use std::sync::mpsc::{channel, Receiver};
use std::fmt::Write;
use std::time::Instant;

/// Share of the time that this program may calculate. The rest is for sending.
const SHARE: f64 = 0.7;
/// The screen gets a new picture this often and slides in between.
const PICTURE: f64 = 0.03;
/// A can bursts in a thousandth of a second, so its normal pace is this slow.
const CAN_PACE: f64 = 1.0 / 2500.0;

pub struct ShipsSession {
    content: Content,
    pub world: Option<World>,
    governor: Governor,
    normal: f64,
    slower: f64,
    paused: bool,
    ticks: Option<f64>,
    since_picture: f64,
    sent_torn: Vec<usize>,
    sent_events: usize,
    sent_holes: usize,
    sent_bursts: usize,
    /// The game "save the ship", and how it began.
    game: Option<(Rescue, Start)>,
    over: bool,
    /// The built-in computer gives the orders, to show how it works.
    adviser: bool,
    /// The player wants less slow motion.
    hurry: bool,
    cables_seen: usize,
    alone: Option<Receiver<Outcome>>,
}

fn word(kind: Kind) -> &'static str {
    match kind {
        Kind::Hit => "hit",
        Kind::Breached => "loses_air",
        Kind::NoAir => "no_air_left",
        Kind::Fire => "fire",
        Kind::FireOut => "fire_out",
        Kind::Blast => "explosion",
        Kind::Crushed => "crushed",
        Kind::Split => "breaks_apart",
        Kind::PowerCut => "cable_cut",
        Kind::NoPower => "no_power",
        Kind::FuelLeak => "fuel_pipe_cut",
        Kind::EngineStopped => "engine_stops",
        Kind::ReactorHot => "reactor_loses_cooling",
        Kind::ReactorOff => "reactor_shuts_down",
        Kind::TankTorn => "tank_torn_open",
        Kind::DoorsClosed => "doors_closed",
        Kind::DoorsOpened => "doors_opened",
        Kind::BreaksLoose => "machine_breaks_loose",
        Kind::Overboard => "sucked_out",
        Kind::Bursts => "drum_bursts",
        Kind::PersonLost => "person_lost",
        Kind::Pierced => "pierced",
        Kind::ShellBursts => "shell_explodes",
        Kind::ComputerStops => "computer_stops",
        Kind::NoComputer => "no_computer",
        Kind::Alarm => "alarm",
        Kind::PodLeaves => "pod_leaves",
        Kind::PodLost => "pod_lost",
    }
}

/// Seconds since the hit, and how many times slower the game then runs. The
/// player is a computer that decides in hundredths of a second: at 40 times
/// slower that is about as long as a person needs to click. Later less is needed.
const PACE: [(f64, f64); 6] = [(0.0, 40.0), (0.6, 40.0), (2.0, 12.0), (5.0, 5.0), (9.0, 2.0), (14.0, 1.0)];

fn game_pace(world: &World, hurry: bool) -> f64 {
    if world.cruising {
        return if hurry { 1.0 } else { 3.0 };
    }
    let since = world.time() - world.first_hit;
    let after = PACE.partition_point(|p| p.0 <= since).max(1);
    let (a, b) = (PACE[after - 1], PACE.get(after).copied().unwrap_or(PACE[after - 1]));
    let pace = a.1 + (b.1 - a.1) * ((since - a.0) / (b.0 - a.0).max(1e-9)).clamp(0.0, 1.0);
    if hurry { (pace / 5.0).max(1.0) } else { pace }
}

/// who: 0 is the player, 1 the same crash without anybody helping.
fn tell_ending(who: u8, o: Outcome, out: &mut String) {
    let _ = writeln!(out, "ending {who} {} {} {} {:.3} {} {:.0} {}", o.people, o.with_air, o.lost, o.air, o.engine as u8, o.score, o.escaped);
}

impl ShipsSession {
    pub fn new(content: Content) -> ShipsSession {
        ShipsSession {
            content, world: None, governor: Governor::new(0.001, SHARE), normal: 1.0, slower: 1.0, paused: false,
            ticks: None, since_picture: 0.0, sent_torn: vec![], sent_events: 0, sent_holes: 0, sent_bursts: 0,
            game: None, over: false, adviser: false, hurry: false, cables_seen: usize::MAX, alone: None,
        }
    }

    fn begin(&mut self, world: Result<World, String>, what: &str, normal: f64, out: &mut String) {
        let world = match world {
            Ok(w) => w,
            Err(problem) => {
                let _ = writeln!(out, "problem {}", problem.replace(' ', "_"));
                return;
            }
        };
        self.governor = Governor::new(world.dt, SHARE);
        self.normal = normal;
        self.paused = false;
        (self.game, self.over, self.alone) = (None, false, None);
        (self.sent_events, self.sent_holes, self.sent_bursts) = (0, 0, 0);
        self.cables_seen = usize::MAX;
        self.sent_torn = vec![0; world.ships.len()];
        let _ = writeln!(out, "begin {what} {} {}", world.ships.len(), world.dt);
        for (n, k) in self.content.items.iter().enumerate() {
            let [r, g, b] = k.colour;
            let _ = writeln!(out, "item {n} {} {} {} {} {r} {g} {b}", k.name.replace(' ', "_"), k.size.x, k.size.y, k.size.z);
        }
        for (i, s) in world.ships.iter().enumerate() {
            let b = &s.built;
            for (r, (space, kind)) in b.spaces.iter().zip(&s.kinds).enumerate() {
                let list = &space.squares;
                let (mut low, mut high) = ([usize::MAX; 3], [0; 3]);
                for q in list {
                    for a in 0..3 {
                        low[a] = low[a].min(q[a]);
                        high[a] = high[a].max(q[a] + 1);
                    }
                }
                if list.is_empty() {
                    (low, high) = ([0; 3], [1; 3]);
                }
                let mid = |a: usize| (low[a] + high[a]) as f64 / 2.0;
                let long = |a: usize| (high[a] - low[a]) as f64;
                let _ = writeln!(out, "room {i} {r} {} {} {} {} {} {} {} {} {}", kind.name.replace(' ', "_"), kind.kind,
                    kind.is_tank() as u8, mid(0), mid(1), mid(2), long(0), long(1), long(2));
            }
            let plates = ids(b.shell.plates.iter().flat_map(|p| p.corners));
            let looks = ids(b.shell.plates.iter().enumerate().flat_map(|(n, p)| {
                [p.metal as u32, b.parts[n] as u32, b.sides[n][0].min(65535), b.sides[n][1].min(65535)]
            }));
            let homes = floats(s.homes.iter().flat_map(|h| h.array()));
            let _ = writeln!(out, "hull {i} {plates} {looks} {homes}");
            let _ = writeln!(out, "stowed {i} {}", floats(s.thing_homes.iter().flat_map(|h| h.array())));
        }
        *out += "built\n";
        self.world = Some(world);
        self.report(out);
    }

    pub fn advance(&mut self, seconds: f64, out: &mut String) {
        if let Some(outcome) = self.alone.as_ref().and_then(|a| a.try_recv().ok()) {
            self.alone = None;
            tell_ending(1, outcome, out);
        }
        let Some(world) = &mut self.world else { return };
        if self.paused || self.over {
            return;
        }
        let slower = self.game.as_ref().map_or(self.slower, |_| self.slower.max(game_pace(world, self.hurry)));
        let wanted = self.normal / slower;
        let steps = match &mut self.ticks {
            Some(t) => (std::mem::take(t) * wanted / world.dt).round() as usize,
            None => self.governor.steps(seconds, wanted),
        };
        let begin = Instant::now();
        let most = 1.5 * SHARE * seconds.clamp(0.01, 0.05);
        let mut done = 0;
        for _ in 0..steps {
            world.step();
            done += 1;
            if let Some((game, _)) = &mut self.game {
                game.step(world);
                if self.adviser && !world.cruising && world.steps % 100 == 0 {
                    if let Some(order) = game.advice(world) {
                        game.order(world, order);
                    }
                }
                if game.left(world) <= 0.0 {
                    self.over = true;
                    break;
                }
            }
            if self.ticks.is_none() && begin.elapsed().as_secs_f64() > most {
                self.governor.drop_rest();
                break;
            }
        }
        self.governor.took(done, begin.elapsed().as_secs_f64());
        self.since_picture += seconds;
        if (self.ticks.is_none() && self.since_picture >= PICTURE) || (self.ticks.is_some() && done > 0) {
            self.since_picture = 0.0;
            self.report(out);
        }
        if self.over {
            self.report(out);
        }
        if let (true, Some((game, start)), Some(world)) = (self.over, &self.game, &self.world) {
            tell_ending(0, game.outcome(world), out);
            // The game stands still now, so there is time to find out what
            // would have happened without the player.
            if let Ok(fresh) = World::new(&self.content, *start) {
                let (send, receive) = channel();
                self.alone = Some(receive);
                let (ship, seconds) = (game.ship, world.time() - world.first_hit);
                std::thread::spawn(move || send.send(rescue::without_help(fresh, ship, seconds)));
            }
        }
    }

    /// What the player of the game can see and do.
    fn controls(&self, out: &mut String) {
        let (Some((game, _)), Some(world)) = (&self.game, &self.world) else { return };
        let s = &world.ships[game.ship];
        let mut people = vec![[0.0; 2]; s.kinds.len()];
        for b in s.crew.iter().filter(|b| !b.lost()) {
            if let Some(p) = people.get_mut(s.things[b.thing as usize].room as usize) {
                p[(b.state != State::Well) as usize] += 1.0;
            }
        }
        let rooms = floats((0..s.kinds.len() as u32).flat_map(|r| {
            let flags = s.sealed(r) as u8 + 2 * s.hatches[r as usize] as u8 + 4 * game.can(world, Order::Doors(r)) as u8 + 8 * game.can(world, Order::Hatch(r)) as u8 + 16 * s.obeys[r as usize] as u8
                + 32 * s.moving(s.doors_of(r).map(|d| d.0)) as u8;
            let [well, bad] = people[r as usize];
            [well, bad, flags as f64]
        }));
        let walls = floats(s.walls.iter().enumerate().flat_map(|(n, x)| [*x as f64, s.parted(n) as u8 as f64 * if s.moving(s.through(n)) { 0.5 } else { 1.0 }, game.can(world, Order::Bulkhead(n as u32)) as u8 as f64]));
        let o = game.outcome(world);
        let _ = writeln!(out, "controls {} {} {:.2} {} {} {} {} {} {} {} {} {} {} {rooms} {walls}", game.ship, game.waiting.len(), game.left(world), o.with_air, o.lost, o.people, s.valves_shut as u8,
            o.escaped, s.crew.iter().filter(|b| b.pod.is_some() && b.state == State::Well).count(), s.alarm as u8,
            s.crew.iter().filter(|b| b.pod.is_none() && !b.lost() && s.things[b.thing as usize].room == mechanics::compartments::OUTSIDE).count(),
            floats(s.lockers.iter().flat_map(|l| [s.things[l.0 as usize].room as f64, l.1 as f64])),
            floats(s.computers.iter().flat_map(|c| [c.room as f64, c.works as u8 as f64, c.battery])));
    }

    fn report(&mut self, out: &mut String) {
        let Some(world) = &mut self.world else { return };
        for (i, s) in world.ships.iter_mut().enumerate() {
            let shell = &mut s.built.shell;
            if !shell.changed.is_empty() {
                let mut list = std::mem::take(&mut shell.changed);
                list.sort_unstable();
                list.dedup();
                let _ = writeln!(out, "corners {i} {}", ids(list.iter().flat_map(|p| {
                    let c = shell.plates[*p as usize].corners;
                    [*p, c[0], c[1], c[2], c[3]]
                })));
            }
            let torn = &shell.torn[self.sent_torn[i]..];
            if !torn.is_empty() {
                let _ = writeln!(out, "torn {i} {}", floats(torn.iter().flat_map(|t| {
                    [t.plate as f64, t.time].into_iter().chain(t.corners.into_iter().flat_map(|c| c.array()))
                        .chain(t.speed.array()).chain(t.spin.array()).chain([t.part])
                })));
                self.sent_torn[i] = shell.torn.len();
            }
            let count = shell.joints.len();
            let empty = (256 - count % 256) % 256 * 3;
            let _ = writeln!(out, "joints {i} {count} {}", floats(shell.joints.iter().flat_map(|j| j.at.array()).chain((0..empty).map(|_| 0.0))));
            let _ = writeln!(out, "rooms {i} {}", floats(s.rooms.rooms.iter().enumerate().flat_map(|(r, m)| {
                [m.pressure() / NORMAL, m.oxygen_share(), m.heat, m.fire / 1e6, m.smoke / m.free(), s.powered[r] as u8 as f64, m.filled(), m.volume / m.built]
            })));
            let first = s.thing_homes.len();
            let _ = writeln!(out, "things {i} {}", floats(s.things.iter().enumerate().flat_map(|(n, t)| {
                // What burst is drawn as a strip of its wall.
                let scrap = n >= first || t.half.z < 0.2 * t.half.x;
                [t.at.x, t.at.y, t.at.z, t.kind as f64 + if scrap { 0.5 } else { 0.0 }, t.turn.v.x, t.turn.v.y, t.turn.v.z, t.turn.w]
            })));
            let _ = writeln!(out, "streams {i} {}", floats(s.jets.iter().flat_map(|j| {
                [j.at.x, j.at.y, j.at.z, j.way.x, j.way.y, j.way.z, j.flow, j.what as f64]
            })));
            let _ = writeln!(out, "ship {i} {:.3} {:.3} {:.3} {:.0} {} {} {} {:.1} {}", s.air(), s.tank("fuel"), s.tank("water"),
                s.reactor_heat, s.reactor_on as u8, s.engine_runs as u8, s.pieces.iter().filter(|p| **p > 0.08).count(), s.velocity().length(), s.overboard);
        }
        self.controls(out);
        let Some(world) = &mut self.world else { return };
        let target = world.target();
        let cables = world.ships[target].cables();
        let state = cables.iter().enumerate().map(|(n, c)| (n + 1) * c[6] as usize).sum();
        if state != self.cables_seen && !cables.is_empty() {
            self.cables_seen = state;
            let _ = writeln!(out, "cables {target} {}", floats(cables.into_iter().flatten()));
        }
        let _ = writeln!(out, "pods {}", floats(world.ships.iter().flat_map(|s| &s.pods).flat_map(|p| {
            let state = match p.berth { Berth::Docked => 0.0, Berth::Away => 1.0, Berth::Lost => 2.0 };
            [p.at.x, p.at.y, p.at.z, p.way.x, p.way.y, p.way.z, p.speed.x, p.speed.y, p.speed.z, state, p.aboard.len() as f64, p.seats as f64]
        })));
        let k = &world.ships[target].strike;
        let _ = writeln!(out, "rocks {}", floats(k.rocks.iter().flat_map(|r| {
            [r.at.x, r.at.y, r.at.z, r.radius, r.speed.x, r.speed.y, r.speed.z, r.turn.x, r.turn.y, r.turn.z]
        })));
        let _ = writeln!(out, "shots {}", floats(k.shots.iter().flat_map(|s| {
            [s.at.x, s.at.y, s.at.z, s.wide, s.speed.x, s.speed.y, s.speed.z, if s.splinter { 2.0 } else if s.charge > 0.0 { 1.0 } else { 0.0 }]
        })));
        if k.holes.len() > self.sent_holes {
            let _ = writeln!(out, "holes {target} {}", floats(k.holes[self.sent_holes..].iter().flat_map(|h| [h.plate as f64, h.u, h.v, h.radius, h.time])));
            self.sent_holes = k.holes.len();
        }
        if k.bursts.len() > self.sent_bursts {
            let _ = writeln!(out, "bursts {}", floats(k.bursts[self.sent_bursts..].iter().flat_map(|b| [b.at.x, b.at.y, b.at.z, b.charge])));
            self.sent_bursts = k.bursts.len();
        }
        let hot = &mut world.touch.hot;
        hot.sort_by(|a, b| b.2.total_cmp(&a.2));
        let _ = writeln!(out, "sparks {}", floats(hot.iter().take(16).flat_map(|(at, v, w)| [at.x, at.y, at.z, v.x, v.y, v.z, *w])));
        for e in &world.events[self.sent_events..] {
            let _ = writeln!(out, "tell {} {} {} {:.6} {:.2}", e.ship, word(e.kind), e.room.map_or(-1, |r| r as i64), e.time, e.value);
        }
        self.sent_events = world.events.len();
        let slower = self.game.as_ref().map_or(self.slower, |_| self.slower.max(game_pace(world, self.hurry)));
        let limited = self.ticks.is_none() && self.governor.pace() < 0.9 * self.normal / slower;
        let pace = if self.ticks.is_some() { 1.0 / slower } else { self.governor.pace() / self.normal };
        let _ = writeln!(out, "tempo {:.6} {pace:.4} {} {:.4} {}", world.time(), limited as u8, self.governor.cost(), world.touch.contacts);
    }
}

impl crate::Scene for ShipsSession {
    fn receive(&mut self, line: &str, out: &mut String) {
        let mut words = line.split_whitespace();
        let name = words.next().unwrap_or("");
        let numbers: Option<Vec<f64>> = words.map(|w| w.parse::<f64>().ok().filter(|v| v.is_finite())).collect();
        match (name, numbers.as_deref()) {
            ("ships", Some(&[speed, other_speed, angle, aim, height, fine])) => {
                let start = Start { speed, other_speed, angle: angle.clamp(-7.0, 7.0), aim, height, fine: fine as usize, attack: None };
                let world = World::new(&self.content, start);
                self.begin(world, "ships", 1.0, out);
            }
            ("save_ship", Some(&[speed, other_speed, angle, aim, height, fine])) => {
                let start = Start { speed, other_speed, angle: angle.clamp(-7.0, 7.0), aim, height, fine: fine as usize, attack: None };
                let world = World::new(&self.content, start);
                self.begin(world, "game", 1.0, out);
                self.game = Some((Rescue::new(1), start));
                self.report(out);
            }
            ("attack", Some(&[which, level, other_speed, angle, aim, height, fine, game])) => {
                let attack = Some((which.max(0.0) as usize, level.max(0.0) as usize));
                let start = Start { speed: 0.0, other_speed, angle: angle.clamp(-7.0, 7.0), aim, height, fine: fine as usize, attack };
                let world = World::new(&self.content, start);
                let ready = world.is_ok();
                self.begin(world, if game != 0.0 { "game" } else { "ships" }, 1.0, out);
                if ready && game != 0.0 {
                    self.game = Some((Rescue::new(0), start));
                    self.report(out);
                }
            }
            ("order", Some(&[what, which])) => {
                let which = which.max(0.0) as u32;
                let order = match what as i64 {
                    0 => Order::Bulkhead(which),
                    1 => Order::Doors(which),
                    2 => Order::Hatch(which),
                    3 => Order::FuelValve,
                    _ => Order::Abandon,
                };
                if let (Some((game, _)), Some(world)) = (&mut self.game, &self.world) {
                    game.order(world, order);
                }
                let mut fresh = String::new();
                self.controls(&mut fresh);
                *out += &fresh;
            }
            ("hurry", Some(&[on])) => self.hurry = on != 0.0,
            ("abandon", Some(&[])) => self.world.iter_mut().flat_map(|w| &mut w.ships).for_each(|s| s.sound_alarm()),
            ("adviser", Some(&[on])) => self.adviser = on != 0.0,
            ("can", Some(&[grams])) => {
                let world = World::can(&self.content, grams);
                self.begin(world, "can", CAN_PACE, out);
            }
            ("pace", Some(&[slower])) => self.slower = slower.clamp(1.0, 1000.0),
            ("pause", Some(&[on])) => self.paused = on != 0.0,
            ("tick", Some(&[seconds])) => self.ticks = Some(self.ticks.unwrap_or(0.0) + seconds.clamp(0.0, 1.0)),
            ("orders", Some(&[doors, valves, engines])) => {
                for s in self.world.iter_mut().flat_map(|w| &mut w.ships) {
                    s.order(doors != 0.0, valves != 0.0, engines != 0.0);
                }
            }
            _ => {}
        }
    }

    fn advance(&mut self, seconds: f64, out: &mut String) {
        ShipsSession::advance(self, seconds, out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Scene;
    use ships::START;

    fn session() -> ShipsSession {
        ShipsSession::new(Content::load(include_str!("../../../content/ships.txt")).unwrap())
    }

    /// Every line sent to the screen is in the message list and has the right length.
    #[test]
    fn messages_match_the_list() {
        let list = include_str!("../../../protocol/messages.txt").split("# ---- Space ships").nth(1).unwrap();
        let list = list.split("\n# ----").next().unwrap();
        let sizes: Vec<Vec<&str>> = list.lines().filter_map(|l| l.strip_prefix("down ")).map(|l| l.split(' ').collect()).collect();
        let (mut s, mut out) = (session(), String::new());
        for line in ["nonsense", "ships NaN 1 1 1 1 1", "ships 80 10 1.57 -0.4 1 1", "tick 0"] {
            s.receive(line, &mut out);
        }
        for _ in 0..70 {
            s.receive("tick 0.03", &mut out);
            s.advance(0.03, &mut out);
        }
        // The game, with the built-in adviser as the player.
        for line in ["adviser 1", "save_ship 60 15 1.57 0.6 1.5 1", "order 1 9", "order 3 0"] {
            s.receive(line, &mut out);
        }
        for _ in 0..4000 {
            s.receive("tick 0.1", &mut out);
            s.advance(0.1, &mut out);
            if s.world.as_ref().is_some_and(|w| !w.cruising && w.time() > w.first_hit + 0.5) {
                s.receive("adviser 0", &mut out);
            }
            if s.over && s.alone.is_none() {
                break;
            }
            if s.over {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
        // An attack, as the names in the list are numbered.
        for line in ["attack 3 0 0 1.57 0.1 0 1 0", "abandon", "pause 0"] {
            s.receive(line, &mut out);
        }
        assert_eq!(s.content.attacks.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["meteor", "shells", "rail shots", "explosive shells"]);
        for _ in 0..60 {
            s.receive("tick 0.03", &mut out);
            s.advance(0.03, &mut out);
        }
        for line in out.lines() {
            let words: Vec<&str> = line.split(' ').collect();
            let size = sizes.iter().find(|w| w[0] == words[0]).expect(words[0]);
            assert_eq!(words.len(), size.len(), "{}", words[0]);
        }
        for w in &sizes {
            assert!(out.lines().any(|l| l.split(' ').next() == Some(w[0])), "never sent {}", w[0]);
        }
    }

    /// A fast and a slow PC, with or without slow motion, get exactly the same crash.
    #[test]
    fn the_speed_of_the_pc_does_not_change_the_result() {
        let play = |frame: f64, slower: f64| {
            let (mut s, mut out) = (session(), String::new());
            s.receive(&format!("pace {slower}"), &mut out);
            s.receive(&format!("ships {} 10 1.57 -0.4 1 1", START.speed), &mut out);
            while s.world.as_ref().unwrap().steps < 1900 {
                s.receive(&format!("tick {frame}"), &mut out);
                s.advance(frame, &mut out);
            }
            let w = s.world.unwrap();
            (w.steps, w.fingerprint())
        };
        assert_eq!(play(0.1, 1.0), play(0.05, 2.0));
    }
}
