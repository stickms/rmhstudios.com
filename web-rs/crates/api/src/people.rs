//! How a member is shown beside what they write (`lib/user-display.ts`, `lib/user-display.server.ts`).

use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tokio_postgres::Row;

use crate::App;
use crate::cache::{Keep, display_key};
use crate::fail::Fail;
use crate::js::Json;

/// `ResolvedUser`. The same for every viewer.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Person {
    pub id: String,
    pub name: Option<String>,
    pub image: Option<String>,
    pub username: Option<String>,
    pub handle: Option<String>,
    pub is_verified: bool,
    pub is_admin: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_bot: Option<bool>,
    /// They hide the counts on their posts from everybody else. Only ever there as `true`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hide_counts: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cosmetics: Option<Json>,
}

/// What `read` wants, of `"user" u left join user_profile up`. `skip` columns may come before.
pub const COLUMNS: &str = r#"u.id, coalesce(up."displayName", u.name), coalesce(up."customImage", u.image), u.username,
    u.handle, u."isVerified", u."isAdmin", u."isBot", coalesce(up."hideCountsOnMine", false),
    array(select i."itemId"::text from user_inventory i where i."userId" = u.id and i.equipped)"#;
pub const FROM: &str = r#""user" u left join user_profile up on up."userId" = u.id"#;
/// How many columns that is.
pub const WIDTH: usize = 10;

impl Person {
    /// For somebody who is not there any more.
    pub fn nameless(id: &str) -> Person {
        Person {
            id: id.to_owned(),
            name: None,
            image: None,
            username: None,
            handle: None,
            is_verified: false,
            is_admin: false,
            is_bot: None,
            hide_counts: None,
            cosmetics: None,
        }
    }

    pub fn read(app: &App, row: &Row, skip: usize) -> Result<Person, Fail> {
        let items: Vec<String> = row.try_get(skip + 9)?;
        Ok(Person {
            id: row.try_get(skip)?,
            name: row.try_get(skip + 1)?,
            image: row.try_get(skip + 2)?,
            username: row.try_get(skip + 3)?,
            handle: row.try_get(skip + 4)?,
            is_verified: row.try_get(skip + 5)?,
            is_admin: row.try_get(skip + 6)?,
            is_bot: Some(row.try_get(skip + 7)?),
            hide_counts: Some(row.try_get(skip + 8)?).filter(|hide| *hide),
            cosmetics: cosmetics(&app.build.cosmetics, &items),
        })
    }

    /// Whether `viewer` may not see the numbers on this member's posts (`countsHiddenFrom`).
    pub fn hides_counts_from(&self, viewer: Option<&str>) -> bool {
        self.hide_counts == Some(true) && viewer != Some(&self.id)
    }
}

/// What the items of the shop that they wear look like (`resolveEquippedCosmetics`): the last of a kind wins, at the
/// first one's place.
pub fn cosmetics(shop: &HashMap<String, Json>, items: &[String]) -> Option<Json> {
    let mut worn: Vec<(String, Json)> = Vec::new();
    for (kind, look) in items.iter().filter_map(|item| shop.get(item)?.as_object()).flatten() {
        match worn.iter_mut().find(|(known, _)| known == kind) {
            Some((_, known)) => *known = look.clone(),
            None => worn.push((kind.clone(), look.clone())),
        }
    }
    (!worn.is_empty()).then_some(Json::Object(worn))
}

async fn load(app: &App, ids: &[String]) -> Result<HashMap<String, Person>, Fail> {
    let sql = format!("select {COLUMNS} from {FROM} where u.id = any($1)");
    let rows = app.db.all("user.display", &sql, &[&ids]).await?;
    rows.iter().map(|row| Person::read(app, row, 0).map(|person| (person.id.clone(), person))).collect()
}

/// Straight from the database, where Node joins the member to the row (`userDisplaySelect`).
pub async fn fresh(app: &App, ids: &[String]) -> Result<HashMap<String, Arc<Person>>, Fail> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    Ok(load(app, ids).await?.into_iter().map(|(id, person)| (id, Arc::new(person))).collect())
}

/// `getUserDisplayMap`: kept for a minute, by both servers.
pub async fn known(app: &App, ids: &[String]) -> Result<HashMap<String, Arc<Person>>, Fail> {
    let keys: Vec<String> = ids.iter().map(|id| display_key(id)).collect();
    let load = async |missing: Vec<String>| {
        let of = |key: &String| key.split_once(':').map(|(_, id)| id.to_owned());
        let found = load(app, &missing.iter().filter_map(of).collect::<Vec<_>>()).await?;
        Ok(found.into_iter().map(|(id, person)| (display_key(&id), person)).collect())
    };
    let found = app.cache.many(&keys, Keep::ms(60_000), load).await?;
    Ok(found.into_values().map(|person| (person.id.clone(), person)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_of_a_kind_is_worn() {
        let look = |json: &str| Json::parse(json.as_bytes()).unwrap();
        let shop = HashMap::from([
            ("red".to_owned(), look(r#"{"nameColor":{"color":"red"}}"#)),
            ("blue".to_owned(), look(r#"{"nameColor":{"color":"blue"}}"#)),
            ("cat".to_owned(), look(r#"{"pet":{"emoji":"🐈"}}"#)),
        ]);
        let worn = cosmetics(&shop, &["red", "cat", "gone", "blue"].map(str::to_owned));
        assert_eq!(worn, Some(look(r#"{"nameColor":{"color":"blue"},"pet":{"emoji":"🐈"}}"#)));
        assert_eq!(cosmetics(&shop, &["gone".to_owned()]), None);
    }
}
