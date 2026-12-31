//! Where a page of a list ends (`lib/feed/cursor.ts`): the time and the id of its last row, in a text that a reader sends
//! back for the next page.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

use crate::db::Sql;
use crate::fail::Fail;
use crate::js::{self, At, Json};

pub struct Cursor {
    pub at: At,
    pub id: String,
}

impl Cursor {
    pub fn write(at: At, id: &str) -> String {
        let text = |text: String| Json::String(text);
        let token = [("t", text(at.to_string())), ("i", text(id.to_owned()))];
        let token = Json::Object(token.map(|(name, value)| (name.to_owned(), value)).into());
        URL_SAFE_NO_PAD.encode(js::stringify(&token).unwrap_or_default())
    }

    /// What `write` wrote. Node takes many more texts for a cursor, dates of every kind among them.
    pub fn read(token: &str) -> Option<Cursor> {
        let token = Json::parse(&URL_SAFE_NO_PAD.decode(token).ok()?)?;
        Some(Cursor { at: At::parse(token.get("t")?.as_str()?)?, id: token.get("i")?.as_str()?.to_owned() })
    }

    /// Of a `cursor` in an address. One that neither server wrote is left to Node.
    pub fn of(token: Option<&str>) -> Result<Option<Cursor>, Fail> {
        match token.filter(|token| !token.is_empty()) {
            Some(token) => Cursor::read(token).map(Some).ok_or(Fail::Node),
            None => Ok(None),
        }
    }

    /// `keysetWhere`: the rows of `table` that come after it where the newest is first.
    pub fn before(&self, sql: &mut Sql, table: &str) {
        self.beyond(sql, table, '<');
    }

    /// The same where the oldest is first.
    pub fn after(&self, sql: &mut Sql, table: &str) {
        self.beyond(sql, table, '>');
    }

    fn beyond(&self, sql: &mut Sql, table: &str, than: char) {
        let (at, id) = (sql.arg(self.at), sql.arg(self.id.clone()));
        sql.push(&format!(
            r#" and ({table}."createdAt" {than} {at} or ({table}."createdAt" = {at} and {table}.id {than} {id}))"#
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cursor_is_read_back_and_nothing_else_is() {
        // Buffer.from(JSON.stringify({ t: '2026-01-02T03:04:05.006Z', i: 'x' })).toString('base64url')
        let token = "eyJ0IjoiMjAyNi0wMS0wMlQwMzowNDowNS4wMDZaIiwiaSI6IngifQ";
        let cursor = Cursor::read(token).unwrap();
        assert_eq!((cursor.at.to_string().as_str(), cursor.id.as_str()), ("2026-01-02T03:04:05.006Z", "x"));
        assert_eq!(Cursor::write(cursor.at, &cursor.id), token);
        for other in ["2026-01-02", "x", "e30", &format!("{token}=")] {
            assert!(Cursor::read(other).is_none() && matches!(Cursor::of(Some(other)), Err(Fail::Node)), "{other}");
        }
        assert!(matches!((Cursor::of(None), Cursor::of(Some(""))), (Ok(None), Ok(None))));
    }
}
