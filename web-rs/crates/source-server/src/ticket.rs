//! Who is at the door. The TypeScript's rooms take only accounts the hub has verified (`tf2Account`); a dedicated
//! server has no hub session, so it takes only a ticket signed with its secret by whoever does the verifying: the
//! account's id and name, the room it is for and when it runs out. A client never names itself.

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

/// Shorter secrets are refused.
pub const SECRET_MIN_BYTES: usize = 32;
const PREFIX: &str = "v1";

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Ticket {
    /// The account's id.
    pub sub: String,
    pub name: String,
    pub room: String,
    /// Seconds since the Unix epoch.
    pub exp: u64,
}

#[derive(Clone)]
pub struct Secret(Vec<u8>);

impl Secret {
    pub fn new(secret: &[u8]) -> Result<Self, &'static str> {
        if secret.len() < SECRET_MIN_BYTES {
            return Err("the secret is shorter than 32 bytes");
        }
        Ok(Self(secret.to_vec()))
    }

    fn mac(&self, body: &str) -> Hmac<Sha256> {
        let mut mac = Hmac::<Sha256>::new_from_slice(&self.0).expect("HMAC takes a key of any length");
        mac.update(PREFIX.as_bytes());
        mac.update(b".");
        mac.update(body.as_bytes());
        mac
    }

    pub fn sign(&self, ticket: &Ticket) -> String {
        let body = hex(&serde_json::to_vec(ticket).expect("a ticket is JSON"));
        let tag = hex(&self.mac(&body).finalize().into_bytes());
        format!("{PREFIX}.{body}.{tag}")
    }

    /// The ticket, when this secret signed it for `room` and it has not run out at `now`.
    pub fn verify(&self, token: &str, room: &str, now: u64) -> Option<Ticket> {
        let mut parts = token.split('.');
        let (prefix, body, tag) = (parts.next()?, parts.next()?, parts.next()?);
        if prefix != PREFIX || parts.next().is_some() {
            return None;
        }
        self.mac(body).verify_slice(&unhex(tag)?).ok()?;
        let ticket: Ticket = serde_json::from_slice(&unhex(body)?).ok()?;
        (!ticket.sub.is_empty() && ticket.room == room && ticket.exp > now).then_some(ticket)
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) || !s.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_secrets_own_tickets_for_this_room_in_time() {
        let secret = Secret::new(&[7; 32]).unwrap();
        let ticket = Ticket { sub: "u1".into(), name: "Ana".into(), room: "ABCDEF".into(), exp: 100 };
        let token = secret.sign(&ticket);
        assert_eq!(secret.verify(&token, "ABCDEF", 99), Some(ticket));
        assert_eq!(secret.verify(&token, "ABCDEF", 100), None);
        assert_eq!(secret.verify(&token, "ABCDEG", 1), None);
        assert_eq!(Secret::new(&[8; 32]).unwrap().verify(&token, "ABCDEF", 1), None);
        let mut forged = token.clone();
        forged.replace_range(3..5, "00");
        assert_eq!(secret.verify(&forged, "ABCDEF", 1), None);
        assert_eq!(secret.verify("v1..", "ABCDEF", 1), None);
        assert!(Secret::new(b"short").is_err());
    }
}
