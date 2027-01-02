//! Lessons. Each starts with one real trouble in a whole ship. The simulation
//! then runs as always and only checks whether the goals have been reached, so
//! any way that works counts. Everything about a lesson stands in
//! content/training.txt.

use crate::rescue::{Order, Rescue, Wish};
use crate::vessel::faults::NETS;
use crate::{Content, Start, Vessel, World, START};
use mechanics::compartments::NORMAL;
use mechanics::crew::State;
use mechanics::datafile;
use mechanics::trial::{Stand, Trial};

/// Something the player does: looks at a room, or gives an order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Deed {
    Look(u32),
    Give(Wish),
}

#[derive(Clone, Debug, PartialEq)]
enum Goal {
    /// The player has looked at this room.
    Looked(String),
    /// What leaks there only empties that room, or only its part of the ship.
    Contained(String, bool),
    /// No fire there, and nothing hot that would light again.
    Out(String),
    /// Everybody there has air.
    Breathes(String),
    FuelStopped,
    /// Somebody takes care of everybody who bleeds there, or it has stopped.
    Tended(String),
    /// Nothing there is left for a repair crew.
    Mended(String),
    /// Almost nothing on the floor.
    Dry(String),
    /// No cut cable there carries current.
    DeadWire(String),
    /// The reactor runs.
    Power,
    /// What came has gone past.
    Missed,
    /// So many people left in pods.
    Escaped(f64),
}

/// One lesson as it stands in the file.
#[derive(Clone, Debug)]
pub struct Lesson {
    pub name: String,
    pub title: String,
    /// What one learns, what to do, a hint, and what to say afterwards.
    pub learn: String,
    pub task: String,
    pub hint: String,
    pub done: String,
    pub wrong: String,
    /// The room it is about, if any, and the nets of pipes that are worth a look.
    pub here: Option<String>,
    pub net: Vec<usize>,
    /// How many times slower than real it runs.
    pub slower: f64,
    /// A captain who knows the job, and a great rock ahead.
    pub captain: Option<u64>,
    radio: bool,
    /// Under the three laws.
    laws: bool,
    sets: Vec<Vec<String>>,
    goals: Vec<Goal>,
    solve: Vec<Vec<String>>,
    hold: f64,
    lasts: f64,
    /// More people lost than this, and it has failed.
    lose: f64,
}

#[derive(Clone)]
pub struct Training {
    pub lessons: Vec<Lesson>,
}

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(String::from).collect()
}

impl Training {
    pub fn load(text: &str) -> Result<Training, String> {
        let mut lessons = vec![];
        for e in datafile::read(text)? {
            let name = e.name.strip_prefix("lesson ").ok_or(format!("[{}] is not a lesson", e.name))?.to_string();
            let text = |key: &str| e.text(key).map(String::from);
            let number = |key: &str, usual: f64| if e.text(key).is_ok() { e.number(key) } else { Ok(usual) };
            let mut goals = vec![];
            for line in e.all("goal") {
                let w = words(line);
                let w: Vec<&str> = w.iter().map(|w| w.as_str()).collect();
                goals.push(match w[..] {
                    ["looked", r] => Goal::Looked(r.into()),
                    ["contained", r] => Goal::Contained(r.into(), false),
                    ["contained", r, "section"] => Goal::Contained(r.into(), true),
                    ["out", r] => Goal::Out(r.into()),
                    ["breathes", r] => Goal::Breathes(r.into()),
                    ["tended", r] => Goal::Tended(r.into()),
                    ["mended", r] => Goal::Mended(r.into()),
                    ["dry", r] => Goal::Dry(r.into()),
                    ["dead", "wire", r] => Goal::DeadWire(r.into()),
                    ["power"] => Goal::Power,
                    ["fuel", "stopped"] => Goal::FuelStopped,
                    ["missed"] => Goal::Missed,
                    ["escaped", n] => Goal::Escaped(n.parse().map_err(|_| format!("[{}] '{line}'", e.name))?),
                    _ => return Err(format!("[{}] unknown goal '{line}'", e.name)),
                });
            }
            let net = e.text("net").unwrap_or("").split_whitespace()
                .map(|n| NETS.iter().position(|x| *x == n).ok_or(format!("[{}] unknown net '{n}'", e.name))).collect::<Result<_, _>>()?;
            lessons.push(Lesson {
                name, title: text("title")?, learn: text("learn")?, task: text("task")?, hint: text("hint")?, done: text("done")?, wrong: text("wrong")?,
                here: text("here").ok(), net, slower: number("slower", 3.0)?, captain: if e.text("captain").is_ok() { Some(e.number("captain")? as u64) } else { None },
                radio: e.text("radio").is_ok(), laws: e.text("laws").is_ok(), sets: e.all("set").map(words).collect(), goals, solve: e.all("solve").map(words).collect(),
                hold: number("hold", 2.0)?, lasts: number("lasts", 60.0)?, lose: number("lose", 0.0)?,
            });
        }
        Ok(Training { lessons })
    }
}

fn place(s: &Vessel, name: &str) -> Result<u32, String> {
    s.named(name).ok_or(format!("no room '{name}'"))
}

fn deed(s: &Vessel, line: &[String]) -> Result<Deed, String> {
    let w: Vec<&str> = line.iter().map(|w| w.as_str()).collect();
    let (order, on) = match w[..] {
        ["look", r] => return Ok(Deed::Look(place(s, r)?)),
        ["doors", r] => (Order::Doors(place(s, r)?), true),
        ["hatch", r] => (Order::Hatch(place(s, r)?), true),
        ["air", r] => (Order::Air(place(s, r)?), true),
        ["water", r] => (Order::Water(place(s, r)?), true),
        ["medics", r] => (Order::Medics(place(s, r)?), true),
        ["repairs", r] => (Order::Repairs(place(s, r)?), true),
        ["pump", r] => (Order::Pump(place(s, r)?), true),
        ["power", "off", r] => (Order::Power(place(s, r)?), true),
        ["reactor", "on"] => (Order::Reactor, false),
        ["hold", r] => (Order::Hold(place(s, r)?), true),
        ["bulkhead", n] => (Order::Bulkhead(n.parse().map_err(|_| format!("no bulkhead '{n}'"))?), true),
        ["valve", "shut"] => (Order::FuelValve, true),
        ["valve", "open"] => (Order::FuelValve, false),
        ["fans"] => (Order::Fans, true),
        ["abandon"] => (Order::Abandon, true),
        ["door", a, b] => {
            let to = place(s, b)?;
            let (d, _) = s.doors_of(place(s, a)?).find(|d| d.1 == to).ok_or(format!("no door '{a} {b}'"))?;
            (Order::Door(d as u32), true)
        }
        _ => return Err(format!("unknown order '{}'", line.join(" "))),
    };
    Ok(Deed::Give((order, on)))
}

/// How the lesson begins.
fn set(s: &mut Vessel, line: &[String]) -> Result<(), String> {
    let w: Vec<&str> = line.iter().map(|w| w.as_str()).collect();
    let bad = || format!("cannot set '{}'", line.join(" "));
    let number = |t: &str| t.parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0).ok_or_else(bad);
    match w[..] {
        // metres across
        ["hole", r, wide] => {
            let (r, wide) = (place(s, r)?, number(wide)?);
            return if s.hole(r, 0.5 * wide) { Ok(()) } else { Err(bad()) };
        }
        // kilograms of fuel, and percent of it in flames
        ["fire", r, fuel, flames] => { let r = place(s, r)?; s.kindle(r, number(fuel)?, number(flames)? / 100.0) }
        ["air", r, share] => { let r = place(s, r)?; s.thin(r, number(share)?) }
        ["shut", r] => { let r = place(s, r)?; s.was_shut(r) }
        ["cut", net, r] => {
            let (net, r) = (NETS.iter().position(|n| *n == net).ok_or_else(bad)?, place(s, r)?);
            return if s.cut(net, r) { Ok(()) } else { Err(bad()) };
        }
        // how many people, and how bad: 0 a scratch, 1 just not deadly at once
        ["hurt", r, people, bad] => { let r = place(s, r)?; s.wound(r, number(people)? as usize, number(bad)?) }
        ["silent", r] => { let r = place(s, r)?; s.spoil(r, true) }
        // the sensor sticks: percent of normal air, degrees, megawatt, people
        ["lie", r, air, heat, fire, people] => {
            let r = place(s, r)?;
            s.lie(r, [number(air)? / 100.0, number(heat)? + 273.0, number(fire)?, number(people)?, 0.0])
        }
        // kilograms of water and of fuel on the floor
        ["puddle", r, water, fuel] => { let r = place(s, r)? as usize; (s.rooms.rooms[r].water, s.rooms.rooms[r].fuel) = (number(water)?, number(fuel)?) }
        // the end of a cut cable that still carries current
        ["live", r] => { let r = place(s, r)?; s.wire(r) }
        ["battery", left] => s.run_down(number(left)?),
        ["gone", bay] => { let r = place(s, bay)?; s.without_pods(r) }
        ["valve", "shut"] => s.was_closed(),
        _ => return Err(bad()),
    }
    Ok(())
}

/// A lesson that is being played.
#[derive(Clone, Debug)]
pub struct Drill {
    pub number: usize,
    pub trial: Trial,
    pub here: Option<u32>,
    pub slower: f64,
    lose: f64,
    goals: Vec<Goal>,
    /// One way to solve it, for the hint and the tests.
    pub solve: Vec<Deed>,
    looked: Vec<u32>,
}

impl Drill {
    pub fn begin(content: &Content, training: &Training, number: usize) -> Result<(World, Rescue, Drill), String> {
        let l = training.lessons.get(number).ok_or("no such lesson")?;
        let note = |e: String| format!("[lesson {}] {e}", l.name);
        let mut world = match l.captain {
            Some(seed) => {
                let which = content.attacks.iter().position(|a| a.ahead.is_some()).ok_or("nothing lies ahead")?;
                World::new(content, Start { aim: 0.0, height: 0.0, attack: Some((which, 0)), captain: Some(seed), ..START })?
            }
            None => World::alone(content)?,
        };
        let s = &mut world.ships[0];
        // The sensors have been at work for a long time.
        s.sense(0.0);
        for line in &l.sets {
            set(s, line).map_err(note)?;
        }
        let here = l.here.as_ref().map(|h| place(s, h)).transpose().map_err(note)?;
        let solve = l.solve.iter().map(|d| deed(s, d)).collect::<Result<_, _>>().map_err(note)?;
        for g in &l.goals {
            if let Goal::Looked(r) | Goal::Contained(r, _) | Goal::Out(r) | Goal::Breathes(r) | Goal::Tended(r) | Goal::Mended(r) | Goal::Dry(r) | Goal::DeadWire(r) = g {
                place(s, r).map_err(note)?;
            }
        }
        let mut game = Rescue::new(0);
        (game.listens, game.laws) = (l.radio, l.laws);
        game.lasts = Some(l.lasts + 1.0);
        Ok((world, game, Drill { number, trial: Trial::new(l.hold, l.lasts), here, slower: l.slower, lose: l.lose, goals: l.goals.clone(), solve, looked: vec![] }))
    }

    /// The player looks at what is known about a room.
    pub fn look(&mut self, room: u32) {
        if !self.looked.contains(&room) {
            self.looked.push(room);
        }
    }

    fn reached(&self, world: &World, goal: &Goal) -> bool {
        let s = &world.ships[0];
        let at = |name: &str| s.named(name).unwrap_or(0) as usize;
        match goal {
            Goal::Looked(r) => self.looked.contains(&(at(r) as u32)),
            Goal::Contained(r, section) => {
                let here = at(r);
                let drained = s.drains(&[here as u32]);
                (0..drained.len()).all(|q| !drained[q] || q == here || (*section && s.sections[q] == s.sections[here]))
            }
            Goal::Out(r) => !s.rooms.rooms[at(r)].burning && (s.rooms.rooms[at(r)].heat < 500.0 || s.rooms.pressure(at(r) as u32) < 0.1 * NORMAL),
            Goal::Breathes(r) => {
                let here = at(r);
                s.rooms.rooms[here].breathable() && s.crew.iter().filter(|b| !b.lost() && s.things[b.thing as usize].room as usize == here).all(|b| b.state == State::Well)
            }
            Goal::Tended(r) => s.tended(at(r) as u32),
            Goal::Mended(r) => !s.broken(at(r) as u32),
            Goal::Dry(r) => s.puddle(at(r) as u32) < 5.0,
            Goal::DeadWire(r) => !s.live_in(at(r) as u32),
            Goal::Power => s.reactor_on,
            Goal::FuelStopped => s.fuel_stopped(),
            Goal::Missed => world.missed,
            Goal::Escaped(n) => s.crew.iter().filter(|b| b.state == State::Away).count() as f64 >= *n,
        }
    }

    /// Call after every step of the world.
    pub fn step(&mut self, world: &World) -> Stand {
        let each = (crate::vessel::ROOM_STEP / world.dt).round() as u64;
        if world.steps % (4 * each) != 0 {
            return self.trial.stand;
        }
        let reached = self.goals.iter().all(|g| self.reached(world, g));
        let hit = self.goals.contains(&Goal::Missed) && !world.cruising;
        let lost = world.ships[0].crew.iter().filter(|b| b.lost()).count() as f64;
        self.trial.step(reached, hit || lost > self.lose, 4.0 * each as f64 * world.dt)
    }

    /// The first thing that is still to do on the way to the solution.
    pub fn next(&self, world: &World, game: &Rescue) -> Option<Deed> {
        self.solve.iter().copied().find(|d| match d {
            Deed::Look(r) => !self.looked.contains(r),
            // What the same order would do now is the opposite of how it is.
            Deed::Give((order, on)) => game.wish(world, *order).1 == *on,
        })
    }
}
