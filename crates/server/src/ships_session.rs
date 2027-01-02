//! The space ships and the can for the screen. The messages are listed in
//! protocol/messages.txt.

use crate::wire::{floats, ids};
use mechanics::compartments::NORMAL;
use mechanics::governor::Governor;
use mechanics::crew::State;
use mechanics::evacuate::Berth;
use mechanics::crew::Cause;
use mechanics::hindsight::study;
use mechanics::camera::View;
use mechanics::minds::Urge;
use ships::rescue::{self, Ask, Order, Outcome, Rescue, Wish};
use mechanics::trial::Stand;
use ships::bridge::code as code_of;
use ships::drill::{Deed, Drill, Training};
use ships::review::Review;
use ships::tips::WHYS;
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
    /// Explanations for the player, ready to send.
    words: String,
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
    /// The lessons, and the one that is being played.
    training: Training,
    drill: Option<Drill>,
    over: bool,
    /// The built-in computer gives the orders, to show how it works.
    adviser: bool,
    /// Who commands the next ship under attack, if anybody.
    captain: Option<u64>,
    /// Seconds until something hits if all goes on like this, and when new holes were last made from outside.
    soonest: f64,
    struck: f64,
    /// The player wants less slow motion.
    hurry: bool,
    /// What the screen knows about each net of pipes and cables, and which was looked at last.
    cables_seen: [usize; SYSTEMS],
    looked: usize,
    /// The doors and hatches as the screen knows them.
    ways_sent: Vec<[f64; 9]>,
    /// The same for the damage to walls and hull.
    damage_sent: Vec<[f64; 8]>,
    alone: Option<Receiver<(u8, Outcome)>>,
    /// Every decision so far; after the game what comes out when they are
    /// played again with other choices, and how many of those are done.
    review: Option<Review>,
    tried: Option<Receiver<(usize, usize, Outcome)>>,
    done: (usize, usize),
    /// What the screen knows about each radio call.
    calls_sent: Vec<(u32, bool, bool)>,
    /// Whether the next game is played under the three laws, and how much of what they did has been told.
    laws: bool,
    notes_sent: usize,
}

/// Tips that the screen gets at once.
const MOST_TIPS: usize = 40;
/// Nets of pipes and cables in a ship.
const SYSTEMS: usize = 6;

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
        Kind::FansOff => "watch_stops_fans",
        Kind::ReactorOn => "reactor_runs_again",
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
        Kind::Patched => "hole_covered",
        Kind::AirOn => "oxygen_flows",
        Kind::AirOff => "oxygen_store_empty",
        Kind::DuctCut => "duct_cut",
        Kind::WaterMainCut => "water_main_cut",
        Kind::RadiatorsGone => "radiators_gone",
        Kind::JetStuck => "jet_stuck",
        Kind::PlugGone => "plug_gone",
        Kind::DoorByHand => "door_by_hand",
        Kind::DoorStuck => "door_stuck",
        Kind::Doused => "fire_put_out",
        Kind::Mended => "mended",
        Kind::Dressed => "wound_dressed",
        Kind::Bedded => "in_bed",
        Kind::Panic => "panic",
        Kind::Shock => "electric_shock",
        Kind::Spotted => "spotted",
        Kind::Helm => "helm_order",
        Kind::NoAnswer => "engine_does_not_answer",
        Kind::HelmCut => "helm_cut_off",
        Kind::CaptainFreezes => "captain_freezes",
        Kind::CaptainGone => "captain_gone",
        Kind::TakesOver => "takes_over",
        Kind::MoreComes => "more_comes",
        Kind::Missed => "missed",
    }
}

/// Seconds since the hit, and how many times slower the game then runs. The
/// player is a computer that decides in hundredths of a second: at 40 times
/// slower that is about as long as a person needs to click. Later less is needed.
const PACE: [(f64, f64); 6] = [(0.0, 40.0), (0.6, 40.0), (2.0, 12.0), (5.0, 5.0), (9.0, 2.0), (14.0, 1.0)];

/// The same for the time since somebody called: the player can answer every
/// call at the speed of a computer.
const CALL_PACE: [(f64, f64); 4] = [(0.0, 40.0), (0.08, 40.0), (0.2, 10.0), (0.4, 1.0)];

fn along(curve: &[(f64, f64)], at: f64) -> f64 {
    let after = curve.partition_point(|p| p.0 <= at).max(1);
    let (a, b) = (curve[after - 1], curve.get(after).copied().unwrap_or(curve[after - 1]));
    a.1 + (b.1 - a.1) * ((at - a.0) / (b.0 - a.0).max(1e-9)).clamp(0.0, 1.0)
}

/// The same for the time since the next of a row of attacks began to hit.
const AGAIN_PACE: [(f64, f64); 4] = [(0.0, 12.0), (0.5, 12.0), (3.0, 3.0), (6.0, 1.0)];

fn game_pace(world: &World, game: &Rescue, adviser: bool, hurry: bool, soonest: f64, struck: f64) -> f64 {
    if world.cruising {
        // While it is still far there is nothing to slow down for.
        let bridge = world.ships[game.ship].bridge.is_some();
        return if hurry || bridge && soonest > 3.0 { 1.0 } else { 3.0 };
    }
    let since = world.time() - world.first_hit;
    let called = game.calls.iter().filter(|c| !adviser && c.open && !c.answered).map(|c| world.time() - c.since).fold(f64::MAX, f64::min);
    let soon = if soonest < 1.0 { 3.0 } else { 1.0 };
    let pace = along(&PACE, since).max(along(&CALL_PACE, called)).max(along(&AGAIN_PACE, world.time() - struck)).max(soon);
    if hurry { (pace / 5.0).max(1.0) } else { pace }
}

/// who: 0 is the player, 1 the same crash without anybody helping, 2 with the built-in computer.
fn tell_ending(who: u8, o: Outcome, out: &mut String) {
    let _ = writeln!(out, "ending {who} {} {} {} {:.3} {} {:.0} {} {} {}", o.people, o.with_air, o.lost, o.air, o.engine as u8, o.score, o.escaped, o.wounded, o.dying);
}

/// The number of an order in the messages, as listed in protocol/messages.txt.
fn code((order, on): &Wish) -> [f64; 3] {
    let (what, which) = match *order {
        Order::Bulkhead(n) => (0, n),
        Order::Doors(r) => (1, r),
        Order::Hatch(r) => (2, r),
        Order::FuelValve => (3, 0),
        Order::Abandon => (4, 0),
        Order::Door(d) => (5, d),
        Order::Hold(r) => (6, r),
        Order::Air(r) => (7, r),
        Order::Water(r) => (8, r),
        Order::Fans => (9, 0),
        Order::Medics(r) => (10, r),
        Order::Repairs(r) => (11, r),
        Order::Pump(r) => (12, r),
        Order::Power(r) => (13, r),
        Order::Reactor => (14, 0),
    };
    [what as f64, which as f64, *on as u8 as f64]
}

fn ask(a: Ask) -> &'static str {
    match a {
        Ask::Trapped => "trapped",
        Ask::Cut => "cut",
        Ask::Vent => "vent",
        Ask::Wait => "wait",
        Ask::Hurt => "hurt",
    }
}

impl ShipsSession {
    /// words: one line "what name = text" for everything that needs explaining.
    pub fn new(content: Content, words: &str, training: Training) -> ShipsSession {
        let words = words.lines().filter(|l| !l.starts_with('#'))
            .filter_map(|l| l.split_once(" = ")).map(|(name, text)| format!("words {name} {}\n", text.trim().replace(' ', "_"))).collect::<String>()
            + &training.lessons.iter().enumerate().map(|(n, l)| {
                let text = [&l.title, &l.learn, &l.task, &l.hint, &l.done, &l.wrong].map(|t| t.replace(' ', "_")).join(" ");
                format!("lesson {n} {} {text}\n", l.net.first().map_or(-1, |n| *n as i64))
            }).collect::<String>();
        ShipsSession {
            words, content, world: None, governor: Governor::new(0.001, SHARE), normal: 1.0, slower: 1.0, paused: false,
            ticks: None, since_picture: 0.0, sent_torn: vec![], sent_events: 0, sent_holes: 0, sent_bursts: 0,
            game: None, training, drill: None, over: false, adviser: false, captain: None, soonest: f64::MAX, struck: -1e9, hurry: false, cables_seen: [usize::MAX; SYSTEMS], looked: 0, ways_sent: vec![], damage_sent: vec![], alone: None,
            review: None, tried: None, done: (0, 0), calls_sent: vec![], laws: false, notes_sent: 0,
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
        (self.game, self.drill, self.over, self.alone) = (None, None, false, None);
        (self.review, self.tried) = (None, None);
        self.calls_sent.clear();
        self.notes_sent = 0;
        (self.soonest, self.struck) = (f64::MAX, -1e9);
        (self.sent_events, self.sent_holes, self.sent_bursts) = (0, 0, 0);
        self.cables_seen = [usize::MAX; SYSTEMS];
        self.ways_sent.clear();
        self.damage_sent.clear();
        self.sent_torn = vec![0; world.ships.len()];
        *out += &self.words;
        let _ = writeln!(out, "reasons {}", WHYS.join(","));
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

    fn give(&mut self, order: Order, out: &mut String) {
        if let (Some((game, _)), Some(world), false) = (&mut self.game, &self.world, self.over) {
            if game.can(world, order) {
                // What a law stops is no decision of the player.
                let stopped = game.stops(world, game.wish(world, order)).is_some();
                if let Some(r) = self.review.as_mut().filter(|_| !stopped) {
                    r.ordered(world, game, order);
                }
                game.order(world, order);
            }
        }
        let mut fresh = String::new();
        self.controls(&mut fresh);
        self.calls(&mut fresh);
        *out += &fresh;
    }

    fn rescue(&self, ship: usize) -> Rescue {
        let mut game = Rescue::new(ship);
        game.laws = self.laws;
        game
    }

    pub fn advance(&mut self, seconds: f64, out: &mut String) {
        use std::sync::mpsc::TryRecvError;
        match self.alone.as_ref().map(|a| a.try_recv()) {
            Some(Ok((who, outcome))) => tell_ending(who, outcome, out),
            Some(Err(TryRecvError::Disconnected)) => self.alone = None,
            _ => {}
        }
        while let Some((moment, choice, o)) = self.tried.as_ref().and_then(|t| t.try_recv().ok()) {
            self.done.0 += 1;
            let orders = self.review.as_ref().filter(|_| choice > 0).map_or(vec![], |r| r.log.moments[moment].instead[choice - 1].clone());
            let _ = writeln!(out, "tried {moment} {} {} {} {} {} {}", floats(orders.iter().flat_map(code)), o.with_air, o.escaped, o.lost, self.done.0, self.done.1);
            if self.done.0 == self.done.1 {
                self.tried = None;
                break;
            }
        }
        let Some(world) = &mut self.world else { return };
        if self.paused || self.over {
            return;
        }
        let slower = match (&self.drill, &self.game) {
            (Some(d), _) => if self.hurry { (d.slower / 5.0).max(1.0) } else { d.slower },
            (None, Some((g, _))) => self.slower.max(game_pace(world, g, self.adviser, self.hurry, self.soonest, self.struck)),
            _ => self.slower,
        };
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
                for call in game.step(world) {
                    if let Some(r) = &mut self.review {
                        r.asked(world, game, call);
                    }
                }
                if let Some(wish) = game.must(world) {
                    if let Some(r) = &mut self.review {
                        r.ordered(world, game, wish.0);
                    }
                    game.obey(world, wish);
                }
                if self.adviser && game.looks(world) {
                    if let Some(order) = game.advice(world) {
                        if let Some(r) = &mut self.review {
                            r.ordered(world, game, order);
                        }
                        game.order(world, order);
                    }
                }
                if let Some(drill) = &mut self.drill {
                    if drill.step(world) != Stand::Busy {
                        self.over = true;
                        break;
                    }
                } else if game.left(world) <= 0.0 {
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
        if let (true, None, Some((game, start)), Some(world)) = (self.over, &self.drill, &self.game, &self.world) {
            tell_ending(0, game.outcome(world), out);
            let s = &world.ships[game.ship];
            let died = |c: Cause| s.crew.iter().filter(|b| b.state == State::Lost(c)).count();
            let d = s.deeds;
            let _ = writeln!(out, "crew_story {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {}", died(Cause::NoAir), died(Cause::Blast), died(Cause::Burnt), died(Cause::Crushed),
                died(Cause::SuckedOut), died(Cause::Hit), died(Cause::Drowned), died(Cause::Shocked), d.shaken, d.crazy, d.patched, d.doused, d.carried, d.blown, d.cranked, d.failed, d.brave_lost,
                died(Cause::Bled), d.dressed, d.bedded, s.dressing());
            for c in s.decisions() {
                let _ = writeln!(out, "helm_choice {:.2} {} {:.2} {} {:.2}", c.time, code_of(&c.given), c.harm, code_of(&c.best), c.best_harm);
            }
            if let Some(review) = &self.review {
                for (n, m) in review.log.moments.iter().enumerate() {
                    let call = m.question.map(|q| &game.calls[q as usize]);
                    let _ = writeln!(out, "moment {n} {:.2} {} {} {} {} {}", m.before.world.time() - world.first_hit, call.map_or("own", |c| ask(c.ask)), call.map_or(-1, |c| c.room as i64),
                        call.map_or(0, |c| c.few), call.map_or(0, |c| c.many), floats(m.given.iter().flat_map(|g| code(&g.1))));
                }
                let jobs = review.log.jobs();
                self.done = (0, jobs.len());
                if !jobs.is_empty() {
                    // One core stays free for the screen.
                    let cores = std::thread::available_parallelism().map_or(1, |c| c.get().saturating_sub(1)).clamp(1, 6);
                    self.tried = Some(study(jobs, cores));
                }
            }
            // The game stands still now, so there is time to find out what
            // would have happened without the player.
            if let Ok(fresh) = World::new(&self.content, *start) {
                let (send, receive) = channel();
                self.alone = Some(receive);
                let (ship, seconds, laws) = (game.ship, world.time() - world.first_hit, game.laws);
                std::thread::spawn(move || {
                    let again = fresh.clone();
                    let _ = send.send((1, rescue::without_help(fresh, ship, seconds)));
                    let bound = laws.then(|| again.clone());
                    let _ = send.send((2, rescue::with_computer(again, ship)));
                    if let Some(world) = bound {
                        let _ = send.send((3, rescue::with_laws(world, ship)));
                    }
                });
            }
        }
    }

    /// What the player of the game can see and do.
    fn controls(&self, out: &mut String) {
        let (Some((game, _)), Some(world)) = (&self.game, &self.world) else { return };
        let s = &world.ships[game.ship];
        let rooms = floats((0..s.kinds.len() as u32).flat_map(|r| {
            let flags = s.sealed(r) as u8 + 2 * s.hatches[r as usize] as u8 + 4 * game.can(world, Order::Doors(r)) as u8 + 8 * game.can(world, Order::Hatch(r)) as u8 + 16 * s.obeys[r as usize] as u8
                + 32 * s.moving(s.doors_of(r).map(|d| d.0)) as u8 + 64 * s.airing[r as usize] as u8 + 128 * s.sprinklers[r as usize] as u8;
            let flags = flags as f64 + 256.0 * s.holding[r as usize] as u8 as f64;
            let seen = s.known(r as usize);
            [seen[3].round(), seen[4].round(), flags]
        }));
        let _ = writeln!(out, "sensed {}", floats(s.sensors.iter().flat_map(|q| q.shown.into_iter().chain([if q.silent() { 1.0 } else { 0.0 }]))));
        let walls = floats(s.walls.iter().enumerate().flat_map(|(n, x)| [*x as f64, s.parted(n) as u8 as f64 * if s.moving(s.through(n)) { 0.5 } else { 1.0 }, game.can(world, Order::Bulkhead(n as u32)) as u8 as f64]));
        let _ = writeln!(out, "cameras {}", floats((0..s.kinds.len()).flat_map(|r| {
            let doubt = game.doubts(world, r) as f64;
            s.watched(r).map_or([0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, doubt], |w| {
                let view = match w.view { View::Clear => 1.0, View::Smoke => 2.0, View::Broken => 3.0, View::NoLine => 4.0 };
                [view, w.up as f64, w.down as f64, w.dead as f64, w.panic as f64, w.patching as f64, w.dousing as f64, w.hole, w.fire, doubt]
            })
        })));
        // What is heard over the radio and the sensors of the beds. Without a line nobody knows.
        let _ = writeln!(out, "wounded {}", floats((0..s.kinds.len() as u32).flat_map(|r| {
            let n = r as usize;
            let [bleed, lie] = if s.obeys[n] { s.wounded(r) } else { [0, 0] };
            let beds = if s.kinds[n].beds == 0 { -1.0 } else if s.ward(r) { s.beds[n] as f64 } else { 0.0 };
            [bleed as f64, lie as f64, beds, s.tending[n] as u8 as f64]
        })));
        // Per room and team: 0 nothing to do, 1 they do not know yet, 2 they know. Then what is switched, and what can be ordered.
        let needs = s.troubles();
        let _ = writeln!(out, "teams {}", floats((0..s.kinds.len() as u32).flat_map(|r| {
            let n = r as usize;
            let team = |t: usize| if needs[n][t] == 0 || t < 3 && !s.obeys[n] && !s.heard(t, r) { 0.0 } else { 1.0 + s.heard(t, r) as u8 as f64 };
            let flags = [s.mending[n], s.pumping[n], s.unplugged[n], game.can(world, Order::Repairs(r)), game.can(world, Order::Pump(r)), game.can(world, Order::Power(r)), s.live_in(r)];
            [team(0), team(1), team(2), team(3), flags.iter().enumerate().map(|(n, f)| (1 << n) as f64 * *f as u8 as f64).sum()]
        })));
        let _ = writeln!(out, "reactor {} {:.0} {}", s.reactor_on as u8, s.reactor_heat, game.can(world, Order::Reactor) as u8);
        let tips = game.tips(world);
        let _ = writeln!(out, "tips {}", floats(tips.iter().take(MOST_TIPS).flat_map(|t| {
            let c = t.order.map_or([-1.0, 0.0, 0.0], |o| code(&game.wish(world, o)));
            [c[0], c[1], c[2], t.why as u8 as f64, t.room.map_or(-1.0, |r| r as f64), t.helps as f64, t.risks as f64]
        })));
        if let Some(d) = &self.drill {
            let stand = match d.trial.stand { Stand::Busy => 0, Stand::Solved => 1, Stand::Failed => 2 };
            let next = match d.next(world, game) {
                Some(Deed::Look(r)) => [-2.0, r as f64, 1.0],
                Some(Deed::Give(wish)) => code(&wish),
                None => [-1.0, 0.0, 0.0],
            };
            let _ = writeln!(out, "drill {} {stand} {:.2} {:.1} {} {} {} {}", d.number, d.trial.share(), d.trial.left(), d.here.map_or(-1, |r| r as i64), next[0], next[1], next[2]);
        }
        let first = tips.first().and_then(|t| t.order).filter(|_| game.waiting.is_empty());
        let (what, which) = first.map_or((-1.0, 0.0), |order| { let c = code(&(order, true)); (c[0], c[1]) });
        let _ = writeln!(out, "advice {what} {which}");
        let o = s.standing();
        let _ = writeln!(out, "controls {} {} {:.2} {} {} {} {} {} {} {} {} {} {} {rooms} {walls} {}", game.ship, game.waiting.len(), game.left(world), o.with_air, o.lost, o.people, s.valves_shut as u8,
            o.escaped, s.crew.iter().filter(|b| b.pod.is_some() && b.state == State::Well).count(), s.alarm as u8,
            s.crew.iter().filter(|b| b.pod.is_none() && !b.lost() && s.things[b.thing as usize].room == mechanics::compartments::OUTSIDE).count(),
            floats(s.lockers.iter().flat_map(|l| [s.things[l.0 as usize].room as f64, l.1 as f64])),
            floats(s.computers.iter().flat_map(|c| [c.room as f64, c.works as u8 as f64, c.battery])), !s.fans as u8);
    }

    /// Radio calls that are new or have changed.
    fn calls(&mut self, out: &mut String) {
        let Some((game, _)) = &self.game else { return };
        for n in &game.notes[self.notes_sent.min(game.notes.len())..] {
            let c = code(&n.wish);
            let _ = writeln!(out, "law {} {} {} {} {} {}", n.law as u8, n.stopped as u8, c[0], c[1], c[2], n.people);
        }
        self.notes_sent = game.notes.len();
        for c in &game.calls {
            let now = (c.says, c.open, c.answered);
            let n = c.id as usize;
            if self.calls_sent.get(n) == Some(&now) {
                continue;
            }
            self.calls_sent.resize(self.calls_sent.len().max(n + 1), (0, false, false));
            self.calls_sent[n] = now;
            let _ = writeln!(out, "call {n} {} {} {} {} {} {} {}", ask(c.ask), c.room, c.other, c.says, c.open as u8, c.answered as u8, floats(c.answers.iter().flat_map(code)));
        }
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
        self.calls(out);
        let Some(world) = &mut self.world else { return };
        let target = world.target();
        let ways = world.ships[target].openings();
        if !ways.is_empty() && ways != self.ways_sent {
            let _ = writeln!(out, "openings {target} {}", floats(ways.iter().flatten().copied()));
            self.ways_sent = ways;
        }
        let damage = world.ships[target].damage();
        if damage != self.damage_sent {
            let _ = writeln!(out, "damage {target} {}", floats(damage.iter().flatten().copied()));
            self.damage_sent = damage;
        }
        // Once in a while is enough: pipes and cables only change when something breaks.
        self.looked = (self.looked + 1) % SYSTEMS;
        for n in if self.cables_seen[0] == usize::MAX { 0..SYSTEMS } else { self.looked..self.looked + 1 } {
            let list = world.ships[target].system(n);
            // A cut elsewhere can also turn the flow around.
            let state = list.iter().enumerate().map(|(i, c)| (i + 1) * (c[6] as usize + 3 * c[7] as usize)).sum();
            if state != self.cables_seen[n] && !list.is_empty() {
                self.cables_seen[n] = state;
                let _ = writeln!(out, "system {target} {n} {}", floats(list.into_iter().flatten()));
            }
        }
        self.soonest = f64::MAX;
        if let (Some(b), Some((game, _))) = (&world.ships[target].bridge, &self.game) {
            let s = &world.ships[target];
            let names = self.content.captains();
            let name = names.get((b.seed + b.heirs as u64) as usize % names.len().max(1)).map_or("-", |n| n.as_str());
            let (stress, nature, state) = b.person.map_or((0.0, 0, 0), |n| {
                let (m, c) = (&s.minds[n as usize], &s.crew[n as usize]);
                (m.stress, m.nature as u8, if c.state != State::Well { 3 } else if m.urge() != Urge::Think { 2 } else { 1 })
            });
            let engine = s.engine_runs && s.powers().ahead > 0.0;
            let _ = writeln!(out, "helm {} {name} {state} {:.2} {nature} {stress:.2} {} {:.2} {} {} {}", b.person.map_or(-1, |n| s.crew[n as usize].thing as i64), b.captain.years,
                code_of(&b.captain.order), s.throttle, engine as u8, s.helm_reaches() as u8, game.length(world));
            let craft = s.craft();
            let outlook = s.outlook();
            self.soonest = outlook.iter().filter(|o| o.2.parts != 0).map(|o| o.2.when).fold(f64::MAX, f64::min);
            let _ = writeln!(out, "danger {}", floats(outlook.iter().flat_map(|(_, d, p)| {
                let (from, goes) = (d.at - craft.at, d.speed - craft.speed);
                let own = |v: mechanics::space::V3| [v.dot(craft.ahead), v.dot(craft.up), v.dot(craft.starboard())];
                let (a, b) = (own(from), own(goes));
                [a[0], a[1], a[2], b[0], b[1], b[2], d.radius, p.when, p.clear, p.along, (p.parts != 0) as u8 as f64]
            })));
        }
        let _ = writeln!(out, "pods {}", floats(world.ships.iter().flat_map(|s| s.pods.iter().map(move |p| (s, p))).flat_map(|(s, p)| {
            let state = match p.berth { Berth::Docked => 0.0, Berth::Away => 1.0, Berth::Lost => 2.0 };
            let [room, x, y, z] = s.pod_place(p);
            [p.at.x, p.at.y, p.at.z, p.way.x, p.way.y, p.way.z, p.speed.x, p.speed.y, p.speed.z, state, p.aboard.len() as f64, p.seats as f64, room, x, y, z]
        })));
        let k = &world.ships[target].strike;
        let (far_rocks, far_shots) = world.ships[target].bridge.as_ref().map_or((vec![], vec![]), |b| b.coming());
        let _ = writeln!(out, "rocks {}", floats(k.rocks.iter().chain(&far_rocks).flat_map(|r| {
            [r.at.x, r.at.y, r.at.z, r.radius, r.speed.x, r.speed.y, r.speed.z, r.turn.x, r.turn.y, r.turn.z]
        })));
        let _ = writeln!(out, "shots {}", floats(k.shots.iter().chain(&far_shots).flat_map(|s| {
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
            if e.kind == Kind::Pierced && e.time > world.first_hit + 5.0 && e.time > self.struck + 8.0 && e.ship == target {
                self.struck = e.time;
            }
            let _ = writeln!(out, "tell {} {} {} {:.6} {:.2}", e.ship, word(e.kind), e.room.map_or(-1, |r| r as i64), e.time, e.value);
        }
        self.sent_events = world.events.len();
        let slower = match (&self.drill, &self.game) {
            (Some(d), _) => if self.hurry { (d.slower / 5.0).max(1.0) } else { d.slower },
            (None, Some((g, _))) => self.slower.max(game_pace(world, g, self.adviser, self.hurry, self.soonest, self.struck)),
            _ => self.slower,
        };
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
                let start = Start { speed, other_speed, angle: angle.clamp(-7.0, 7.0), aim, height, fine: fine as usize, attack: None, captain: None };
                let world = World::new(&self.content, start);
                self.begin(world, "ships", 1.0, out);
            }
            ("save_ship", Some(&[speed, other_speed, angle, aim, height, fine])) => {
                let start = Start { speed, other_speed, angle: angle.clamp(-7.0, 7.0), aim, height, fine: fine as usize, attack: None, captain: None };
                let world = World::new(&self.content, start);
                self.begin(world, "game", 1.0, out);
                self.review = self.world.as_ref().map(Review::new);
                self.game = Some((self.rescue(1), start));
                self.report(out);
            }
            ("attack", Some(&[which, level, other_speed, angle, aim, height, fine, game])) => {
                let attack = Some((which.max(0.0) as usize, level.max(0.0) as usize));
                let start = Start { speed: 0.0, other_speed, angle: angle.clamp(-7.0, 7.0), aim, height, fine: fine as usize, attack, captain: self.captain.filter(|_| game != 0.0) };
                let world = World::new(&self.content, start);
                let ready = world.is_ok();
                self.begin(world, if game != 0.0 { "game" } else { "ships" }, 1.0, out);
                if ready && game != 0.0 {
                    self.review = self.world.as_ref().map(Review::new);
                    self.game = Some((self.rescue(0), start));
                    self.report(out);
                }
            }
            ("train", Some(&[number])) => match Drill::begin(&self.content, &self.training, number.max(0.0) as usize) {
                Ok((world, game, drill)) => {
                    self.begin(Ok(world), "lesson", 1.0, out);
                    (self.game, self.drill) = (Some((game, ships::START)), Some(drill));
                    self.report(out);
                }
                Err(problem) => self.begin(Err(problem), "lesson", 1.0, out),
            },
            ("look", Some(&[room])) => {
                if let Some(d) = &mut self.drill {
                    d.look(room.max(0.0) as u32);
                }
            }
            ("order", Some(&[what, which])) => {
                let which = which.max(0.0) as u32;
                let order = match what as i64 {
                    0 => Order::Bulkhead(which),
                    1 => Order::Doors(which),
                    2 => Order::Hatch(which),
                    3 => Order::FuelValve,
                    4 => Order::Abandon,
                    5 => Order::Door(which),
                    6 => Order::Hold(which),
                    7 => Order::Air(which),
                    8 => Order::Water(which),
                    9 => Order::Fans,
                    10 => Order::Medics(which),
                    11 => Order::Repairs(which),
                    12 => Order::Pump(which),
                    13 => Order::Power(which),
                    14 => Order::Reactor,
                    _ => return,
                };
                self.give(order, out);
            }
            ("answer", Some(&[call, which])) => {
                let wish = self.game.as_ref().and_then(|(g, _)| g.calls.get(call.max(0.0) as usize)?.answers.get(which.max(0.0) as usize).copied());
                if let (Some(wish), Some((game, _)), Some(world)) = (wish, &self.game, &self.world) {
                    // Once it is so, the same order would undo it.
                    if game.wish(world, wish.0) == wish {
                        self.give(wish.0, out);
                    }
                }
            }
            ("captain", Some(&[number])) => self.captain = (number >= 0.0).then_some(number as u64),
            ("laws", Some(&[on])) => self.laws = on != 0.0,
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
        ShipsSession::new(Content::load(include_str!("../../../content/ships.txt")).unwrap(), include_str!("../../../content/ships_words.txt"), Training::load(include_str!("../../../content/training.txt")).unwrap())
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
        for line in ["adviser 1", "save_ship 60 15 1.57 0.6 1.5 1", "attack 3 0 0 1.57 -0.45 0 1 1", "order 1 9", "order 3 0"] {
            s.receive(line, &mut out);
        }
        for _ in 0..30000 {
            s.receive("tick 0.1", &mut out);
            s.advance(0.1, &mut out);
            if s.world.as_ref().is_some_and(|w| !w.cruising && w.time() > w.first_hit + 0.5) {
                s.receive("adviser 0", &mut out);
            }
            // One decision is enough here, with one other choice.
            if let (false, Some(r)) = (s.over, &mut s.review) {
                r.log.moments.truncate(1);
                r.log.moments.iter_mut().for_each(|m| m.instead.truncate(1));
            }
            if s.over && s.alone.is_none() && s.tried.is_none() {
                break;
            }
            if s.over {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
        // Two captains: one game up to the end, without its replays.
        for line in ["captain 3", "attack 5 0 0 1.57 0 0 1 1"] {
            s.receive(line, &mut out);
        }
        s.review = None;
        while !s.over {
            s.receive("tick 0.3", &mut out);
            s.advance(0.3, &mut out);
        }
        assert!(out.contains("\nhelm_choice ") && out.contains(" helm_order "));
        for line in ["train 0", "look 79"] {
            s.receive(line, &mut out);
        }
        while !s.over {
            s.receive("tick 0.3", &mut out);
            s.advance(0.3, &mut out);
        }
        assert!(out.lines().any(|l| l.starts_with("drill 0 1 1.00")));
        // An attack, as the names in the list are numbered.
        for line in ["attack 3 0 0 1.57 0.1 0 1 0", "abandon", "pause 0"] {
            s.receive(line, &mut out);
        }
        assert_eq!(s.content.attacks.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["meteor", "shells", "rail shots", "explosive shells", "cannon shells", "giant rock"]);
        for _ in 0..60 {
            s.receive("tick 0.03", &mut out);
            s.advance(0.03, &mut out);
        }
        // Under the three laws a hatch with people behind it stays shut.
        s.receive("laws 1", &mut out);
        s.receive("attack 1 0 0 1.57 -0.45 0 1 1", &mut out);
        (0..30).for_each(|r| s.receive(&format!("order 2 {r}"), &mut out));
        for line in out.lines() {
            let words: Vec<&str> = line.split(' ').collect();
            let size = sizes.iter().find(|w| w[0] == words[0]).expect(words[0]);
            assert_eq!(words.len(), size.len(), "{}", words[0]);
        }
        for w in &sizes {
            assert!(out.lines().any(|l| l.split(' ').next() == Some(w[0])), "never sent {}", w[0]);
        }
    }

    /// Every kind of room, every large machine, every system and every attack is explained to the player.
    #[test]
    fn everything_is_explained() {
        let (mut s, mut out) = (session(), String::new());
        s.receive("attack 1 0 0 1.57 0 0 1 1", &mut out);
        let told = |what: &str, name: &str| out.lines().any(|l| l.starts_with(&format!("words {what} {} ", name.replace(' ', "_"))));
        for t in s.content.types.iter().filter(|t| t.kind != "plain") {
            assert!(told("room", &t.kind), "{}", t.kind);
        }
        for i in s.content.items.iter().filter(|i| i.size.x * i.size.y * i.size.z > 1.3) {
            assert!(told("item", &i.name), "{}", i.name);
        }
        assert!(told("damage", "torn") && told("damage", "shot") && told("damage", "closed"));
        assert!(told("opening", "door") && told("opening", "floor") && told("opening", "hatch"));
        assert_eq!(out.lines().filter(|l| l.starts_with("words system ")).count(), SYSTEMS);
        for why in WHYS {
            assert!(told("title", why) && told("tip", why), "{why}");
        }
        assert!((0..=s.content.attacks.len()).all(|n| told("attack", &n.to_string())));
    }

    /// A law that stops an order says so, with the order and the number of people it would harm, and the order is not given.
    #[test]
    fn the_law_says_why_it_refuses() {
        let (mut s, mut out) = (session(), String::new());
        let n = s.training.lessons.iter().position(|l| l.name == "laws").unwrap();
        s.receive(&format!("train {n}"), &mut out);
        let here = s.drill.as_ref().unwrap().here.unwrap();
        // The hole has to be noticed first.
        s.receive("tick 0.5", &mut out);
        s.advance(0.5, &mut out);
        out.clear();
        s.receive(&format!("order 1 {here}"), &mut out);
        assert!(out.contains(&format!("law 1 1 1 {here} 1 3\n")), "{:?}", out.lines().find(|l| l.starts_with("law")));
        assert!(s.game.as_ref().unwrap().0.waiting.is_empty());
    }

    /// What the computer suggests is an order that can be given at that moment, and giving it is obeyed.
    #[test]
    fn suggestions_can_be_followed() {
        let (mut s, mut out) = (session(), String::new());
        s.receive("attack 1 0 0 1.57 -0.45 0 1 1", &mut out);
        let mut followed = 0;
        for _ in 0..4000 {
            out.clear();
            s.receive("tick 0.5", &mut out);
            s.advance(0.5, &mut out);
            let last = out.lines().rev().find_map(|l| l.strip_prefix("advice ")).map(str::to_owned);
            if let Some(order) = last.filter(|a| !a.starts_with("-1")) {
                out.clear();
                s.receive(&format!("order {order}"), &mut out);
                assert!(!s.game.as_ref().unwrap().0.waiting.is_empty(), "{order}");
                followed += 1;
                if followed == 3 {
                    return;
                }
            }
        }
        panic!("only {followed} suggestions");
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
