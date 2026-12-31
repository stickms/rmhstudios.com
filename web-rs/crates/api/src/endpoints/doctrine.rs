//! Doctrine (`features/doctrine/api`): puzzles, reputation and its ledger, incidents, the Safehouse, recruitment and
//! the admin actions. Every handler there but two catches its own errors, and `caught` does the same.

mod generator;
mod incidents;
mod members;
mod puzzles;
mod reputation;
mod safehouse;
mod xp;
mod zone;

use crate::App;
use crate::endpoint::Endpoint;
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{self, At, Json};
use crate::reply::{Answer, Reply};

pub fn endpoints() -> Vec<Endpoint> {
    [
        reputation::endpoints(),
        incidents::endpoints(),
        puzzles::endpoints(),
        safehouse::endpoints(),
        members::endpoints(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// A handler's `try … catch`: a 500 that is an answer, with the headers of one.
fn caught<T: Answer>(label: &str, done: Result<T, Fail>) -> Result<Reply, Fail> {
    match done.and_then(Answer::reply) {
        Err(Fail::Broke(broke)) => {
            crate::metrics::error(label, &broke.why, None);
            Ok(broke_reply())
        }
        other => other,
    }
}

fn broke_reply() -> Reply {
    Reply::error(500, "Internal Server Error")
}

/// `await request.json()` and then taking it apart: what is no JSON, or `null`, is thrown.
fn body(value: &Json) -> Result<&Json, Fail> {
    if value.is_null() { Err(Fail::broke("no JSON")) } else { Ok(value) }
}

/// JavaScript's idea of whether a field of a body is something.
fn truthy(value: Option<&Json>) -> bool {
    match value {
        None | Some(Json::Null) => false,
        Some(Json::Bool(on)) => *on,
        Some(Json::Number(number)) => *number != 0.0,
        Some(Json::String(text)) => !text.is_empty(),
        Some(Json::Array(_) | Json::Object(_)) => true,
    }
}

/// A scalar as the driver sends it to a text column. A list or an object is refused: the query builder would read some
/// of them as a filter.
fn scalar(value: &Json) -> Result<String, Fail> {
    match value {
        Json::String(text) => Ok(text.clone()),
        Json::Bool(on) => Ok(on.to_string()),
        Json::Number(number) => Ok(ryu_js::Buffer::new().format(*number).to_owned()),
        _ => Err(Fail::broke("not a text")),
    }
}

/// `text.slice(0, most)` as it arrives in the database: half a character is U+FFFD there.
fn slice(text: &str, most: usize) -> String {
    let mut kept = js::head(text, most).to_owned();
    if js::len(&kept) < most && kept.len() < text.len() {
        kept.push('\u{fffd}');
    }
    kept
}

/// `db.user.findUnique(…).isAdmin`, read now and not from the session's copy.
async fn is_admin(app: &App, user: &str) -> Result<bool, Fail> {
    let row = app.db.one("doctrine.isAdmin", r#"select "isAdmin" from "user" where id = $1"#, &[&user]).await?;
    Ok(row.map(|row| row.try_get(0)).transpose()?.unwrap_or(false))
}

/// `TIER_HIERARCHY` of `getUserTier`, read now: a tier just taken away is gone. A word that is no tier opens nothing
/// (`None`).
async fn tier(app: &App, user: &str) -> Result<Option<u8>, Fail> {
    let row = app.db.one("doctrine.tier", r#"select "doctrineTier" from "user" where id = $1"#, &[&user]).await?;
    let tier: String = row.map(|row| row.try_get(0)).transpose()?.unwrap_or_else(|| "PUBLIC".to_owned());
    Ok(level(&tier))
}

const INSIDER: Option<u8> = Some(1);
const OPERATOR: Option<u8> = Some(2);

fn level(tier: &str) -> Option<u8> {
    match tier {
        "PUBLIC" => Some(0),
        "INSIDER" => INSIDER,
        "OPERATOR" => OPERATOR,
        _ => None,
    }
}

/// `logAdminAction`: a failure is logged and nothing else.
async fn audit(app: &App, admin: &str, action: &str, target_type: &str, target: &str, detail: &str) {
    let sql = r#"insert into admin_audit_log (id, "adminId", action, "targetType", "targetId", detail, "createdAt")
        values ($1, $2, $3, $4, $5, $6, $7)"#;
    let (id, detail, now) = (cuid(), slice(detail, 500), At::now());
    let done =
        app.db.all("adminAuditLog.create", sql, &[&id, &admin, &action, &target_type, &target, &detail, &now]).await;
    if let Err(error) = done {
        eprintln!("[audit] failed to log action: {error:?}");
    }
}

#[derive(serde::Serialize, Default)]
struct Counts {
    fire: u32,
    based: u32,
    mid: u32,
    cringe: u32,
    trash: u32,
    tung: u32,
}

impl Counts {
    /// `aggregateReactions`.
    fn of<'a>(reactions: impl IntoIterator<Item = &'a str>) -> Counts {
        let mut counts = Counts::default();
        for reaction in reactions {
            match reaction {
                "FIRE" => counts.fire += 1,
                "BASED" => counts.based += 1,
                "MID" => counts.mid += 1,
                "CRINGE" => counts.cringe += 1,
                "TRASH" => counts.trash += 1,
                "TUNG" => counts.tung += 1,
                _ => {}
            }
        }
        counts
    }

    /// `calculateDivisiveness`, in the same order of operations.
    fn divisiveness(&self) -> f64 {
        let total = self.fire + self.based + self.mid + self.cringe + self.trash + self.tung;
        if total < 10 {
            return 0.0;
        }
        let positive = f64::from(self.fire + self.based);
        let negative = f64::from(self.cringe + self.trash);
        let sides = if positive + negative == 0.0 { 1.0 } else { positive + negative };
        let polarization = 1.0 - (positive - negative).abs() / sides;
        let chaos = f64::from(self.tung) / f64::from(total);
        let engagement = 1.0 - f64::from(self.mid) / f64::from(total);
        ((polarization * 0.5 + chaos * 0.3 + engagement * 0.2) * 100.0 + 0.5).floor()
    }
}
