//! The ships in a text window, and their speed test.
//!   ships [speed] [angle_degrees] [seconds] [1 = fine]
//!   ships speed      ships can [grams]      ships rescue [speed] [aim]
use ships::{Content, Start, World, START};
use std::time::Instant;

fn main() {
    let content = Content::load(include_str!("../../../content/ships.txt")).unwrap();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize, other: f64| args.get(i).and_then(|a| a.parse().ok()).unwrap_or(other);
    match args.first().map(String::as_str) {
        Some("speed") => {
            for fine in [1, 2] {
                let mut w = World::new(&content, Start { fine, ..START }).unwrap();
                while w.cruising {
                    w.step();
                }
                let (begin, from) = (Instant::now(), w.time());
                let mut worst = 0.0f64;
                while w.time() < from + 3.0 / fine as f64 {
                    let t = Instant::now();
                    for _ in 0..100 * fine {
                        w.step();
                    }
                    worst = worst.max(t.elapsed().as_secs_f64() / 0.1);
                }
                let part = begin.elapsed().as_secs_f64() / (w.time() - from);
                println!("detail {fine}: {:.2} s of work per second of crash, worst moment {worst:.2}; {} plates, {} cracks",
                    part, w.ships.iter().map(|s| s.built.shell.plates.len()).sum::<usize>(), w.ships.iter().map(|s| s.built.shell.cracks.len()).sum::<usize>());
            }
        }
        Some("rescue") => {
            // The same crash without help, and with the built-in adviser.
            // "ships rescue 45 0.1", or an attack: "ships rescue 0 0.1 which level".
            let start = Start { speed: n(1, 60.0), aim: n(2, START.aim), attack: args.get(4).map(|_| (n(3, 0.0) as usize, n(4, 0.0) as usize)), ..START };
            let show = |o: ships::rescue::Outcome| format!("score {:.0}, {} of {} with air, {} escaped, {} lost, air {:.2}, engine {}", o.score, o.with_air, o.people, o.escaped, o.lost, o.air, o.engine);
            println!("{} m/s at {}\n  alone:  {}", start.speed, start.aim, show(ships::rescue::without_help(World::new(&content, start).unwrap(), start.attack.is_none() as usize, ships::rescue::LASTS)));
            for every in [false, true] {
                let mut w = World::new(&content, start).unwrap();
                let mut game = ships::rescue::Rescue::new(w.target());
                let mut given = vec![];
                let clock = Instant::now();
                while game.left(&w) > 0.0 {
                    w.step();
                    game.step(&mut w);
                    if every && !w.ships[game.ship].doors_shut {
                        w.ships[game.ship].order(true, true, true);
                    }
                    if !every && w.steps % 100 == 0 && !w.cruising {
                        if let Some(o) = game.advice(&w) {
                            game.order(&w, o);
                            given.push(format!("{:.1}:{o:?}", w.time() - w.first_hit));
                        }
                    }
                }
                let s = &w.ships[game.ship];
                println!("  [{:.1}s work] {} torn, {} holes, {} bursts, {} rocks, {} shots, pieces {:.2?}, fuel {:.2}, worst {:.0} bar", clock.elapsed().as_secs_f64(), s.built.shell.torn.len(),
                    s.strike.holes.len(), s.strike.bursts.len(), s.strike.rocks.len(), s.strike.shots.len(), s.pieces, s.tank("fuel"), s.worst_pressure);
                println!("  computers {:?}, {} rooms obey, pods {} away {} lost", s.computers.iter().map(|c| c.works).collect::<Vec<_>>(), s.obeys.iter().filter(|o| **o).count(), s.pods.iter().filter(|p| p.berth == mechanics::evacuate::Berth::Away).count(), s.pods.iter().filter(|p| p.berth == mechanics::evacuate::Berth::Lost).count());
                println!("  {} {} {}", if every { "all shut before:" } else { "helped:" }, show(game.outcome(&w)), given.join(" "));
            }
        }
        Some("can") => {
            let mut w = World::can(&content, n(1, 1.0)).unwrap();
            for i in 0..3000 {
                w.step();
                if i % 200 == 0 {
                    let s = &w.ships[0];
                    println!("{:.2} ms: {:.1} bar, {} cracks, {} torn off, {} pieces, speed {:.0}", w.time() * 1e3, s.rooms.pressure(0) / 1e5,
                        s.built.shell.cracks.len(), s.built.shell.torn.len(), s.built.shell.parts().1.len(),
                        s.built.shell.joints.iter().map(|j| j.speed.length()).fold(0.0, f64::max));
                }
            }
        }
        _ => {
            let mut w = World::new(&content, Start { speed: n(0, START.speed), angle: n(1, 90.0f64).to_radians(), fine: n(3, 1.0) as usize, aim: n(4, START.aim), ..START }).unwrap();
            let s = &w.ships[0];
            println!("{} rooms, {} plates, {} joints, {} bars, {} doors, {:.0} t, {:.0} t added", s.kinds.len(), s.built.shell.plates.len(),
                s.built.shell.joints.len(), s.built.shell.bars.len(), s.built.doors.len(), s.mass / 1e3, s.built.shell.added_mass / 1e3);
            println!("{} things", s.things.len());
            let (mut seen, mut next) = (0, 0.0);
            let begin = Instant::now();
            while w.time() < n(2, 6.0) {
                w.step();
                for e in &w.events[seen..] {
                    let name = e.room.map_or("", |r| &w.ships[e.ship].kinds[r as usize].name);
                    println!("{:6.2} s ship {} {:?} {name} {:.1}", e.time, e.ship + 1, e.kind, e.value);
                }
                seen = w.events.len();
                if w.time() > next {
                    next += 0.5;
                    for s in &w.ships {
                        let sh = &s.built.shell;
                        println!("   -- {:.1} s [{:.1}s real] contacts {} cracks {} torn {} pieces {:.2?} air {:.2} fuel {:.2} loose {} out {} worst {:.1} bar given {:.1?} v {:.1?} fastest {:.0} bent {:.0} MJ kin {:.0} MJ", w.time(), begin.elapsed().as_secs_f64(), w.touch.contacts,
                            sh.cracks.len(), sh.torn.len(), s.pieces, s.air(), s.tank("fuel"), s.things.iter().filter(|t| t.floor.is_none()).count(), s.overboard, s.worst_pressure, (s.given * (1.0 / s.mass)).array(), s.velocity().array(),
                            sh.joints.iter().filter(|j| j.plates > 0).map(|j| j.speed.length()).fold(0.0, f64::max), sh.bent_energy / 1e6, sh.energy() / 1e6);
                    }
                }
            }
        }
    }
}
