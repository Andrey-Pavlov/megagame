//! Does cover work at every corner? Puts the player beside many real edges in the city,
//! looking at the thing in front from several angles, and tries blind fire and aiming.
//! cargo run --release -p street --example corners [how many places] [list]
use mechanics::space::v3;
use street::{world::Command, World};
fn text(n: &str) -> String {
    std::fs::read_to_string(format!("{}/../../content/{n}.txt", env!("CARGO_MANIFEST_DIR"))).unwrap()
}
fn wait(w: &mut World, seconds: f64) {
    let end = w.time + (seconds * 1e6) as u64;
    while w.time < end {
        w.step();
    }
}
/// How far to the side the way ahead is free at breast height, if it is blocked here.
fn edge(w: &World, yaw: f64) -> Option<f64> {
    let feet = w.player.body.feet;
    let (sy, cy) = yaw.sin_cos();
    let (ahead, right) = (v3(-sy, 0.0, -cy), v3(cy, 0.0, -sy));
    let free = |d: f64| [1.15, 1.43].iter().all(|h| w.scene.look(feet + v3(0.0, *h, 0.0) + right * d, ahead, 3.0).is_none());
    let blocked = [1.0, 1.43, 1.6].iter().all(|h| w.scene.look(feet + v3(0.0, *h, 0.0), ahead, 1.1).is_some());
    blocked.then(|| (1..=16).flat_map(|k| [0.05 * k as f64, -0.05 * k as f64]).find(|&d| w.scene.look(feet + v3(0.0, 1.3, 0.0), right * d.signum(), d.abs() + 0.2).is_none() && free(d))).flatten()
}
fn main() {
    let many: usize = std::env::args().nth(1).and_then(|v| v.parse().ok()).unwrap_or(80);
    let list = std::env::args().nth(2).is_some();
    let mut w = World::with_city(&text("materials"), &text("ammo"), &text("weapons"), &text("holds"), &text("street_car"), &text("street_house"), &text("city")).unwrap();
    w.populate(&text("body"), &format!("{}\n[team one]\nside = 0\npeople = player -5 5 0\n[team two]\nside = 1\npeople = soldier 30 -15 0\n", text("folk"))).unwrap();
    w.folk.calm = true;
    wait(&mut w, 0.1);
    let mut places = vec![];
    for i in (0..w.folk.map.walls.len()).filter(|&i| w.folk.map.free(i)) {
        let m = w.folk.map.middle(i);
        if w.folk.map.around(i).all(|(j, _)| w.folk.tall[j] < 1.5) || m[0].hypot(m[1]) > 28.0 {
            continue;
        }
        for k in 0..12 {
            places.push((m, k as f64 * std::f64::consts::TAU / 12.0));
        }
    }
    let (mut all, mut known, mut blind, mut past, mut aimed, mut steady) = (0, 0, 0, 0, 0, 0);
    let mut k = 0usize;
    while all < many && k < places.len() * 3 {
        // Spread over the whole city, always in the same order.
        let (m, yaw) = places[(k * 7919) % places.len()];
        k += 1;
        w.player.body.feet = v3(m[0], w.player.body.feet.y, m[1]);
        w.player.body.speed = v3(0.0, 0.0, 0.0);
        w.player.home = None;
        if edge(&w, yaw).is_none() {
            continue;
        }
        w.command(Command::Look { yaw, pitch: 0.0 });
        wait(&mut w, 0.5);
        let Some(far) = edge(&w, yaw).filter(|_| w.player.body.feet.y.abs() < 0.3) else { continue };
        let feet = w.player.body.feet;
        all += 1;
        let cover = w.player.cover;
        let held = w.folk.all[0].held;
        w.folk.all[0].arms[held].rounds = 30;
        w.command(Command::Trigger(true));
        let mut out = false;
        let mut clear = 0;
        for _ in 0..12 {
            wait(&mut w, 0.05);
            let b = &w.folk.all[0].blind;
            out |= b.side != 0.0 && b.to.is_some() && b.ready();
            let v = w.view();
            clear += usize::from(w.scene.look(v.muzzle, v.barrel, 2.0).is_none() && b.to.is_some());
        }
        w.command(Command::Trigger(false));
        wait(&mut w, 1.0);
        w.command(Command::Stance { sprint: false, crouch: false, aim: true });
        wait(&mut w, 0.7);
        let v = w.view();
        let free = w.scene.look(v.muzzle, v.barrel, 2.0).is_none();
        let (sy, cy) = yaw.sin_cos();
        let right = v3(cy, 0.0, -sy);
        let seen = format!("moved {:.2} shoulder {:.2} camera {:.2} barrel {:.2} target {:.1} m, hits after {:?}, lean {:.2}", (w.player.body.feet - feet).dot(right), (v.shoulder - feet).dot(right), (v.camera - feet).dot(right), v.barrel.dot(right), v.reach, w.scene.look(v.muzzle, v.barrel, 2.0).map(|l| l.0), w.folk.all[0].lean);
        w.command(Command::Stance { sprint: false, crouch: false, aim: false });
        wait(&mut w, 0.8);
        let back = (w.player.body.feet - feet).length() < 0.25;
        known += usize::from(cover.is_some());
        blind += usize::from(out);
        past += usize::from(clear >= 4);
        aimed += usize::from(free);
        steady += usize::from(back);
        if list && !(cover.is_some() && out && clear >= 4 && free) {
            println!("{:6.2} {:6.2} turn {:4.0} edge {far:5.2}: cover {:?} blind {out} past {clear} aim {free} back {back} {seen}", feet.x, feet.z, yaw.to_degrees(), cover.map(|c| c.over));
        }
    }
    println!("{all} places beside an edge: taken as cover {known}, weapon out at the side {blind}, barrel past the edge {past}, aiming gets past it {aimed}, back behind it afterwards {steady}");

    // E: from open places, looking somewhere.
    let (mut asked, mut found, mut there, mut hid, mut off, mut far, mut slowest, mut k) = (0, 0, 0, 0, 0.0, 0.0, 0.0f64, 0usize);
    let free: Vec<[f64; 2]> = (0..w.folk.map.walls.len()).filter(|&i| w.folk.map.free(i)).map(|i| w.folk.map.middle(i)).filter(|m| m[0].hypot(m[1]) < 24.0).collect();
    while asked < many / 2 {
        let m = free[(k * 104729) % free.len()];
        let yaw = k as f64 * 2.4;
        k += 1;
        w.player.body.feet = v3(m[0], 0.0, m[1]);
        w.player.body.speed = v3(0.0, 0.0, 0.0);
        w.command(Command::Look { yaw, pitch: -0.03 });
        wait(&mut w, 0.4);
        let feet = w.player.body.feet;
        if feet.y.abs() > 0.2 {
            continue;
        }
        asked += 1;
        let t = std::time::Instant::now();
        w.command(Command::Cover);
        slowest = slowest.max(t.elapsed().as_secs_f64() * 1e3);
        let Some(s) = w.player.run_to else {
            if list { println!("{:6.2} {:6.2} turn {:4.0}: nothing", feet.x, feet.z, yaw.to_degrees() % 360.0) }
            continue;
        };
        found += 1;
        let (dx, dz) = (s.at[0] - feet.x, s.at[1] - feet.z);
        let (sy, cy) = yaw.sin_cos();
        let (along, beside) = (-(dx * sy + dz * cy), dx * cy - dz * sy);
        off += beside.atan2(along).abs().to_degrees();
        far += dx.hypot(dz);
        let start = w.time;
        while w.player.run_to.is_some() && w.time < start + 7_000_000 {
            wait(&mut w, 0.05);
        }
        let took = (w.time - start) as f64 * 1e-6;
        wait(&mut w, 0.5);
        let left = (w.player.body.feet.x - s.at[0]).hypot(w.player.body.feet.z - s.at[1]);
        there += usize::from(left < 0.5);
        hid += usize::from(w.player.cover.is_some());
        if list {
            println!("{:6.2} {:6.2} turn {:4.0}: {along:5.1} m ahead, {beside:5.1} m beside, {took:.1} s, {left:.2} m short, in cover {}", feet.x, feet.z, yaw.to_degrees() % 360.0, w.player.cover.is_some());
        }
    }
    let f = found as f64;
    println!("E pressed {asked} times: cover found {found}, arrived {there}, hidden there {hid}, on average {:.0} degrees off the view and {:.1} m away, search took at most {slowest:.1} ms", off / f, far / f);
}
