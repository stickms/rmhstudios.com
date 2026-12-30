//! What a member prefers, with what holds for one who never said (`lib/preferences`, `lib/settings/prefs.server.ts`,
//! `lib/email/preferences.server.ts`, `lib/game/assist.server.ts`).

use http::Method;
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, endpoint};
use crate::fail::Fail;
use crate::js;
use crate::limit::READ;
use crate::reply::Json;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/preferences/keyboard", keyboard).limit(READ),
        endpoint(Method::GET, "/api/preferences/email", email),
        endpoint(Method::GET, "/api/preferences/notifications", notifications),
        endpoint(Method::GET, "/api/settings/game-assists", game_assists).limit(READ),
    ]
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Keyboard {
    single_keys: &'static str,
    /// The keys a shortcut was given, by its id.
    overrides: js::Json,
}

async fn keyboard(ctx: Ctx, (): ()) -> Result<Json<Keyboard>, Fail> {
    let sql = r#"select "singleKeys", overrides from keyboard_preference where "userId" = $1"#;
    let row = ctx.db.one("keyboardPreference.own", sql, &[&ctx.me()?.id]).await?;
    let (mode, overrides) = match &row {
        Some(row) => (row.try_get(0)?, row.try_get(1)?),
        None => ("on", js::Json::Null),
    };
    Ok(Json(Keyboard {
        single_keys: ["on", "off", "alt"].into_iter().find(|known| *known == mode).unwrap_or("on"),
        overrides: shortcuts(&overrides, &ctx.build.shortcuts),
    }))
}

const MOST_OVERRIDES: usize = 64;

/// `sanitizePrefs`: without shortcuts the site does not have and keys nobody can press or the browser needs.
fn shortcuts(overrides: &js::Json, known: &[String]) -> js::Json {
    let usable = |keys: &js::Json| {
        keys.as_array().is_some_and(|keys| {
            matches!(keys.len(), 1 | 2)
                && keys.iter().all(|key| key.as_str().is_some_and(|key| is_keystroke(key) && !is_reserved(key)))
        })
    };
    let all = overrides.as_object().unwrap_or_default();
    let kept = all.iter().filter(|(id, keys)| known.contains(id) && usable(keys)).take(MOST_OVERRIDES);
    js::Json::Object(kept.cloned().collect())
}

/// `mod+`, `alt+` and `shift+` in this order, each or none, then one character or the name of a key.
fn is_keystroke(spec: &str) -> bool {
    let key = ["mod+", "alt+", "shift+"].iter().fold(spec, |rest, held| rest.strip_prefix(held).unwrap_or(rest));
    let mut chars = key.chars();
    let is_character = match (chars.next(), chars.next()) {
        // One UTF-16 unit, which most emoji are not.
        (Some(one), None) => !js::is_space(one) && one.len_utf16() == 1,
        _ => false,
    };
    let is_name = (2..=16).contains(&key.len())
        && key.starts_with(|c: char| c.is_ascii_lowercase())
        && key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        && !["mod", "alt", "shift", "control", "ctrl", "meta"].contains(&key);
    js::len(spec) <= 24 && (is_character || is_name)
}

fn is_reserved(spec: &str) -> bool {
    let reserved = ["mod+w", "mod+t", "mod+n", "mod+l", "mod+r", "mod+q", "tab", "escape"];
    reserved.contains(&spec.to_lowercase().as_str())
}

#[derive(Serialize)]
struct Email {
    security: bool,
    announcements: bool,
    product: bool,
    digest: bool,
}

async fn email(ctx: Ctx, (): ()) -> Result<Json<Email>, Fail> {
    let sql = r#"select "emailSecurity", "emailAnnouncements", "emailProduct", "emailDigest"
        from notification_preference where "userId" = $1"#;
    Ok(Json(match ctx.db.one("notificationPreference.email", sql, &[&ctx.me()?.id]).await? {
        Some(row) => Email {
            security: row.try_get(0)?,
            announcements: row.try_get(1)?,
            product: row.try_get(2)?,
            digest: row.try_get(3)?,
        },
        None => Email { security: true, announcements: true, product: false, digest: false },
    }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Notifications {
    /// What of each kind reaches them, and by which way.
    matrix: js::Json,
    quiet_start: Option<i32>,
    quiet_end: Option<i32>,
    tz: Option<String>,
    email_digest: bool,
}

async fn notifications(ctx: Ctx, (): ()) -> Result<Json<Notifications>, Fail> {
    let sql = r#"select matrix, "quietStart", "quietEnd", tz, "emailDigest",
            likes and reposts, comments and mentions, follows, system
        from notification_preference where "userId" = $1"#;
    let Some(row) = ctx.db.one("notificationPreference.matrix", sql, &[&ctx.me()?.id]).await? else {
        let matrix = js::Json::Object(Vec::new());
        return Ok(Json(Notifications { matrix, quiet_start: None, quiet_end: None, tz: None, email_digest: false }));
    };
    let mut matrix = fields(row.try_get(0)?);
    // What was switched off by the older switches is off here too (`foldColumnsIntoMatrix`).
    for (at, category) in ["social", "replies", "follows", "system"].into_iter().enumerate() {
        if !row.try_get::<_, bool>(5 + at)? {
            let ways = matrix.iter().find(|(name, _)| name == category).map(|(_, ways)| ways.clone());
            let mut ways = fields(ways.unwrap_or_default());
            put(&mut ways, "inapp", js::Json::Bool(false));
            put(&mut matrix, category, js::Json::Object(ways));
        }
    }
    Ok(Json(Notifications {
        matrix: js::Json::Object(matrix),
        quiet_start: row.try_get(1)?,
        quiet_end: row.try_get(2)?,
        tz: row.try_get(3)?,
        email_digest: row.try_get(4)?,
    }))
}

fn fields(value: js::Json) -> Vec<(String, js::Json)> {
    if let js::Json::Object(fields) = value { fields } else { Vec::new() }
}

/// `{ ...fields, [name]: value }`.
fn put(fields: &mut Vec<(String, js::Json)>, name: &str, value: js::Json) {
    match fields.iter_mut().find(|(known, _)| known == name) {
        Some((_, known)) => *known = value,
        None => fields.push((name.to_owned(), value)),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GameAssists {
    assists: Assists,
    honoured_by: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Assists {
    hold_to_press: bool,
    /// How slow a game may run: 1 is its own speed.
    speed_floor: f64,
    calm_visuals: bool,
    color_safe: bool,
    no_timed_input: bool,
}

async fn game_assists(ctx: Ctx, (): ()) -> Result<Json<GameAssists>, Fail> {
    let sql = r#"select "holdToPress", "speedFloorPerMille", "calmVisuals", "colorSafe", "noTimedInput"
        from game_assist_preference where "userId" = $1"#;
    let assists = match ctx.db.one("gameAssistPreference.own", sql, &[&ctx.me()?.id]).await? {
        Some(row) => Assists {
            hold_to_press: row.try_get(0)?,
            speed_floor: (f64::from(row.try_get::<_, i32>(1)?) / 1000.0).clamp(0.5, 1.0),
            calm_visuals: row.try_get(2)?,
            color_safe: row.try_get(3)?,
            no_timed_input: row.try_get(4)?,
        },
        None => Assists {
            hold_to_press: false,
            speed_floor: 1.0,
            calm_visuals: false,
            color_safe: false,
            no_timed_input: false,
        },
    };
    Ok(Json(GameAssists { assists, honoured_by: ctx.build.assisted_games.clone() }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortcut_is_keys_that_can_be_pressed() {
        for good in ["a", "?", "+", "K", "é", "mod+k", "mod++", "mod+alt+shift+arrowup", "enter", "f12", "shift+escape"]
        {
            assert!(is_keystroke(good) && !is_reserved(good), "{good}");
        }
        for bad in ["", " ", "ab c", "alt+mod+k", "mod+", "mod", "ctrl", "mod+meta", "Enter", "1a", "👍", "\u{a0}"] {
            assert!(!is_keystroke(bad), "{bad}");
        }
        assert!(is_reserved("mod+W") && is_reserved("tab") && !is_reserved("mod+shift+w"));
    }

    #[test]
    fn only_shortcuts_the_site_has_are_kept() {
        let stored = r#"{"a":["g","h"],"x":["b"],"b":["mod+w"],"c":["1","2","3"],"d":[],"e":"g","f":["k"]}"#;
        let known = ["a", "b", "c", "d", "e", "f"].map(str::to_owned);
        let kept = shortcuts(&js::Json::parse(stored.as_bytes()).unwrap(), &known);
        assert_eq!(kept, js::Json::parse(br#"{"a":["g","h"],"f":["k"]}"#).unwrap());
    }
}
