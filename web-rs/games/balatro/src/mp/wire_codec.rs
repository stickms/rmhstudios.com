//! What checks everything that does not come from Lua (`mp/wire-codec.ts`): envelopes, and the domain types the referee
//! and the lobby check again. The hub's events are [`crate::net::events::parse_s2c`].

use super::schema::{self, Detail, Kind, check, find};
use super::types::{LobbyOptions, RefCheckpoint, ResolvedRuleset};
use super::value::{Value, from_value, to_value};
use super::wire::{Envelope, WireMsg, limits};
use crate::p2p::ice::{IceServerConfig, default_ice_servers};

pub use crate::net::events::{parse_relay, parse_s2c};

#[derive(Clone, Debug, PartialEq)]
pub struct DecodeError {
    /// `json`, `too-large`, `envelope` or `data`.
    pub error: &'static str,
    pub kind: Option<String>,
    pub detail: Option<Detail>,
}

impl DecodeError {
    fn new(error: &'static str, kind: Option<&str>, detail: Option<Detail>) -> Self {
        Self { error, kind: kind.map(str::to_owned), detail }
    }
}

/// An already parsed value as an envelope.
pub fn validate_envelope(raw: &Value) -> Result<Envelope, DecodeError> {
    let bad = |detail| DecodeError::new("envelope", None, Some(detail));
    let env = check(schema::ENVELOPE, raw, "envelope").map_err(bad)?;
    let k = env.get("k").and_then(Value::as_str).unwrap_or_default();
    let Some(index) = find(schema::WIRE, k) else { return Err(bad("unknown kind".to_owned())) };
    let data = |detail| DecodeError::new("data", Some(k), Some(detail));
    let d = check(index, env.get("d").unwrap_or(&Value::Null), k).map_err(data)?;
    let s = env.get("s").and_then(Value::as_f64).unwrap_or_default() as u64;
    let text = |key| env.get(key).and_then(Value::as_str).map(str::to_owned);
    let (f, to) = (text("f"), text("to"));
    let whole = Value::Obj([("k", Value::Str(k.to_owned())), ("d", d)].into_iter().collect());
    let msg: WireMsg = from_value(&whole).ok_or_else(|| data("does not fit its type".to_owned()))?;
    Ok(Envelope { s, f, to, msg })
}

/// The text of a control frame as an envelope.
pub fn decode_envelope(text: &str) -> Result<Envelope, DecodeError> {
    // Bytes are never fewer than script's UTF-16 units.
    if text.len() > limits::MAX_MESSAGE_BYTES && schema::utf16_len(text) as usize > limits::MAX_MESSAGE_BYTES {
        return Err(DecodeError::new("too-large", None, None));
    }
    let raw = Value::parse(text).ok_or_else(|| DecodeError::new("json", None, None))?;
    validate_envelope(&raw)
}

/// Builds an envelope; an error is a programming error (`d` does not pass its own check).
pub fn make_envelope(msg: WireMsg, s: u64, f: Option<&str>, to: Option<&str>) -> Result<Envelope, DecodeError> {
    let env = Envelope { s, f: f.map(str::to_owned), to: to.map(str::to_owned), msg };
    validate_envelope(&env.to_value())
}

/// An untrusted referee checkpoint (a peer's `checkpoint` or `welcome`, or a stored one).
pub fn parse_ref_checkpoint(raw: &Value) -> Option<RefCheckpoint> {
    from_value(&check(schema::REF_CHECKPOINT, raw, "checkpoint").ok()?)
}

/// The same for the referee's own output.
pub fn require_ref_checkpoint(checkpoint: &RefCheckpoint) -> Result<(), Detail> {
    check(schema::REF_CHECKPOINT, &to_value(checkpoint), "checkpoint").map(drop)
}

pub fn parse_resolved_ruleset(raw: &Value) -> Option<ResolvedRuleset> {
    from_value(&check(schema::RESOLVED_RULESET, raw, "resolved").ok()?)
}

/// `requireResolvedRuleset`, for `resolve`'s output.
pub fn require_resolved_ruleset(resolved: &ResolvedRuleset) -> Result<(), Detail> {
    check(schema::RESOLVED_RULESET, &to_value(resolved), "resolved").map(drop)
}

/// The descriptor of one lobby option.
fn option_field(key: &str) -> Option<u16> {
    match &schema::D[usize::from(schema::LOBBY_OPTIONS)].k {
        Kind::Object { p, .. } => find(p, key),
        _ => None,
    }
}

/// One lobby option against its own field schema (`sanitizeOptions`' check field by field).
pub fn check_lobby_option(key: &str, value: &Value) -> Option<Value> {
    check(option_field(key)?, value, key).ok()
}

pub fn parse_lobby_options(raw: &Value) -> Option<LobbyOptions> {
    from_value(&check(schema::LOBBY_OPTIONS, raw, "options").ok()?)
}

/// ICE servers as the hub hands them out.
pub fn parse_ice_servers(raw: &Value) -> Option<Vec<IceServerConfig>> {
    from_value(&check(schema::ICE_SERVERS, raw, "ice").ok()?)
}

/// The hub's list when it is valid and not empty, else the public STUN defaults.
pub fn resolve_hub_ice(raw: Option<&Value>) -> Vec<IceServerConfig> {
    raw.and_then(parse_ice_servers).filter(|list| !list.is_empty()).unwrap_or_else(default_ice_servers)
}
