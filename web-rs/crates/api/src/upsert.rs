//! `db.thing.upsert` as the site's query builder runs it (`lib/db/query/model.ts`): one statement that inserts or
//! updates. With nothing to change it looks first and writes nothing, so that the row's update time stays.

use tokio_postgres::Row;

use crate::db::{Db, Sql};
use crate::fail::Fail;
use crate::js::{At, Json};

/// A value of a column.
#[derive(Clone, Debug)]
pub enum Val {
    Text(Option<String>),
    Bool(bool),
    Int(Option<i32>),
    Time(Option<At>),
    Json(Json),
    Texts(Vec<String>),
}

impl Val {
    pub fn text(value: &str) -> Val {
        Val::Text(Some(value.to_owned()))
    }

    /// Keeps it for a statement, and gives its place.
    pub fn arg(&self, sql: &mut Sql) -> String {
        match self.clone() {
            Val::Text(value) => sql.arg(value),
            Val::Bool(value) => sql.arg(value),
            Val::Int(value) => sql.arg(value),
            Val::Time(value) => sql.arg(value),
            Val::Json(value) => sql.arg(value),
            Val::Texts(value) => sql.arg(value),
        }
    }
}

pub type Column = (&'static str, Val);

pub struct Upsert<'a> {
    pub table: &'static str,
    /// The columns of the unique key, which say which row.
    pub key: &'a [Column],
    /// What a new row has and an old one keeps, such as its id.
    pub create_only: &'a [Column],
    /// What is written either way.
    pub set: &'a [Column],
    /// The schema has `$onUpdate` on `updatedAt`.
    pub updated_at: bool,
    /// The columns of the row to give back.
    pub returning: &'static str,
}

impl Upsert<'_> {
    pub async fn run(&self, db: &Db, name: &'static str) -> Result<Row, Fail> {
        let missing = || Fail::broke(format_args!("{name} wrote nothing"));
        if self.set.is_empty() {
            if let Some(row) = self.find(db, name).await? {
                return Ok(row);
            }
            if let Some(row) = self.insert(db, name).await? {
                return Ok(row);
            }
            return self.find(db, name).await?.ok_or_else(missing);
        }
        self.insert(db, name).await?.ok_or_else(missing)
    }

    async fn find(&self, db: &Db, name: &'static str) -> Result<Option<Row>, Fail> {
        let mut sql = Sql::new(&format!("select {} from {}", self.returning, self.table));
        for (at, (column, value)) in self.key.iter().enumerate() {
            let value = value.arg(&mut sql);
            let joint = if at == 0 { "where" } else { "and" };
            sql.push(&format!(r#" {joint} "{column}" = {value}"#));
        }
        sql.one(db, name).await
    }

    async fn insert(&self, db: &Db, name: &'static str) -> Result<Option<Row>, Fail> {
        let mut sql = Sql::default();
        let mut columns = Vec::new();
        let mut places = Vec::new();
        for (column, value) in self.key.iter().chain(self.create_only).chain(self.set) {
            columns.push(format!(r#""{column}""#));
            places.push(value.arg(&mut sql));
        }
        if self.updated_at {
            columns.push(r#""updatedAt""#.to_owned());
            places.push(sql.arg(At::now()));
        }
        let target = self.key.iter().map(|(column, _)| format!(r#""{column}""#)).collect::<Vec<_>>().join(", ");
        let then = if self.set.is_empty() {
            "nothing".to_owned()
        } else {
            let mut set: Vec<String> =
                self.set.iter().map(|(column, _)| format!(r#""{column}" = excluded."{column}""#)).collect();
            if self.updated_at {
                set.push(r#""updatedAt" = excluded."updatedAt""#.to_owned());
            }
            format!("update set {}", set.join(", "))
        };
        sql.text = format!(
            "insert into {} ({}) values ({}) on conflict ({target}) do {then} returning {}",
            self.table,
            columns.join(", "),
            places.join(", "),
            self.returning,
        );
        sql.one(db, name).await
    }
}
