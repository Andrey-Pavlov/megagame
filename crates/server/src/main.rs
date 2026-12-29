//! The invisible simulation server. It listens only on this PC.
//!   ship-sim <port> <content folder>
#![cfg_attr(windows, windows_subsystem = "windows")]

mod session;

use session::Session;
use sim::content::Content;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

const FRAME: Duration = Duration::from_millis(16);
const WAIT_FOR_CLIENT: Duration = Duration::from_secs(30);
const LONGEST_LINE: usize = 1000;

fn load(folder: &str) -> Result<Session, String> {
    let file = |n: &str| {
        let path = format!("{folder}/{n}.txt");
        std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))
    };
    Session::new(Content::load(&file("materials")?, &file("ammo")?, &file("weapons")?)?)
}

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let port = args.get(1).and_then(|p| p.parse::<u16>().ok()).unwrap_or(47103);
    let folder = args.get(2).map_or("content", String::as_str);
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    listener.set_nonblocking(true)?;
    let start = Instant::now();
    let client = loop {
        match listener.accept() {
            Ok((client, _)) => break client,
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                if start.elapsed() > WAIT_FOR_CLIENT {
                    return Ok(());
                }
                std::thread::sleep(FRAME);
            }
            Err(e) => return Err(e),
        }
    };
    client.set_nodelay(true)?;
    client.set_nonblocking(false)?;
    match load(folder) {
        Ok(session) => serve(client, session),
        Err(problem) => {
            let mut client = client;
            // Spaces separate values, so the text travels with underscores.
            client.write_all(format!("problem {}\n", problem.replace(' ', "_")).as_bytes())
        }
    }
}

/// Runs until the client goes away, then the whole program ends.
fn serve(mut client: TcpStream, mut session: Session) -> std::io::Result<()> {
    let mut reader = client.try_clone()?;
    let (send, lines) = std::sync::mpsc::channel::<String>();
    std::thread::spawn(move || {
        let (mut held, mut buffer) = (Vec::new(), [0u8; 512]);
        while let Ok(n) = reader.read(&mut buffer) {
            if n == 0 || held.len() > LONGEST_LINE {
                return;
            }
            held.extend_from_slice(&buffer[..n]);
            while let Some(end) = held.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = held.drain(..=end).collect();
                if send.send(String::from_utf8_lossy(&line).into_owned()).is_err() {
                    return;
                }
            }
        }
    });
    let mut last = Instant::now();
    loop {
        // Sleeps until a command arrives or the frame is over.
        let mut out = String::new();
        let frame_end = last + FRAME;
        loop {
            let left = frame_end.saturating_duration_since(Instant::now());
            match lines.recv_timeout(left) {
                Ok(line) => session.receive(&line, &mut out),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => break,
                Err(_) => return Ok(()),
            }
        }
        let now = Instant::now();
        session.advance((now - last).as_secs_f64(), &mut out);
        last = now;
        client.write_all(out.as_bytes())?;
    }
}
