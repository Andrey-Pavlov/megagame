//! Making somebody whole again at once: new flesh, bones and gear where the old ones
//! are. Nothing in a battle does this by itself; it is there for trying things out.

use crate::{folk::UP, world::World};
use mechanics::{resolve::Resolve, space::{Turn, ZERO}, vitals::Voice};

impl World {
    /// Heals everything, lost limbs too. Who lies there unconscious wakes up and gets up
    /// with the same muscles as always. Limbs that came off stay where they are.
    pub fn mend(&mut self, who: usize) {
        if who >= self.folk.all.len() {
            return;
        }
        // Where everything is now; what is missing starts at the joint it came from.
        let count = self.folk.plan.parts.len();
        let mut places = vec![];
        for part in 0..count {
            let f = &self.folk.all[who];
            let p = &f.plan.parts[part];
            let old = self.scene.solids[f.mains[part].0].body.filter(|_| f.joined[part] && f.vitals.there[part]);
            places.push(match (old, p.parent) {
                (Some(b), _) => { let b = &self.loose.bodies[b]; (b.to_world(p.joint), b.turn, b.speed, b.spin) }
                (None, Some(up)) => { let (_, turn, speed, spin): (_, _, _, _) = places[up]; (self.on_body(who, up, p.joint), turn, speed, spin) }
                (None, None) => (self.folk.all[who].body.feet + UP * 0.9, Turn::NONE, ZERO, ZERO),
            });
        }
        let f = &self.folk.all[who];
        let limp = f.limp;
        let gone: Vec<usize> = (0..count).filter(|&i| f.joined[i] && f.vitals.there[i]).filter_map(|i| self.scene.solids[f.mains[i].0].body).collect();
        for b in gone {
            self.loose.bodies[b].alive = false;
            for p in self.loose.bodies[b].parts.clone() {
                self.vanish(crate::scene::SolidId(p as usize));
            }
        }
        let (mains, solids) = self.flesh(who, &self.folk.all[who].forms.clone());
        for (i, id) in mains.iter().enumerate() {
            let (at, turn, speed, spin) = places[i];
            let joint = self.folk.all[who].plan.parts[i].joint;
            let b = &mut self.loose.bodies[self.scene.solids[id.0].body.unwrap()];
            b.lead(at + turn.table().of(b.middle - joint), turn, 0.004);
            b.speed = speed;
            b.spin = spin;
            if limp {
                b.release();
            }
        }
        let (vitals, frame) = (self.health_of(&self.folk.all[who].plan, who, self.folk.all[who].skill.training), self.frame_of(&self.folk.all[who].plan, &mains));
        let f = &mut self.folk.all[who];
        (f.mains, f.solids, f.vitals, f.frame) = (mains, solids, vitals, frame);
        f.joined = vec![true; count];
        f.pending.clear();
        (f.voice, f.clutch, f.cramp, f.hand, f.aids) = (Voice::Calm, 0.0, 0, 1, None);
        f.resolve = Resolve { strain: 0.0, broken: None, ..f.resolve };
        f.going.effort.left = f.going.effort.store;
        f.soles = Default::default();
        if who == 0 {
            self.player.going.effort = self.folk.all[0].going.effort.clone();
            self.player.cover = None;
        }
        if limp {
            self.tie_up(who);
        }
    }
}
