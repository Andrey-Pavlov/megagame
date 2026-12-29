//! Reads the content files: [name] starts an entry, "key = value" fills it,
//! "#" starts a comment.

use crate::{AmmoId, MaterialId, WeaponId};

pub struct Material {
    pub name: String,
    pub density: f64,
    pub toughness: f64,
    pub tumble: f64,
    pub turn_drag: f64,
    pub spring: f64,
    pub inertia: f64,
    pub bounce: f64,
    pub lift: f64,
}

pub struct Ammo {
    pub name: String,
    pub mass: f64,
    pub diameter: f64,
    pub length: f64,
    pub turn_inertia: f64,
    pub drag_nose: f64,
    pub drag_side: f64,
    pub drag_base: f64,
    /// (speed, drag) pairs with rising speed.
    pub air_drag: Vec<(f64, f64)>,
}

impl Ammo {
    pub fn drag_in_air(&self, speed: f64) -> f64 {
        let c = &self.air_drag;
        let n = c.iter().position(|p| p.0 > speed).unwrap_or(c.len());
        if n == 0 || n == c.len() {
            return c[n.min(c.len() - 1)].1;
        }
        let (a, b) = (c[n - 1], c[n]);
        a.1 + (b.1 - a.1) * (speed - a.0) / (b.0 - a.0)
    }
}

pub struct Weapon {
    pub name: String,
    pub ammo: AmmoId,
    pub muzzle_speed: f64,
}

pub struct Content {
    pub materials: Vec<Material>,
    pub ammo: Vec<Ammo>,
    pub weapons: Vec<Weapon>,
}

struct Entry {
    name: String,
    values: Vec<(String, String)>,
}

impl Entry {
    fn text(&self, key: &str) -> Result<&str, String> {
        self.values
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
            .ok_or(format!("[{}] has no '{key}'", self.name))
    }

    /// Every number in the content files is zero or more.
    fn number(&self, key: &str) -> Result<f64, String> {
        match self.text(key)?.parse::<f64>() {
            Ok(v) if v.is_finite() && v >= 0.0 => Ok(v),
            _ => Err(format!("[{}] '{key}' must be a number, zero or more", self.name)),
        }
    }

    /// "speed:value" pairs with rising speed.
    fn curve(&self, key: &str) -> Result<Vec<(f64, f64)>, String> {
        let bad = || format!("[{}] '{key}' must be speed:value pairs with rising speed", self.name);
        let mut pairs: Vec<(f64, f64)> = vec![];
        for word in self.text(key)?.split_whitespace() {
            let (a, b) = word.split_once(':').ok_or_else(bad)?;
            let (a, b): (f64, f64) = (a.parse().map_err(|_| bad())?, b.parse().map_err(|_| bad())?);
            let rising = pairs.last().map_or(true, |p| a > p.0);
            if !a.is_finite() || !b.is_finite() || b < 0.0 || !rising {
                return Err(bad());
            }
            pairs.push((a, b));
        }
        if pairs.is_empty() { Err(bad()) } else { Ok(pairs) }
    }

    fn above_zero(&self, key: &str) -> Result<f64, String> {
        match self.number(key)? {
            v if v > 0.0 => Ok(v),
            _ => Err(format!("[{}] '{key}' must be more than zero", self.name)),
        }
    }
}

fn read(text: &str) -> Result<Vec<Entry>, String> {
    let mut entries: Vec<Entry> = vec![];
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            entries.push(Entry { name: name.to_string(), values: vec![] });
        } else {
            let bad = || format!("line {}: cannot read '{line}'", n + 1);
            let (k, v) = line.split_once('=').ok_or_else(bad)?;
            let entry = entries.last_mut().ok_or_else(bad)?;
            entry.values.push((k.trim().to_string(), v.trim().to_string()));
        }
    }
    Ok(entries)
}

impl Content {
    pub fn load(materials: &str, ammo: &str, weapons: &str) -> Result<Content, String> {
        let materials = read(materials)?
            .into_iter()
            .map(|e| {
                Ok(Material {
                    density: e.above_zero("density")?,
                    toughness: e.number("toughness")?,
                    tumble: e.number("tumble")?,
                    turn_drag: e.number("turn_drag")?,
                    spring: e.number("spring")?,
                    inertia: e.above_zero("inertia")?,
                    bounce: e.number("bounce")?.min(0.9),
                    lift: e.number("lift")?,
                    name: e.name,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let ammo = read(ammo)?
            .into_iter()
            .map(|e| {
                Ok(Ammo {
                    mass: e.above_zero("mass")?,
                    diameter: e.above_zero("diameter")?,
                    length: e.above_zero("length")?,
                    turn_inertia: e.above_zero("turn_inertia")?,
                    drag_nose: e.number("drag_nose")?,
                    drag_side: e.number("drag_side")?,
                    drag_base: e.number("drag_base")?,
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
                    name: e.name,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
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
