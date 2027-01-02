//! Time zones: the database's own list, for the names that it and `Intl` both know. Any other name is left to Node
//! where that can be, and is no zone where it cannot.

use std::collections::HashMap;

use tokio::sync::OnceCell;

use crate::App;
use crate::fail::Fail;
use crate::js::At;

const AREAS: [&str; 9] =
    ["africa", "america", "antarctica", "asia", "atlantic", "australia", "europe", "indian", "pacific"];

/// The database's spelling of a zone, or `None` for a name that is not surely one.
pub async fn known(app: &App, name: &str) -> Result<Option<&'static str>, Fail> {
    static ZONES: OnceCell<HashMap<String, String>> = OnceCell::const_new();
    let zones = ZONES
        .get_or_try_init(async || {
            let rows = app.db.all("doctrine.zones", "select name from pg_timezone_names", &[]).await?;
            let mut zones = HashMap::new();
            for row in &rows {
                let name: String = row.try_get(0)?;
                let lower = name.to_ascii_lowercase();
                if lower == "utc" || lower.split_once('/').is_some_and(|(area, _)| AREAS.contains(&area)) {
                    zones.insert(lower, name);
                }
            }
            Ok::<_, Fail>(zones)
        })
        .await?;
    Ok(zones.get(&name.to_ascii_lowercase()).map(String::as_str))
}

/// What the clocks of `zone` read at `at`, as a moment whose UTC parts are theirs.
pub async fn local(app: &App, zone: &str, at: At) -> Result<At, Fail> {
    let sql = "select ($1::timestamp at time zone 'UTC') at time zone $2";
    let row = app.db.one("doctrine.localTime", sql, &[&at, &zone]).await?;
    Ok(row.ok_or_else(|| Fail::broke("no time"))?.try_get(0)?)
}

/// The hour, 0 to 23, of a moment read by `local`.
pub fn hour(local: At) -> i64 {
    local.0.rem_euclid(crate::js::DAY) / 3_600_000
}

/// `SAHUR_WINDOW.startHour`.
pub const SAHUR_HOUR: i64 = 3;
