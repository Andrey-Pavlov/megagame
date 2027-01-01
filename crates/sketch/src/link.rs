//! Starts the simulation program and passes lines of text to and from it.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

const TRY_FOR: Duration = Duration::from_secs(20);
const SILENCE: Duration = Duration::from_secs(60);

pub struct Link {
    program: Child,
    read: BufReader<TcpStream>,
    write: TcpStream,
}

impl Link {
    pub fn start(program: &Path, content: &Path, scene: &str) -> Result<Link, String> {
        // Ask the system for a free number, then hand it on.
        let port = TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).map_err(|e| e.to_string())?.port();
        let mut child = Command::new(program).arg(port.to_string()).arg(content).arg(scene).spawn()
            .map_err(|e| format!("{}: {e}", program.display()))?;
        let begun = Instant::now();
        let connected = loop {
            match TcpStream::connect(("127.0.0.1", port)) {
                Ok(s) => break Ok(s),
                Err(e) if begun.elapsed() > TRY_FOR => break Err(e),
                Err(_) => std::thread::sleep(Duration::from_millis(50)),
            }
        };
        let ready = connected.and_then(|s| {
            s.set_nodelay(true)?;
            s.set_read_timeout(Some(SILENCE))?;
            Ok((s.try_clone()?, s))
        });
        match ready {
            Ok((read, write)) => Ok(Link { program: child, read: BufReader::new(read), write }),
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                Err(format!("the simulation does not answer: {e}"))
            }
        }
    }

    pub fn send(&mut self, line: &str) -> Result<(), String> {
        self.write.write_all(format!("{line}\n").as_bytes()).map_err(|e| e.to_string())
    }

    pub fn line(&mut self) -> Result<String, String> {
        let mut line = String::new();
        match self.read.read_line(&mut line) {
            Ok(0) => Err("the simulation stopped".into()),
            Ok(_) => Ok(line.trim_end().into()),
            Err(e) => Err(format!("the simulation went silent: {e}")),
        }
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        let _ = self.program.kill();
        let _ = self.program.wait();
    }
}

/// Packed lists: base64 of 4-byte numbers, lowest byte first. "-" or nothing is an empty list.
fn bytes(word: &str) -> Vec<u8> {
    let (mut out, mut held, mut bits) = (Vec::with_capacity(word.len() / 4 * 3), 0u32, 0);
    for c in word.trim_end_matches('=').bytes() {
        let six = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return vec![],
        };
        held = held << 6 | six as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
        }
    }
    out
}

pub fn floats(word: &str) -> Vec<f32> {
    bytes(word).chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()
}

pub fn ids(word: &str) -> Vec<u32> {
    bytes(word).chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()
}

#[cfg(test)]
mod tests {
    /// Packed numbers come out as they went in, and an empty list stays empty.
    #[test]
    fn packed_numbers_are_read_back() {
        assert_eq!(super::floats("AACAPwAAAMA="), [1.0, -2.0]);
        assert_eq!(super::ids("AQAAAAABAAA="), [1, 256]);
        assert!(super::floats("-").is_empty() && super::ids("").is_empty());
    }
}
