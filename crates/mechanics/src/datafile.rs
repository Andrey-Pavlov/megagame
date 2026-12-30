//! Reads simple text files: [name] starts an entry, "key = value" fills it,
//! "#" starts a comment. Mistakes give a message that names the entry.

pub struct Entry {
    pub name: String,
    values: Vec<(String, String)>,
}

impl Entry {
    pub fn text(&self, key: &str) -> Result<&str, String> {
        self.values
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
            .ok_or(format!("[{}] has no '{key}'", self.name))
    }

    /// Every value of a key that may appear more than once, in file order.
    pub fn all<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a str> {
        self.values.iter().filter(move |(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    /// Every number in the content files is zero or more.
    pub fn number(&self, key: &str) -> Result<f64, String> {
        match self.text(key)?.parse::<f64>() {
            Ok(v) if v.is_finite() && v >= 0.0 => Ok(v),
            _ => Err(format!("[{}] '{key}' must be a number, zero or more", self.name)),
        }
    }

    /// "a:b" pairs in which a rises.
    pub fn curve(&self, key: &str) -> Result<Vec<(f64, f64)>, String> {
        let bad = || format!("[{}] '{key}' must be a:b pairs in which a rises", self.name);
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

    pub fn above_zero(&self, key: &str) -> Result<f64, String> {
        match self.number(key)? {
            v if v > 0.0 => Ok(v),
            _ => Err(format!("[{}] '{key}' must be more than zero", self.name)),
        }
    }
}

pub fn read(text: &str) -> Result<Vec<Entry>, String> {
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
