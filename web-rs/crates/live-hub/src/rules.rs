//! Who may ring whom, and what the history says of a call: `lib/call/state.ts`, `lib/call/answer.ts` and
//! `lib/groupcall/state.ts`, and the reading of a payload as the handlers read it.

use serde_json::Value;
use site_api::js;

pub const RING_MS: u64 = 45_000;
pub const MAX_PARTICIPANTS: usize = 8;
pub const MAX_INVITES: usize = MAX_PARTICIPANTS - 1;
pub const MAX_SDP: usize = 64 * 1024;
pub const MAX_ICE: usize = 4 * 1024;
const MAX_ID: usize = 64;

/// What the pair's rows say.
#[derive(Default, Clone, Copy)]
pub struct Between {
    pub blocked: bool,
    pub muted: bool,
    pub callee_follows: bool,
    pub caller_follows: bool,
}

/// `canCall`: why the callee may not be rung, or None. `privacy` is what their settings say, if anything.
pub fn may_call(privacy: Option<&str>, between: Between) -> Option<&'static str> {
    if between.blocked {
        return Some("blocked");
    }
    if between.muted {
        return Some("privacy");
    }
    // What is no setting of ours is the default, `mutuals`.
    match privacy {
        Some("everyone") => None,
        Some("nobody") => Some("privacy"),
        _ => (!(between.callee_follows && between.caller_follows)).then_some("privacy"),
    }
}

/// `ringsPhone`: only `reply_only` never rings.
pub fn rings(answer_mode: Option<&str>) -> bool {
    answer_mode != Some("reply_only")
}

/// `persistedStatus` of a 1:1 call.
pub fn call_status(reason: &str, connected: bool) -> &'static str {
    match reason {
        _ if connected => "ENDED",
        "declined" => "DECLINED",
        "cancelled" | "hangup" => "CANCELLED",
        "busy" => "BUSY",
        "failed" => "FAILED",
        _ => "MISSED",
    }
}

/// `persistedStatus` of a group call.
pub fn room_status(reason: &str, ever_joined: bool) -> &'static str {
    match reason {
        _ if ever_joined => "ENDED",
        "declined" => "DECLINED",
        "failed" => "FAILED",
        _ => "MISSED",
    }
}

/// `persistedParticipantStatus`.
pub fn participant_status(joined: bool, left: bool, reason: Option<&str>) -> &'static str {
    if joined {
        return if left { "LEFT" } else { "JOINED" };
    }
    match reason {
        Some("declined") => "DECLINED",
        Some("unanswered") => "MISSED",
        Some("failed") => "FAILED",
        _ if left => "MISSED",
        _ => "INVITED",
    }
}

/// The text at `key`, or nothing.
pub fn text<'a>(payload: &'a Value, key: &str) -> &'a str {
    payload.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn id_of(value: &Value) -> &str {
    value.as_str().filter(|id| js::len(id) <= MAX_ID).unwrap_or_default()
}

/// `asId`: an id that is too long is refused, never cut.
pub fn id<'a>(payload: &'a Value, key: &str) -> &'a str {
    payload.get(key).map(id_of).unwrap_or_default()
}

/// `asIdList`: without doubles, at most `most`.
pub fn ids(payload: &Value, key: &str, most: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in payload.get(key).and_then(Value::as_array).into_iter().flatten().map(id_of) {
        if !id.is_empty() && !out.iter().any(|have| have == id) {
            out.push(id.to_owned());
        }
        if out.len() >= most {
            break;
        }
    }
    out
}

/// `Boolean(value)`.
pub fn truthy(payload: &Value, key: &str) -> bool {
    match payload.get(key) {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|n| n != 0.0),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

/// `JSON.stringify(body).length`: in units of UTF-16, with numbers as JavaScript writes them.
pub fn json_len(body: &Value) -> Option<usize> {
    let bytes = js::stringify(body).ok()?;
    Some(js::len(std::str::from_utf8(&bytes).ok()?))
}

/// `shouldOffer`: of two, the one whose id sorts first as JavaScript sorts.
pub fn should_offer(own: &str, peer: &str) -> bool {
    own.encode_utf16().lt(peer.encode_utf16())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn who_may_be_rung() {
        let both = Between { callee_follows: true, caller_follows: true, ..Between::default() };
        assert_eq!(may_call(None, both), None);
        assert_eq!(may_call(Some("nonsense"), Between { caller_follows: false, ..both }), Some("privacy"));
        assert_eq!(may_call(Some("everyone"), Between::default()), None);
        assert_eq!(may_call(Some("everyone"), Between { muted: true, ..both }), Some("privacy"));
        assert_eq!(may_call(Some("everyone"), Between { blocked: true, muted: true, ..both }), Some("blocked"));
        assert_eq!(may_call(Some("nobody"), both), Some("privacy"));
        assert!(rings(None) && rings(Some("ring_reply")) && !rings(Some("reply_only")));
    }

    #[test]
    fn a_payload_is_read_as_the_handlers_read_it() {
        let long = "x".repeat(65);
        let payload = json!({ "a": long, "b": "y".repeat(64), "l": ["1", 2, "1", "", "3", "4"], "z": 0 });
        assert_eq!(id(&payload, "a"), "");
        assert_eq!(id(&payload, "b").len(), 64);
        assert_eq!(ids(&payload, "l", 2), ["1", "3"]);
        assert!(!truthy(&payload, "z") && !truthy(&payload, "none") && truthy(&payload, "l"));
        assert_eq!(json_len(&json!({ "a": "é😀", "n": 1.0 })), Some(r#"{"a":"é😀","n":1}"#.encode_utf16().count()));
    }
}
