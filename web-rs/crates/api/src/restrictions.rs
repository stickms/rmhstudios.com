//! A member's timeouts (`lib/moderation/restrictions.server.ts`). Every write that a timeout gates asks here before it
//! writes. Node keeps what it read for 30 seconds; this reads each time, which is never later.

use http::StatusCode;
use serde::Serialize;

use crate::App;
use crate::fail::Fail;
use crate::js::At;
use crate::reply::Reply;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Refusal<'a> {
    error: String,
    code: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    ends_at: Option<At>,
    feature: &'a str,
    until: Option<At>,
}

/// `restrictionResponse`: the 403 for a member who is timed out of `feature`, else nothing.
pub async fn refusal(app: &App, member: &str, feature: &str) -> Result<Option<Reply>, Fail> {
    let sql = r#"select "expiresAt" from feature_restriction
        where "userId" = $1 and feature = $2 and "liftedAt" is null and ("expiresAt" is null or "expiresAt" > $3)
        order by "expiresAt" desc nulls first limit 1"#;
    let Some(row) = app.db.one("featureRestriction.active", sql, &[&member, &feature, &At::now()]).await? else {
        return Ok(None);
    };
    // The longest wins, and one without an end beats any.
    let until: Option<At> = row.try_get(0)?;
    let see = "See Settings, Account status";
    let (error, code) = match until {
        None => (format!("This is restricted on your account. {see}"), "FEATURE_RESTRICTED"),
        Some(until) => (format!("This is restricted on your account until {until}. {see}"), "FEATURE_RESTRICTED_UNTIL"),
    };
    let body = Refusal { error, code, ends_at: until, feature, until };
    Ok(Some(Reply::json(&body)?.status(StatusCode::FORBIDDEN)))
}
