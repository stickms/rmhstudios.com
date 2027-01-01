//! The packets of the crossing (docs/hosted-worlds.md). All start with `RMHX`. Whatever does not is game traffic.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, KeyInit, Mac};
use serde::Deserialize;
use sha2::Sha256;

const MAGIC: &[u8; 4] = b"RMHX";
/// More than any token of the site's. Longer ones are not looked at.
const LONGEST_PASS: usize = 1024;

/// A packet's kind and what follows it, or `None` for game traffic.
#[inline]
pub fn read(bytes: &[u8]) -> Option<(u8, &[u8])> {
    match bytes.strip_prefix(MAGIC)? {
        [kind, rest @ ..] => Some((*kind, rest)),
        [] => None,
    }
}

pub const fn answer(kind: u8) -> [u8; 5] {
    [MAGIC[0], MAGIC[1], MAGIC[2], MAGIC[3], kind]
}

/// `g` or `l` with the port of a line. Nothing about who is at its other end.
pub const fn line(kind: u8, port: u16) -> [u8; 7] {
    let [high, low] = port.to_be_bytes();
    [MAGIC[0], MAGIC[1], MAGIC[2], MAGIC[3], kind, high, low]
}

/// `s`: the numbers of the crossing, behind the nonce they were asked with.
pub fn numbers(nonce: &[u8; 8], numbers: [u64; 6]) -> [u8; 61] {
    let mut bytes = [0; 61];
    bytes[..5].copy_from_slice(&answer(b's'));
    bytes[5..13].copy_from_slice(nonce);
    for (place, number) in bytes[13..].as_chunks_mut::<8>().0.iter_mut().zip(numbers) {
        *place = number.to_be_bytes();
    }
    bytes
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Host,
    Guest,
    /// The site asking for the numbers (`lib/ops/crossing.server.ts`). Names no world and nobody.
    Stats,
}

/// What the site signed (`lib/worlds/tickets.server.ts`): who this is, in which world, under which host.
#[derive(Debug, Deserialize, PartialEq, Eq)]
pub struct Pass {
    #[serde(rename = "w")]
    pub world: Box<str>,
    #[serde(rename = "e")]
    pub epoch: u64,
    #[serde(rename = "u")]
    pub user: Box<str>,
    #[serde(rename = "r")]
    pub role: Role,
    /// Unix seconds.
    #[serde(rename = "x")]
    until: u64,
}

impl Pass {
    pub fn over(&self, unix: u64) -> bool {
        self.until < unix
    }
}

/// Reads tokens. The key is worked in once, so that a forged token costs as little as it can.
pub struct Seal(Hmac<Sha256>);

impl Seal {
    pub fn new(secret: &str) -> Self {
        Self(Hmac::new_from_slice(secret.as_bytes()).expect("a key of any length will do"))
    }

    /// `None` for whatever the site did not sign, and for what is over.
    pub fn read(&self, token: &[u8], unix: u64) -> Option<Pass> {
        self.signed(token).filter(|pass| !pass.over(unix))
    }

    /// The same, over or not. For who has shown a pass in time before (`Line::meet`).
    pub fn signed(&self, token: &[u8]) -> Option<Pass> {
        if token.len() > LONGEST_PASS {
            return None;
        }
        let dot = token.iter().position(|&b| b == b'.')?;
        let (text, mac) = (&token[..dot], &token[dot + 1..]);
        let mac = URL_SAFE_NO_PAD.decode(mac).ok()?;
        self.0.clone().chain_update(text).verify_slice(&mac).ok()?;
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(text).ok()?).ok()
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub const SECRET: &str = "a secret of at least thirty-two letters";

    pub fn token(world: &str, epoch: u64, user: &str, role: &str, until: u64, secret: &str) -> Vec<u8> {
        let text = URL_SAFE_NO_PAD
            .encode(serde_json::json!({ "w": world, "e": epoch, "u": user, "r": role, "x": until }).to_string());
        let mac =
            Hmac::<Sha256>::new_from_slice(secret.as_bytes()).unwrap().chain_update(&text).finalize().into_bytes();
        format!("{text}.{}", URL_SAFE_NO_PAD.encode(mac)).into_bytes()
    }

    #[test]
    fn reads_what_the_site_signs() {
        // Signed by the site's own code, which `lib/worlds/__tests__/tickets.test.ts` holds to the same file.
        let signed = include_str!("token.txt").trim();
        let pass = Seal::new(SECRET).read(signed.as_bytes(), 1_800_000_000).unwrap();
        assert_eq!((&*pass.world, pass.epoch, &*pass.user, pass.role), ("world", 7, "someone", Role::Guest));
    }

    #[test]
    fn refuses_what_is_forged_or_over_or_no_token() {
        let seal = Seal::new(SECRET);
        assert!(seal.read(&token("w", 1, "u", "host", 100, SECRET), 100).is_some());
        assert!(seal.read(&token("w", 1, "u", "host", 99, SECRET), 100).is_none());
        assert!(seal.read(&token("w", 1, "u", "king", 100, SECRET), 100).is_none());
        assert!(seal.read(&token("w", 1, "u", "host", 100, "another secret of thirty-two letters"), 100).is_none());
        for rubbish in [&b""[..], b".", b"rubbish", b"a.b", &[b'.'; 5000]] {
            assert!(seal.read(rubbish, 100).is_none());
        }
    }

    #[test]
    fn knows_its_own_packets_from_the_game_s() {
        assert_eq!(read(b"RMHXHtoken"), Some((b'H', &b"token"[..])));
        assert_eq!(read(b"RMHX"), None);
        assert_eq!(read(b"\x80\x00game"), None);
        assert_eq!(&line(b'g', 24601), b"RMHXg\x60\x19");
        assert_eq!(&answer(b'h'), b"RMHXh");
    }
}
