//! Per-feature timeouts (`lib/moderation/restrictions.server.ts`). Every write that a timeout can gate asks first.

use serde::{Deserialize, Serialize};

use crate::cache::Keep;
use crate::endpoint::Ctx;
use crate::fail::Fail;
use crate::js::At;
use crate::reply::Reply;

/// As Node keeps it, under the same key.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Active {
    feature: String,
    expires_at: Option<f64>,
}

#[derive(Serialize)]
struct Refused<'a> {
    error: String,
    code: &'a str,
    #[serde(rename = "endsAt", skip_serializing_if = "Option::is_none")]
    ends_at: Option<At>,
    feature: &'a str,
    until: Option<At>,
}

/// `restrictionResponse`: refuses a member who is timed out of `feature`.
pub async fn check(ctx: &Ctx, member: &str, feature: &str) -> Result<(), Fail> {
    let load = async || {
        let sql = r#"select feature, "expiresAt" from feature_restriction
            where "userId" = $1 and "liftedAt" is null and ("expiresAt" is null or "expiresAt" > $2)"#;
        let now = At::now();
        let rows = ctx.db.all("featureRestriction.active", sql, &[&member, &now]).await?;
        let rows = rows.iter().map(|row| {
            let until: Option<At> = row.try_get(1)?;
            Ok(Active { feature: row.try_get(0)?, expires_at: until.map(|until| until.0 as f64) })
        });
        rows.collect::<Result<Vec<_>, Fail>>()
    };
    let kept = ctx.cache.get(&format!("feature-restrictions:{member}"), Keep::ms(30_000), load).await?;
    let now = At::now().0 as f64;
    // The longest one wins, and one without an end beats any other.
    let longest = kept
        .iter()
        .filter(|row| row.feature == feature && row.expires_at.is_none_or(|until| until > now))
        .map(|row| row.expires_at.unwrap_or(f64::INFINITY))
        .max_by(f64::total_cmp);
    let Some(longest) = longest else { return Ok(()) };
    let until = longest.is_finite().then_some(At(longest as i64));
    let error = match until {
        Some(until) => {
            format!("This is restricted on your account until {until}. See Settings, Account status")
        }
        None => "This is restricted on your account. See Settings, Account status".to_owned(),
    };
    let code = if until.is_some() { "FEATURE_RESTRICTED_UNTIL" } else { "FEATURE_RESTRICTED" };
    let body = Refused { error, code, ends_at: until, feature, until };
    Err(Reply::json(&body)?.status(http::StatusCode::FORBIDDEN).into())
}

pub use check as refusal;
