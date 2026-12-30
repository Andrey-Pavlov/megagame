//! Turns the content files into materials, ammo and weapons.

use mechanics::{cavity::Soft, datafile::{read, Entry}, flight::Flyer, math::PI, solid::Body};
use crate::{AmmoId, MaterialId, WeaponId};

pub struct Material {
    pub name: String,
    pub density: f64,
    pub toughness: f64,
    pub spring: f64,
    pub bounce: f64,
}

impl Material {
    pub fn soft(&self) -> Soft {
        let edge = crate::BLOCK_HEIGHT / 2.0;
        Soft { density: self.density, spring: self.spring, bounce: self.bounce, edge }
    }
}

pub struct Ammo {
    pub name: String,
    pub body: Body,
    /// (speed, drag) pairs with rising speed.
    pub air_drag: Vec<(f64, f64)>,
}

impl Ammo {
    pub fn flyer(&self) -> Flyer<'_> {
        Flyer { drag: &self.air_drag, radius: self.body.radius, mass: self.body.mass }
    }
}

fn outline(e: &Entry) -> Result<Vec<(f64, f64)>, String> {
    let o = e.curve("outline")?;
    if o.len() < 2 || o[0].0 != 0.0 || o.iter().all(|p| p.1 == 0.0) {
        return Err(format!("[{}] 'outline' must start at 0 and have some width", e.name));
    }
    Ok(o)
}

pub struct Weapon {
    pub name: String,
    pub ammo: AmmoId,
    pub muzzle_speed: f64,
    /// Turns of the bullet when it leaves the barrel, in radians per second.
    pub spin: f64,
}

pub struct Content {
    pub materials: Vec<Material>,
    pub ammo: Vec<Ammo>,
    pub weapons: Vec<Weapon>,
}

impl Content {
    pub fn load(materials: &str, ammo: &str, weapons: &str) -> Result<Content, String> {
        let materials = read(materials)?
            .into_iter()
            .map(|e| {
                Ok(Material {
                    density: e.above_zero("density")?,
                    toughness: e.number("toughness")?,
                    spring: e.number("spring")?,
                    bounce: e.number("bounce")?.min(0.9),
                    name: e.name,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let ammo = read(ammo)?
            .into_iter()
            .map(|e| {
                Ok(Ammo {
                    body: Body::new(&outline(&e)?, e.above_zero("mass")?),
                    air_drag: e.curve("air_drag")?,
                    name: e.name,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let weapons = read(weapons)?
            .into_iter()
            .map(|e| {
                let wanted = e.text("ammo")?;
                let id = ammo
                    .iter()
                    .position(|a| a.name == wanted)
                    .ok_or(format!("[{}] uses unknown ammo '{wanted}'", e.name))?;
                Ok(Weapon {
                    ammo: AmmoId(id),
                    muzzle_speed: e.above_zero("muzzle_speed")?,
                    spin: 2.0 * PI * e.above_zero("muzzle_speed")? / e.above_zero("twist")?,
                    name: e.name,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        // Flight in air assumes that spin keeps the point forward. Check it.
        if let Some(air) = materials.iter().find(|m| m.name == "air") {
            for w in &weapons {
                let body = &ammo[w.ammo.0].body;
                if body.stability(air.density, w.muzzle_speed, w.spin) < 1.0 {
                    return Err(format!("[{}] spins its bullet too slowly to fly straight", w.name));
                }
            }
        }
        Ok(Content { materials, ammo, weapons })
    }

    pub fn material_id(&self, name: &str) -> Result<MaterialId, String> {
        let found = self.materials.iter().position(|m| m.name == name);
        found.map(MaterialId).ok_or(format!("unknown material '{name}'"))
    }

    pub fn weapon_id(&self, name: &str) -> Result<WeaponId, String> {
        let found = self.weapons.iter().position(|w| w.name == name);
        found.map(WeaponId).ok_or(format!("unknown weapon '{name}'"))
    }
}
