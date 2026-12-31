//! Which modules a member's profile shows (`lib/profile/modules-schema.ts`, and `setProfileModules` of
//! `lib/profile/plus.server.ts`): a feature that is switched on puts its module there, and off takes it away.

use crate::App;
use crate::fail::Fail;
use crate::js::{self, At, Json};

const MOST_MODULES: usize = 12;
const MADE: [&str; 6] = ["connections", "lights-out", "deck", "chart", "build", "deadlock-build"];

fn text(value: &str) -> Json {
    Json::String(value.to_owned())
}

/// One entry of the stored list as the schema reads it, with its `kind`. None for one it drops.
fn module(entry: &Json) -> Option<(&str, Json)> {
    let kind = entry.get("kind")?.as_str()?;
    entry.as_object()?;
    let config = entry.get("config");
    // An object, of which only the keys the schema names are kept.
    let field = |name: &str| config.and_then(|config| config.get(name));
    if config.is_some_and(|config| config.as_object().is_none()) {
        return None;
    }
    let kept = match kind {
        "about" => {
            config?;
            let said = match field("text") {
                None => "",
                Some(said) => said.as_str().filter(|said| js::points(said) <= 600)?,
            };
            vec![("text".to_owned(), text(said))]
        }
        "stats" | "status" | "wishlist" | "slice-it" | "now" | "stamps" | "webrings" | "endorsements" | "counter" => {
            Vec::new()
        }
        "top-four" => {
            let items = match field("items") {
                None => Vec::new(),
                Some(items) => items
                    .as_array()
                    .filter(|items| items.len() <= 4)?
                    .iter()
                    .map(|item| {
                        let of = item.get("kind")?.as_str().filter(|of| matches!(*of, "game" | "app"))?;
                        let id = item.get("id")?.as_str().filter(|id| (1..=64).contains(&js::points(id)))?;
                        Some(Json::Object(vec![("kind".to_owned(), text(of)), ("id".to_owned(), text(id))]))
                    })
                    .collect::<Option<Vec<_>>>()?,
            };
            vec![("items".to_owned(), Json::Array(items))]
        }
        "made" => {
            let kinds = match field("kinds") {
                None => MADE.map(text).to_vec(),
                Some(kinds) => kinds
                    .as_array()
                    .filter(|kinds| kinds.len() <= MADE.len())?
                    .iter()
                    .map(|one| one.as_str().filter(|one| MADE.contains(one)).map(text))
                    .collect::<Option<Vec<_>>>()?,
            };
            vec![("kinds".to_owned(), Json::Array(kinds))]
        }
        _ => return None,
    };
    let module = Json::Object(vec![("kind".to_owned(), text(kind)), ("config".to_owned(), Json::Object(kept))]);
    Some((kind, module))
}

/// The list as it is to be stored, when adding or dropping `kind` changes it.
fn changed(stored: Option<&Json>, kind: &str, present: bool) -> Option<Vec<Json>> {
    let entries = stored.and_then(Json::as_array).unwrap_or_default();
    let mut modules: Vec<(&str, Json)> = entries.iter().filter_map(module).take(MOST_MODULES).collect();
    let has = modules.iter().any(|(known, _)| *known == kind);
    if present == has || (present && modules.len() >= MOST_MODULES) {
        return None;
    }
    if present {
        let added =
            Json::Object(vec![("kind".to_owned(), text(kind)), ("config".to_owned(), Json::Object(Vec::new()))]);
        modules.push((kind, added));
    } else {
        modules.retain(|(known, _)| *known != kind);
    }
    Some(modules.into_iter().map(|(_, module)| module).collect())
}

/// Puts a module without settings (`stamps`, `webrings`) on the profile, or takes it off.
pub async fn set(app: &App, member: &str, kind: &str, present: bool) -> Result<(), Fail> {
    let sql = r#"select modules from profile_layout where "userId" = $1"#;
    let row = app.db.one("profileLayout.modules", sql, &[&member]).await?;
    let stored: Option<Json> = row.map(|row| row.try_get(0)).transpose()?;
    let Some(next) = changed(stored.as_ref(), kind, present) else { return Ok(()) };
    let sql = r#"insert into profile_layout ("userId", modules, "updatedAt") values ($1, $2, $3)
        on conflict ("userId") do update set modules = excluded.modules, "updatedAt" = excluded."updatedAt""#;
    app.db.all("profileLayout.upsert", sql, &[&member, &Json::Array(next), &At::now()]).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json(text: &str) -> Json {
        Json::parse(text.as_bytes()).unwrap()
    }

    #[test]
    fn what_the_schema_drops_is_dropped_and_the_rest_is_kept() {
        let stored = json(
            r#"[{"kind":"about"},{"kind":"about","config":{"text":"hi","x":1}},{"kind":"stats","config":null},
            {"kind":"made"},{"kind":"nope"},7]"#,
        );
        let next = changed(Some(&stored), "stamps", true).unwrap();
        let expected = r#"[{"kind":"about","config":{"text":"hi"}},{"kind":"made","config":{"kinds":
            ["connections","lights-out","deck","chart","build","deadlock-build"]}},{"kind":"stamps","config":{}}]"#;
        assert_eq!(Json::Array(next), json(expected));
        assert_eq!(changed(Some(&stored), "about", true), None);
        assert_eq!(changed(None, "stamps", false), None);
        assert_eq!(changed(Some(&stored), "made", false).map(|left| left.len()), Some(1));
    }
}
