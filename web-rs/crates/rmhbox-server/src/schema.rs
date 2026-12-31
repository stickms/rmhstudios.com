//! `lib/rmhbox/schemas.ts`: what each event's payload must be. Unknown fields are ignored, as zod's objects do;
//! a wrong type, a missing field or a `null` where zod does not take one refuses the whole payload.

use serde_json::{Map, Value};

pub type Fields = Map<String, Value>;

/// A refused payload; which field.
#[derive(Debug, PartialEq)]
pub struct Invalid(pub &'static str);

pub fn object<'a>(value: &'a Value, name: &'static str) -> Result<&'a Fields, Invalid> {
    value.as_object().ok_or(Invalid(name))
}

/// `z.string()`.
pub fn string<'a>(of: &'a Fields, key: &'static str) -> Result<&'a str, Invalid> {
    of.get(key).and_then(Value::as_str).ok_or(Invalid(key))
}

/// What zod 4's `.min` and `.max` count: code points.
pub fn chars(text: &str) -> usize {
    text.chars().count()
}

/// A JavaScript string's `length`.
pub fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

/// `String.prototype.trim`.
pub fn js_trim(text: &str) -> &str {
    text.trim_matches(|c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}')
}

pub fn opt_string<'a>(of: &'a Fields, key: &'static str) -> Result<Option<&'a str>, Invalid> {
    match of.get(key) {
        None => Ok(None),
        Some(v) => v.as_str().map(Some).ok_or(Invalid(key)),
    }
}

pub fn opt_bool(of: &Fields, key: &'static str) -> Result<Option<bool>, Invalid> {
    match of.get(key) {
        None => Ok(None),
        Some(v) => v.as_bool().map(Some).ok_or(Invalid(key)),
    }
}

fn whole(value: &Value, key: &'static str, min: i64, max: i64) -> Result<i64, Invalid> {
    let n = value.as_f64().filter(|n| n.fract() == 0.0).ok_or(Invalid(key))?;
    if n < min as f64 || n > max as f64 {
        return Err(Invalid(key));
    }
    Ok(n as i64)
}

/// `z.number().int().min(..).max(..).optional()`.
pub fn opt_int(of: &Fields, key: &'static str, min: i64, max: i64) -> Result<Option<i64>, Invalid> {
    of.get(key).map(|v| whole(v, key, min, max)).transpose()
}

/// The same with `.nullable()`: `Some(None)` is a `null` that was sent.
pub fn nullable_int(of: &Fields, key: &'static str, min: i64, max: i64) -> Result<Option<Option<i64>>, Invalid> {
    match of.get(key) {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(v) => whole(v, key, min, max).map(|n| Some(Some(n))),
    }
}

/// A partial `LobbySettingsSchema`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PartialSettings {
    pub is_public: Option<bool>,
    pub max_players: Option<u32>,
    pub max_spectators: Option<u32>,
    pub allow_mid_game_join: Option<bool>,
    pub allow_spectator_promotion: Option<bool>,
    pub auto_start_threshold: Option<Option<u32>>,
    pub game_duration_override: Option<Option<u32>>,
}

pub fn lobby_settings(value: &Value) -> Result<PartialSettings, Invalid> {
    let of = object(value, "settings")?;
    Ok(PartialSettings {
        is_public: opt_bool(of, "isPublic")?,
        max_players: opt_int(of, "maxPlayers", 2, 16)?.map(|n| n as u32),
        max_spectators: opt_int(of, "maxSpectators", 0, 50)?.map(|n| n as u32),
        allow_mid_game_join: opt_bool(of, "allowMidGameJoin")?,
        allow_spectator_promotion: opt_bool(of, "allowSpectatorPromotion")?,
        auto_start_threshold: nullable_int(of, "autoStartThreshold", 2, 16)?.map(|n| n.map(|n| n as u32)),
        game_duration_override: nullable_int(of, "gameDurationOverride", 10, 600)?.map(|n| n.map(|n| n as u32)),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn settings_are_held_to_the_schema() {
        assert!(lobby_settings(&json!({ "maxPlayers": 16, "autoStartThreshold": null, "other": 1 })).is_ok());
        for bad in [
            json!(null),
            json!({ "maxPlayers": 17 }),
            json!({ "maxPlayers": 2.5 }),
            json!({ "isPublic": null }),
            json!({ "maxSpectators": "3" }),
            json!({ "gameDurationOverride": 9 }),
        ] {
            assert!(lobby_settings(&bad).is_err(), "{bad}");
        }
    }
}
