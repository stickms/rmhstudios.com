//! `rmh-crossing`: the way between the players of a hosted world, UDP (docs/hosted-worlds.md). Its own process beside
//! the site: it needs no database, and a deploy that does not change it leaves it running.
//!
//! CROSSING_SECRET       at least 32 letters, the same as the site's
//! CROSSING_PORT         the main port (24600). The lines take the ports after it
//! CROSSING_LINES        how many guests at once (400)
//! CROSSING_LINE_BYTES   bytes a second for one guest, both ways together (1000000)
//! CROSSING_TOTAL_BYTES  the same for all of them (25000000)
//! CROSSING_BIND         the address it listens on (0.0.0.0)
//! CROSSING_HEALTH_PORT  TCP, on this machine only (24600)
//!
//! `rmh-crossing health` asks the one that runs, for Docker. The site asks for the same numbers over the main port.

mod crossing;
mod packet;

use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::process::ExitCode;
use std::str::FromStr;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

use crossing::{Clock, Counts, Crossing, Options};

/// Compose hands on a variable that is not set as an empty one.
fn setting<T: FromStr>(name: &str, fallback: T) -> Result<T, String> {
    match std::env::var(name) {
        Ok(value) if !value.is_empty() => value.parse().map_err(|_| format!("{name} is not usable: {value}")),
        _ => Ok(fallback),
    }
}

fn options() -> Result<Options, String> {
    let options = Options {
        secret: std::env::var("CROSSING_SECRET").unwrap_or_default(),
        bind: setting("CROSSING_BIND", Ipv4Addr::UNSPECIFIED)?,
        port: setting("CROSSING_PORT", 24600)?,
        lines: setting("CROSSING_LINES", 400)?,
        line_bytes: setting("CROSSING_LINE_BYTES", 1_000_000)?,
        total_bytes: setting("CROSSING_TOTAL_BYTES", 25_000_000)?,
    };
    if options.secret.len() < 32 {
        return Err("CROSSING_SECRET is missing or shorter than 32 letters. The site needs the same one.".into());
    }
    if options.port == 0 || options.lines == 0 || options.port.checked_add(options.lines).is_none() {
        return Err("CROSSING_PORT and CROSSING_LINES leave no ports for the lines.".into());
    }
    Ok(options)
}

fn serve(port: u16) -> Result<(), String> {
    let options = options()?;
    let main = options.port;
    let last = main + options.lines;
    let crossing =
        Crossing::open(options, Clock::now()).map_err(|error| format!("could not open UDP {main}: {error}"))?;
    let health = TcpListener::bind((Ipv4Addr::LOCALHOST, port))
        .map_err(|error| format!("could not open TCP {port}: {error}"))?;
    let counts = crossing.counts();
    std::thread::spawn(move || {
        for asker in health.incoming().flatten() {
            let _ = tell(asker, &counts);
        }
    });
    println!("[crossing] open on UDP {main} to {last}");
    crossing.run().map_err(|error| error.to_string())
}

fn tell(mut asker: TcpStream, counts: &Counts) -> io::Result<()> {
    asker.set_read_timeout(Some(Duration::from_secs(2)))?;
    asker.set_write_timeout(Some(Duration::from_secs(2)))?;
    let _ = asker.read(&mut [0; 1024])?;
    let ok = Clock::now().unix.saturating_sub(counts.alive.load(Relaxed)) < 10;
    let body = serde_json::json!({
        "ok": ok,
        "hosts": counts.hosts.load(Relaxed),
        "lines": counts.lines.load(Relaxed),
        "free": counts.free.load(Relaxed),
        "bytes": counts.bytes.load(Relaxed),
        "packets": counts.packets.load(Relaxed),
        "dropped": counts.dropped.load(Relaxed),
    })
    .to_string();
    let status = if ok { "200 OK" } else { "503 Service Unavailable" };
    write!(
        asker,
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

fn ask(port: u16) -> io::Result<bool> {
    let mut there = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port)), Duration::from_secs(3))?;
    there.set_read_timeout(Some(Duration::from_secs(3)))?;
    there.write_all(b"GET /health HTTP/1.1\r\nHost: localhost\r\n\r\n")?;
    let mut answer = String::new();
    there.read_to_string(&mut answer)?;
    Ok(answer.starts_with("HTTP/1.1 200"))
}

fn main() -> ExitCode {
    let done = setting("CROSSING_HEALTH_PORT", 24600).and_then(|port| match std::env::args().nth(1).as_deref() {
        Some("health") => match ask(port) {
            Ok(true) => Ok(()),
            Ok(false) => Err("it hangs".into()),
            Err(error) => Err(error.to_string()),
        },
        _ => serve(port),
    });
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("[crossing] {why}");
            ExitCode::FAILURE
        }
    }
}
