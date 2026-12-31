//! `rmh-tf2-server`: a dedicated TF2 match server (docs/rust-source.md).
//!
//! ```text
//! RMH_TF2_SECRET=… rmh-tf2-server --assets <tree> --map cp_dustbowl --room ABCDEF [--listen 127.0.0.1:27015]
//! RMH_TF2_SECRET=… rmh-tf2-server --bsp <file> --mode cp --map cp_x --room ABCDEF
//! RMH_TF2_SECRET=… rmh-tf2-server --assets <tree> --room ABCDEF --restore <file saved with `save <file>`>
//! RMH_TF2_SECRET=… rmh-tf2-server ticket --room ABCDEF --user <account id> --name <name> [--hours 4]
//! ```
//!
//! Without the secret nothing starts, so nobody can join who was not given a ticket.

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    match native::run(std::env::args().skip(1).collect()) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("rmh-tf2-server: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use source_formats::fs::DirSource;
    use source_server::door::{Door, DoorOptions};
    use source_server::host::{MatchOptions, StandStillBrain, Tf2MatchHost};
    use source_server::level::{Level, load_bsp, load_package};
    use source_server::server::{LoadLevel, Server};
    use source_server::ticket::{Secret, Ticket};
    use source_sim::game::data::find_tf2_local_map;
    use source_sim::net::lobby::is_room_code;
    use std::collections::HashMap;
    use std::io::BufRead;
    use std::time::{SystemTime, UNIX_EPOCH};

    /// The modes whose rules are all here: flags and the payload's train are not written, so their maps cannot be won.
    fn playable(mode: &str) -> Result<(), String> {
        if ["cp", "cp_ad", "koth", "arena"].contains(&mode) {
            Ok(())
        } else {
            Err(format!("the mode \"{mode}\" cannot be played here yet (cp, cp_ad, koth and arena can)"))
        }
    }

    /// A published map's level from an asset tree, and its mode.
    fn published(assets: &str, map: &str) -> Result<(Level, String), String> {
        let info = find_tf2_local_map(map).ok_or_else(|| format!("unknown map \"{map}\""))?;
        playable(&info.mode)?;
        Ok((load_package(&DirSource(assets.into()), map)?, info.mode.clone()))
    }

    pub fn run(args: Vec<String>) -> Result<(), String> {
        let mut flags = HashMap::new();
        let mut args = args.into_iter().peekable();
        let ticket = args.next_if(|a| a == "ticket").is_some();
        while let Some(flag) = args.next() {
            let name = flag.strip_prefix("--").ok_or_else(|| format!("unexpected \"{flag}\""))?;
            let value = args.next().ok_or_else(|| format!("{flag} needs a value"))?;
            flags.insert(name.to_owned(), value);
        }
        let get = |name: &str| flags.get(name).map(String::as_str);
        let need = |name: &str| get(name).ok_or_else(|| format!("--{name} is required"));
        let number = |name: &str, default: u64| {
            get(name).map_or(Ok(default), |v| v.parse().map_err(|_| format!("--{name} is not a number")))
        };

        let secret = std::env::var("RMH_TF2_SECRET").map_err(|_| "RMH_TF2_SECRET is not set")?;
        let secret = Secret::new(secret.as_bytes())?;
        let code = need("room")?;
        if !is_room_code(code) {
            return Err("--room is six letters or digits of the hub's alphabet".into());
        }
        let unix = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e| e.to_string())?.as_secs();
        if ticket {
            let ticket = Ticket {
                sub: need("user")?.into(),
                name: need("name")?.into(),
                room: code.into(),
                exp: unix + number("hours", 4)?.min(24 * 30) * 3600,
            };
            println!("{}", secret.sign(&ticket));
            return Ok(());
        }

        // A saved match goes on: its map, its options and its seats.
        let saved = match get("restore") {
            Some(path) => {
                let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
                Some(Server::read_save(&bytes).map_err(|e| format!("{path}: {e}"))?)
            }
            None => None,
        };
        let options = match &saved {
            Some((_, _, state)) => Some(Tf2MatchHost::checkpoint_options(state).map_err(|e| e.to_string())?),
            None => None,
        };
        let map = match &options {
            Some(o) => o.map.clone(),
            None => need("map")?.to_owned(),
        };
        let (level, mode, load): (Level, String, Option<LoadLevel>) = match (get("bsp"), get("assets")) {
            (Some(path), _) => {
                let mode = match &options {
                    Some(o) => o.mode.as_str(),
                    None => need("mode")?,
                };
                playable(mode)?;
                let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
                // A lone BSP has no prop models: static props do not collide.
                (load_bsp(&bytes, |_| None)?, mode.into(), None)
            }
            (None, Some(assets)) => {
                let (level, mode) = published(assets, &map)?;
                let assets = assets.to_owned();
                (level, mode, Some(Box::new(move |map: &str| published(&assets, map))))
            }
            (None, None) => return Err("--assets <tree> or --bsp <file> is required".into()),
        };

        let (host, seats, bars) = match (saved, options) {
            (Some((seats, bars, state)), Some(_)) => {
                let host =
                    Tf2MatchHost::restore(&state, level, |_| Box::new(StandStillBrain)).map_err(|e| e.to_string())?;
                (host, seats, bars)
            }
            _ => {
                let options = MatchOptions {
                    map: map.clone(),
                    mode,
                    max_players: number("max-players", 12)?.clamp(2, 24) as usize,
                    bot_count: number("bots", 0)?.min(23) as usize,
                    name: get("name").unwrap_or(&map).to_owned(),
                    seed: unix as u32,
                    ..MatchOptions::default()
                };
                (Tf2MatchHost::new(options, level), Vec::new(), Default::default())
            }
        };
        let (name, max_players) = (host.options.name.clone(), host.options.max_players);
        let map = host.options.map.clone();
        let mut door = Door::new(DoorOptions { secret, code: code.into(), name, max_players });
        door.restore_seats(&seats, 0.0);
        door.restore_bars(bars);
        let listen = get("listen").unwrap_or("127.0.0.1:27015");
        let listener = std::net::TcpListener::bind(listen).map_err(|e| format!("{listen}: {e}"))?;

        let (lines, operator) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                if lines.send(line).is_err() {
                    break;
                }
            }
        });
        println!("room {code}: {map} on ws://{listen}");
        Server::new(listener, door, host, operator, load).map_err(|e| e.to_string())?.run();
        Ok(())
    }
}
