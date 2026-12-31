//! Per-feature timeouts (`lib/moderation/restrictions.server.ts`): every write that a timeout can gate asks `refusal`
//! before it writes. The list is kept for half a minute under Node's key, and both servers read it.

use std::fmt::Write;

use http::StatusCode;
use serde::{Deserialize, Serialize};

use crate::App;
use crate::cache::Keep;
use crate::fail::Fail;
use crate::js::At;
use crate::reply::Reply;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Active {
    feature: String,
    /// Epoch milliseconds; null for good.
    expires_at: Option<i64>,
}

#[derive(Serialize)]
struct Refused<'a> {
    error: String,
    code: &'static str,
    #[serde(rename = "endsAt", skip_serializing_if = "Option::is_none")]
    ends_at: Option<At>,
    feature: &'a str,
    until: Option<At>,
}

/// `pickActiveRestriction`: none, one for good, or the one that lasts longest.
fn pick(rows: &[Active], feature: &str, now: i64) -> Option<Option<At>> {
    let live = rows.iter().filter(|row| row.feature == feature && row.expires_at.is_none_or(|end| end > now));
    let ends: Vec<Option<i64>> = live.map(|row| row.expires_at).collect();
    if ends.is_empty() {
        return None;
    }
    if ends.contains(&None) {
        return Some(None);
    }
    Some(ends.into_iter().flatten().max().map(At))
}

/// `restrictionResponse`: the 403 for a member who is timed out of `feature`, else nothing.
pub async fn refusal(app: &App, user: &str, feature: &str) -> Result<(), Fail> {
    let load = async || {
        let sql = r#"select feature, "expiresAt" from feature_restriction
            where "userId" = $1 and "liftedAt" is null and ("expiresAt" is null or "expiresAt" > $2)"#;
        let rows = app.db.all("featureRestriction.active", sql, &[&user, &At::now()]).await?;
        rows.iter()
            .map(|row| {
                Ok(Active { feature: row.try_get(0)?, expires_at: row.try_get::<_, Option<At>>(1)?.map(|at| at.0) })
            })
            .collect::<Result<Vec<_>, Fail>>()
    };
    let rows = app.cache.get(&format!("feature-restrictions:{user}"), Keep::ms(30_000), load).await?;
    let Some(until) = pick(&rows, feature, At::now().0) else { return Ok(()) };
    let mut error = String::from("This is restricted on your account");
    if let Some(until) = until {
        write!(error, " until {until}").map_err(Fail::broke)?;
    }
    error.push_str(". See Settings, Account status");
    let code = if until.is_some() { "FEATURE_RESTRICTED_UNTIL" } else { "FEATURE_RESTRICTED" };
    let body = Refused { error, code, ends_at: until, feature, until };
    Err(Reply::json(&body)?.status(StatusCode::FORBIDDEN).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_longest_wins() {
        let row = |expires_at| Active { feature: "comment".to_owned(), expires_at };
        assert_eq!(pick(&[row(Some(5))], "post", 0), None);
        assert_eq!(pick(&[row(Some(5))], "comment", 5), None);
        assert_eq!(pick(&[row(Some(5)), row(Some(9))], "comment", 0), Some(Some(At(9))));
        assert_eq!(pick(&[row(Some(5)), row(None)], "comment", 0), Some(None));
    }
}
