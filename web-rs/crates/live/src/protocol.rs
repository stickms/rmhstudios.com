//! The part of Socket.IO's protocol (version 5, over Engine.IO 4) the site speaks, as text: the default namespace, events
//! with at most one binary value.

/// One frame from the server.
#[derive(Debug, PartialEq)]
pub enum Packet<'a> {
    /// The transport is open; `ping` is how long it may stay quiet, in ms.
    Open {
        ping: u32,
    },
    Ping,
    Close,
    /// The namespace took us.
    Connected,
    /// The server sent us away.
    Disconnect,
    /// The handshake was refused; the text is the reason's JSON.
    Refused(&'a str),
    /// The JSON array `[name, data..]`.
    Event(&'a str),
    /// The answer to an event that was sent with this number, and the JSON array `[data..]`.
    Answer(u32, &'a str),
    Other,
}

/// The pong to a ping.
pub const PONG: &str = "3";

pub fn read(frame: &str) -> Packet<'_> {
    let mut chars = frame.chars();
    let (engine, rest) = (chars.next(), chars.as_str());
    match engine {
        Some('0') => Packet::Open { ping: number(rest, "\"pingInterval\":") + number(rest, "\"pingTimeout\":") },
        Some('1') => Packet::Close,
        Some('2') => Packet::Ping,
        Some('4') => {
            let mut chars = rest.chars();
            let (kind, body) = (chars.next(), chars.as_str());
            match kind {
                Some('0') => Packet::Connected,
                Some('1') => Packet::Disconnect,
                // An acknowledgement's number would come before the array.
                Some('2') => Packet::Event(body.trim_start_matches(|c: char| c.is_ascii_digit())),
                Some('3') => {
                    let digits = body.find(|c: char| !c.is_ascii_digit()).unwrap_or(body.len());
                    body[..digits].parse().map_or(Packet::Other, |id| Packet::Answer(id, &body[digits..]))
                }
                Some('4') => Packet::Refused(body),
                _ => Packet::Other,
            }
        }
        _ => Packet::Other,
    }
}

/// The connection's id out of `40{"sid":".."}`, or nothing.
pub fn id(frame: &str) -> &str {
    frame.split_once("\"sid\":\"").and_then(|(_, rest)| rest.split_once('"')).map_or("", |(id, _)| id)
}

/// An event's name and its first value, as JSON: `["name",{..},..]`. Names have nothing escaped in them.
pub fn parts(event: &str) -> Option<(&str, &str)> {
    let (name, rest) = event.strip_prefix("[\"")?.split_once('"')?;
    let Some(rest) = rest.strip_prefix(',') else { return Some((name, "null")) };
    Some((name, first(rest)?))
}

/// The first value of a JSON array that has its bracket taken off.
pub fn first(rest: &str) -> Option<&str> {
    let (mut depth, mut quoted, mut escaped) = (0, false, false);
    let end = rest.find(|c| {
        match c {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            _ if quoted => {}
            ',' | ']' if depth == 0 => return true,
            '[' | '{' => depth += 1,
            ']' | '}' => depth -= 1,
            _ => {}
        }
        false
    });
    Some(&rest[..end?])
}

fn number(json: &str, key: &str) -> u32 {
    let after = json.split_once(key).map_or("", |(_, after)| after);
    let end = after.find(|c: char| !c.is_ascii_digit()).unwrap_or(after.len());
    after[..end].parse().unwrap_or(0)
}

/// `auth` with the version of the events this page knows, after whatever it says itself.
pub fn stamped(auth: &str, version: &str) -> String {
    // None on a build without a hub of its own: the hub takes a client that names none.
    if version.is_empty() {
        return auth.to_owned();
    }
    let own = auth.trim().trim_start_matches('{').trim_end_matches('}').trim();
    ["{", own, if own.is_empty() { "" } else { "," }, "\"protocol\":\"", version, "\"}"].concat()
}

/// Asks to join the default namespace with `auth`, a JSON object.
pub fn connect(auth: &str) -> String {
    ["40", auth].concat()
}

/// An event with its data, `data` being JSON.
pub fn event(name: &str, data: &str) -> String {
    ["42[\"", name, "\",", data, "]"].concat()
}

/// The same, asking for an answer under this number.
pub fn question(id: u32, name: &str, data: &str) -> String {
    ["42", &id.to_string(), "[\"", name, "\",", data, "]"].concat()
}

/// The header of an event whose one value is the binary frame that follows.
pub fn binary_event(name: &str) -> String {
    ["451-[\"", name, "\",{\"_placeholder\":true,\"num\":0}]"].concat()
}

/// The name in such a header from the server.
pub fn binary_name(frame: &str) -> Option<&str> {
    parts(frame.strip_prefix("451-")?).map(|(name, _)| name)
}

/// The socket's address for a hub at `origin` mounted at `path` (`/socket/`).
pub fn address(origin: &str, path: &str) -> String {
    let origin = origin.trim_end_matches('/');
    let origin = match origin.strip_prefix("http") {
        Some(rest) => ["ws", rest].concat(),
        None => origin.to_owned(),
    };
    let join = if path.contains('?') { "&" } else { "?" };
    [&origin, path, join, "EIO=4&transport=websocket"].concat()
}

/// socket.io's wait before try `tried` (from 0) to reconnect, with the site's numbers (`lib/shared/realtime/client.ts`):
/// 300 ms doubling to 5 s, half of it spread by `random` (0..1) so a restarted hub is not met by everyone at once.
pub fn reconnect_ms(tried: u32, random: f64) -> u32 {
    let ms = 300.0 * f64::from(1u32 << tried.min(10));
    let spread = (random * 0.5 * ms).floor();
    let ms = if ((random * 10.0) as u32) & 1 == 0 { ms - spread } else { ms + spread };
    ms.min(5000.0) as u32
}

/// The wait before dialling again after a handshake the server refused for a reason other than who we are.
pub fn refused_ms(times: u32, random: f64) -> u32 {
    (f64::from(1000u32 << times.min(4)).min(15000.0) * (0.75 + random * 0.5)) as u32
}

/// A refusal (its JSON) that the same credentials would get forever.
pub fn auth_refusal(message: &str) -> bool {
    let message = message.to_ascii_lowercase();
    ["auth", "token", "protocol-outdated"].iter().any(|word| message.contains(word))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binary_headers_name_their_event() {
        assert_eq!(binary_name(&binary_event("balatro:p2p:relay")), Some("balatro:p2p:relay"));
        assert_eq!(binary_name("42[\"a\"]"), None);
    }

    #[test]
    fn frames_are_read() {
        let open = r#"0{"sid":"a","upgrades":[],"pingInterval":25000,"pingTimeout":20000,"maxPayload":1000000}"#;
        assert_eq!(read(open), Packet::Open { ping: 45000 });
        assert_eq!(read("2"), Packet::Ping);
        assert_eq!(read(r#"40{"sid":"b"}"#), Packet::Connected);
        assert_eq!([id(r#"40{"sid":"b"}"#), id("40")], ["b", ""]);
        assert_eq!(read("41"), Packet::Disconnect);
        assert_eq!(read(r#"42["call:ringing",{}]"#), Packet::Event(r#"["call:ringing",{}]"#));
        assert_eq!(read(r#"4212["a"]"#), Packet::Event(r#"["a"]"#));
        assert_eq!(read(r#"44{"message":"nope"}"#), Packet::Refused(r#"{"message":"nope"}"#));
        assert_eq!(read(r#"4312[{"ok":true}]"#), Packet::Answer(12, r#"[{"ok":true}]"#));
        for odd in ["", "4", "9", "6", "é", "43[1]", "43"] {
            assert_eq!(read(odd), Packet::Other, "{odd}");
        }
    }

    #[test]
    fn an_event_comes_apart() {
        assert_eq!(parts(r#"["a:b"]"#), Some(("a:b", "null")));
        assert_eq!(parts(r#"["a",{"x":[1,"],\\\""]},2]"#), Some(("a", r#"{"x":[1,"],\\\""]}"#)));
        assert_eq!(parts(r#"["a",3]"#), Some(("a", "3")));
        assert_eq!([parts("[1]"), parts(r#"["a",{"#), parts("")], [None; 3]);
    }

    #[test]
    fn frames_are_written() {
        assert_eq!(connect(r#"{"token":"t"}"#), r#"40{"token":"t"}"#);
        assert_eq!(stamped("{}", "p1"), r#"{"protocol":"p1"}"#);
        assert_eq!(stamped(r#"{"token":"t"}"#, "p1"), r#"{"token":"t","protocol":"p1"}"#);
        assert_eq!(question(7, "a", "{}"), r#"427["a",{}]"#);
        assert_eq!([first("1]"), first("[1,2],3]"), first("]")], [Some("1"), Some("[1,2]"), Some("")]);
        assert_eq!(event("call:accept", r#"{"callId":"c"}"#), r#"42["call:accept",{"callId":"c"}]"#);
        assert_eq!(address("https://a.example/", "/socket/"), "wss://a.example/socket/?EIO=4&transport=websocket");
        assert_eq!(address("http://h:1", "/socket/"), "ws://h:1/socket/?EIO=4&transport=websocket");
        assert_eq!(address("http://h:1", "/socket/?hub=live"), "ws://h:1/socket/?hub=live&EIO=4&transport=websocket");
    }

    #[test]
    fn waits_grow_to_their_limit() {
        assert_eq!([0, 1, 2].map(|n| reconnect_ms(n, 0.0)), [300, 600, 1200]);
        assert_eq!(reconnect_ms(20, 0.0), 5000);
        assert!(reconnect_ms(0, 0.99) <= 450);
        assert_eq!((refused_ms(0, 0.5), refused_ms(9, 0.5)), (1000, 15000));
        assert!(auth_refusal("Unauthorized") && !auth_refusal("SERVICE_UNAVAILABLE"));
    }
}
