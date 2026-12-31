//! Incidents and the reactions to them (`engine/incidents.ts`), and the admin's hand on them.

use http::{Method, header};
use serde::Serialize;

use super::{Counts, audit, body, caught, is_admin, scalar, slice, truthy, xp};
use crate::endpoint::{Ctx, Endpoint, LIVE_LIST, Query, Who, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{self, At, Json as Any};
use crate::limit::Limit;
use crate::reply::Reply;

const LIST: Limit = Limit::new("doctrine-incidents", 30.0, 60_000);
const ONE: Limit = Limit::new("doctrine-incident", 30.0, 60_000);
const REPORT: Limit = Limit::new("doctrine-incident-report", 3.0, 300_000);
const REACT: Limit = Limit::new("doctrine-react", 30.0, 60_000);
const ADMIN: Limit = Limit::new("doctrine-admin-incident", 10.0, 60_000);
/// A handler that reads its own body has no cap in Node. This one is past anything the site sends.
const MOST_BODY: usize = 4_000_000;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/doctrine/incidents", list)
            .for_whom(Who::Unasked)
            .limit(LIST)
            .cached(LIVE_LIST)
            .not_micro(),
        endpoint(Method::POST, "/api/doctrine/incidents", report).limit(REPORT).most_body(MOST_BODY).own_body(),
        endpoint(Method::GET, "/api/doctrine/incidents/$id", one)
            .for_whom(Who::Unasked)
            .limit(ONE)
            .cached(LIVE_LIST)
            .not_micro(),
        endpoint(Method::POST, "/api/doctrine/reactions", react).limit(REACT).most_body(MOST_BODY).own_body(),
        endpoint(Method::PATCH, "/api/doctrine/admin/incidents", update).limit(ADMIN).most_body(MOST_BODY).own_body(),
    ]
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Incident {
    id: String,
    codename: String,
    severity: String,
    title: String,
    narrative: String,
    status: String,
    first_reporter_id: Option<String>,
    postmortem_id: Option<String>,
    created_at: At,
    resolved_at: Option<At>,
}

const COLUMNS: &str = r#"select id, codename, severity::text, title, narrative, status::text, "firstReporterId",
    "postmortemId", "createdAt", "resolvedAt" from doctrine_incident"#;

fn incident(row: &tokio_postgres::Row) -> Result<Incident, Fail> {
    Ok(Incident {
        id: row.try_get(0)?,
        codename: row.try_get(1)?,
        severity: row.try_get(2)?,
        title: row.try_get(3)?,
        narrative: row.try_get(4)?,
        status: row.try_get(5)?,
        first_reporter_id: row.try_get(6)?,
        postmortem_id: row.try_get(7)?,
        created_at: row.try_get(8)?,
        resolved_at: row.try_get(9)?,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Event {
    id: String,
    incident_id: String,
    #[serde(rename = "type")]
    kind: String,
    message: String,
    created_at: At,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Reaction {
    id: String,
    user_id: String,
    reaction: String,
    safehouse_id: Option<String>,
    disclosure_id: Option<String>,
    incident_id: Option<String>,
    created_at: At,
}

async fn timelines(ctx: &Ctx, ids: &[String]) -> Result<Vec<Event>, Fail> {
    let sql = r#"select id, "incidentId", type, message, "createdAt" from doctrine_incident_event
        where "incidentId" = any($1) order by "createdAt" asc"#;
    let rows = ctx.db.all("doctrineIncidentEvent.of", sql, &[&ids]).await?;
    rows.iter()
        .map(|row| {
            Ok(Event {
                id: row.try_get(0)?,
                incident_id: row.try_get(1)?,
                kind: row.try_get(2)?,
                message: row.try_get(3)?,
                created_at: row.try_get(4)?,
            })
        })
        .collect()
}

async fn reactions(ctx: &Ctx, ids: &[String]) -> Result<Vec<Reaction>, Fail> {
    let sql = r#"select id, "userId", reaction::text, "safehouseId", "disclosureId", "incidentId", "createdAt"
        from doctrine_reaction where "incidentId" = any($1)"#;
    let rows = ctx.db.all("doctrineReaction.ofIncidents", sql, &[&ids]).await?;
    rows.iter()
        .map(|row| {
            Ok(Reaction {
                id: row.try_get(0)?,
                user_id: row.try_get(1)?,
                reaction: row.try_get(2)?,
                safehouse_id: row.try_get(3)?,
                disclosure_id: row.try_get(4)?,
                incident_id: row.try_get(5)?,
                created_at: row.try_get(6)?,
            })
        })
        .collect()
}

#[derive(Serialize)]
struct Listed {
    #[serde(flatten)]
    incident: Incident,
    #[serde(rename = "_count")]
    count: ReportCount,
    timeline: Vec<Event>,
    reactions: Vec<Reaction>,
}

#[derive(Serialize)]
struct ReportCount {
    reports: i64,
}

fn of<T>(all: &mut Vec<T>, id: &str, key: impl Fn(&T) -> Option<&str>) -> Vec<T> {
    let (mine, rest) = std::mem::take(all).into_iter().partition(|item| key(item) == Some(id));
    *all = rest;
    mine
}

fn json_body(body: &str) -> Reply {
    Reply { status: http::StatusCode::OK, headers: http::HeaderMap::new(), body: body.to_owned().into(), stream: None }
        .header(header::CONTENT_TYPE, "application/json")
}

async fn list(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let limit = js::page_size(query.first("limit"), 10, 50);
    let done = async {
        let load = async || {
            let sql = format!(r#"{COLUMNS} order by "createdAt" desc, id asc limit $1"#);
            let rows = ctx.db.all("doctrineIncident.recent", &sql, &[&limit]).await?;
            let found = rows.iter().map(incident).collect::<Result<Vec<_>, _>>()?;
            let ids: Vec<String> = found.iter().map(|incident| incident.id.clone()).collect();
            let counts = r#"select "incidentId", count(*) from doctrine_incident_report where "incidentId" = any($1)
                group by "incidentId""#;
            let args: [&dyn crate::db::Arg; 1] = [&ids];
            let (mut events, mut reacted, counted) = tokio::try_join!(
                timelines(&ctx, &ids),
                reactions(&ctx, &ids),
                ctx.db.all("doctrineIncidentReport.counts", counts, &args),
            )?;
            let mut reports = std::collections::HashMap::new();
            for row in &counted {
                reports.insert(row.try_get::<_, String>(0)?, row.try_get::<_, i64>(1)?);
            }
            let listed: Vec<Listed> = found
                .into_iter()
                .map(|incident| Listed {
                    timeline: of(&mut events, &incident.id, |event| Some(&event.incident_id)),
                    reactions: of(&mut reacted, &incident.id, |reaction| reaction.incident_id.as_deref()),
                    count: ReportCount { reports: reports.get(&incident.id).copied().unwrap_or(0) },
                    incident,
                })
                .collect();
            String::from_utf8(js::stringify(&listed)?).map_err(Fail::broke)
        };
        let key = format!("doctrine:incidents:recent:{limit}");
        let body = ctx.cache.get(&key, xp::here(15_000), load).await?;
        Ok(json_body(&body))
    };
    caught("GET /api/doctrine/incidents", done.await)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Single {
    #[serde(flatten)]
    incident: Incident,
    #[serde(rename = "_count")]
    count: Counted,
    timeline: Vec<Event>,
    reactions: Vec<Reaction>,
    reports: Vec<Report>,
    reaction_counts: Counts,
    divisiveness: f64,
}

#[derive(Serialize)]
struct Counted {
    reports: i64,
    reactions: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    id: String,
    incident_id: String,
    user_id: String,
    message: String,
    created_at: At,
    user: Reporter,
}

#[derive(Serialize)]
struct Reporter {
    id: String,
    name: Option<String>,
    handle: Option<String>,
}

async fn one(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let done = async {
        let id = ctx.param("id").to_owned();
        let sql = format!("{COLUMNS} where id = $1");
        let Some(row) = ctx.db.one("doctrineIncident.byId", &sql, &[&id]).await? else {
            return Ok(Reply::error(404, "Incident not found"));
        };
        let found = incident(&row)?;
        let reports = r#"select r.id, r."incidentId", r."userId", r.message, r."createdAt", u.id, u.name, u.handle
            from doctrine_incident_report r join "user" u on u.id = r."userId"
            where r."incidentId" = $1 order by r."createdAt" desc limit 50"#;
        let count = r#"select count(*) from doctrine_incident_report where "incidentId" = $1"#;
        let ids = [found.id.clone()];
        let args: [&dyn crate::db::Arg; 1] = [&id];
        let (timeline, reactions, reports, count) = tokio::try_join!(
            timelines(&ctx, &ids),
            reactions(&ctx, &ids),
            ctx.db.all("doctrineIncidentReport.of", reports, &args),
            ctx.db.one("doctrineIncidentReport.count", count, &args),
        )?;
        let reports = reports
            .iter()
            .map(|row| {
                Ok(Report {
                    id: row.try_get(0)?,
                    incident_id: row.try_get(1)?,
                    user_id: row.try_get(2)?,
                    message: row.try_get(3)?,
                    created_at: row.try_get(4)?,
                    user: Reporter { id: row.try_get(5)?, name: row.try_get(6)?, handle: row.try_get(7)? },
                })
            })
            .collect::<Result<Vec<_>, Fail>>()?;
        let counts = Counts::of(reactions.iter().map(|reaction| reaction.reaction.as_str()));
        let count = count.map(|row| row.try_get(0)).transpose()?.unwrap_or(0);
        let divisiveness = counts.divisiveness();
        Reply::json(&Single {
            count: Counted { reports: count, reactions: reactions.len() as i64 },
            incident: found,
            timeline,
            reactions,
            reports,
            reaction_counts: counts,
            divisiveness,
        })
    };
    caught("GET /api/doctrine/incidents/$id", done.await)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Reported<'a> {
    success: bool,
    incident_id: &'a str,
    is_new: bool,
}

/// `generateCodename`.
fn codename() -> String {
    const ADJECTIVES: [&str; 10] =
        ["Silent", "Crimson", "Phantom", "Obsidian", "Hollow", "Burning", "Frozen", "Electric", "Velvet", "Iron"];
    const NOUNS: [&str; 10] =
        ["Eclipse", "Cascade", "Vortex", "Fracture", "Storm", "Breach", "Collapse", "Meridian", "Exodus", "Zenith"];
    let mut bytes = [0u8; 2];
    getrandom::fill(&mut bytes).unwrap_or_else(|error| panic!("no randomness: {error}"));
    format!("{} {}", ADJECTIVES[usize::from(bytes[0]) % 10], NOUNS[usize::from(bytes[1]) % 10])
}

async fn add_event(ctx: &Ctx, incident: &str, kind: &str, message: &str) -> Result<(), Fail> {
    let sql = r#"insert into doctrine_incident_event (id, "incidentId", type, message, "createdAt")
        values ($1, $2, $3, $4, $5)"#;
    let (id, now) = (cuid(), At::now());
    ctx.db.all("doctrineIncidentEvent.create", sql, &[&id, &incident, &kind, &message, &now]).await?;
    ctx.cache.drop_prefix("doctrine:incidents").await;
    Ok(())
}

async fn report(ctx: Ctx, given: Any) -> Result<Reply, Fail> {
    let user = ctx.me()?.id.clone();
    let done = async {
        let given = body(&given)?;
        let text = |name: &str| given.get(name).and_then(Any::as_str).filter(|text| !text.is_empty());
        let (Some(title), Some(message)) = (text("title"), text("message")) else {
            return Ok(Reply::error(400, "Title and message are required"));
        };
        let severity = given
            .get("severity")
            .and_then(Any::as_str)
            .filter(|severity| ["COSMETIC", "DEGRADED", "CRITICAL", "CATASTROPHIC"].contains(severity))
            .unwrap_or("COSMETIC");
        // `contains` of the query builder does not escape `%` and `_`, so this does not either.
        let like = format!("%{}%", slice(title, 20));
        let open =
            r#"select id from doctrine_incident where status in ('ACTIVE', 'MITIGATED') and title ilike $1 limit 1"#;
        if let Some(row) = ctx.db.one("doctrineIncident.open", open, &[&like]).await? {
            let incident: String = row.try_get(0)?;
            let sql = r#"insert into doctrine_incident_report (id, "incidentId", "userId", message, "createdAt")
                values ($1, $2, $3, $4, $5)"#;
            let (id, now) = (cuid(), At::now());
            ctx.db.all("doctrineIncidentReport.create", sql, &[&id, &incident, &user, &message, &now]).await?;
            return Reply::json(&Reported { success: true, incident_id: &incident, is_new: false });
        }
        let (codename, incident, now) = (codename(), cuid(), At::now());
        let tx = ctx.db.begin().await?;
        let sql = r#"insert into doctrine_incident (id, codename, severity, title, narrative, "firstReporterId", "createdAt")
            values ($1, $2, $3::text::"DoctrineIncidentSeverity", $4, $5, $6, $7)"#;
        tx.all("doctrineIncident.create", sql, &[&incident, &codename, &severity, &title, &message, &user, &now])
            .await?;
        let first = r#"insert into doctrine_incident_event (id, "incidentId", type, message, "createdAt")
            values ($1, $2, 'detected', $3, $4)"#;
        let line = format!("Incident \"{codename}\" detected. Severity: {severity}. {message}");
        let id = cuid();
        tx.all("doctrineIncidentEvent.detected", first, &[&id, &incident, &line, &now]).await?;
        tx.commit().await?;
        ctx.cache.drop_prefix("doctrine:incidents").await;
        xp::award(&ctx, &user, "INCIDENT_FIRST_REPORT", vec![("incidentId", Any::String(incident.clone()))]).await?;
        Reply::json(&Reported { success: true, incident_id: &incident, is_new: true })
    };
    caught("POST /api/doctrine/incidents", done.await)
}

#[derive(Serialize)]
struct Success {
    success: bool,
}

async fn react(ctx: Ctx, given: Any) -> Result<Reply, Fail> {
    let user = ctx.me()?.id.clone();
    let done = async {
        let given = body(&given)?;
        let reaction = given
            .get("reaction")
            .and_then(Any::as_str)
            .filter(|reaction| ["FIRE", "BASED", "MID", "CRINGE", "TRASH", "TUNG"].contains(reaction));
        let Some(reaction) = reaction else { return Ok(Reply::error(400, "Invalid reaction type")) };
        let targets: Vec<(&str, &Any)> = ["safehouseId", "disclosureId", "incidentId"]
            .into_iter()
            .filter_map(|name| given.get(name).filter(|value| truthy(Some(value))).map(|value| (name, value)))
            .collect();
        let [(column, target)] = targets[..] else {
            return Ok(Reply::error(400, "Exactly one target (safehouseId, disclosureId, or incidentId) required"));
        };
        // A list or an object would be a filter to the query builder. No row has such an id.
        let Some(target) = target.as_str() else { return Err(Fail::broke("a target that is no text")) };
        let insert = format!(
            r#"insert into doctrine_reaction (id, "userId", reaction, "{column}", "createdAt")
                values ($1, $2, $3::text::"DoctrineReactionType", $4, $5) on conflict ("userId", "{column}") do"#
        );
        let (id, now) = (cuid(), At::now());
        let args: [&dyn crate::db::Arg; 5] = [&id, &user, &reaction, &target, &now];
        if column == "incidentId" {
            // XP for the first reaction to an incident only: the insert that lands once says which that is.
            let sql = format!("{insert} nothing returning id");
            if ctx.db.one("doctrineReaction.first", &sql, &args).await?.is_some() {
                xp::award(&ctx, &user, "INCIDENT_REACTION", vec![("incidentId", Any::String(target.to_owned()))])
                    .await?;
            } else {
                let sql = r#"update doctrine_reaction set reaction = $3::text::"DoctrineReactionType"
                    where "userId" = $1 and "incidentId" = $2 returning id"#;
                let changed = ctx.db.all("doctrineReaction.change", sql, &[&user, &target, &reaction]).await?;
                if changed.is_empty() {
                    return Err(Fail::broke("no reaction to change"));
                }
            }
        } else {
            let sql = format!("{insert} update set reaction = excluded.reaction returning id");
            ctx.db.all("doctrineReaction.upsert", &sql, &args).await?;
        }
        for prefix in ["doctrine:incidents", "doctrine:safehouse", "doctrine:disclosures"] {
            ctx.cache.drop_prefix(prefix).await;
        }
        Reply::json(&Success { success: true })
    };
    caught("POST /api/doctrine/reactions", done.await)
}

#[derive(Serialize)]
struct Updated {
    success: bool,
    incident: Option<WithTimeline>,
}

#[derive(Serialize)]
struct WithTimeline {
    #[serde(flatten)]
    incident: Incident,
    timeline: Vec<Event>,
}

async fn update(ctx: Ctx, given: Any) -> Result<Reply, Fail> {
    let admin = ctx.me()?.id.clone();
    let done = async {
        if !is_admin(&ctx, &admin).await? {
            return Ok(Reply::error(403, "Admin access required"));
        }
        let given = body(&given)?;
        if !truthy(given.get("id")) {
            return Ok(Reply::error(400, "Incident id is required"));
        }
        let id = scalar(given.get("id").unwrap_or(&Any::Null))?;
        let text = |name: &str| given.get(name).and_then(Any::as_str).filter(|text| !text.is_empty());
        if let Some(narrative) = text("narrative") {
            let sql = "update doctrine_incident set narrative = $2 where id = $1 returning id";
            if ctx.db.all("doctrineIncident.narrative", sql, &[&id, &narrative]).await?.is_empty() {
                return Err(Fail::broke("no such incident"));
            }
        }
        if let Some(message) = text("timelineMessage") {
            add_event(&ctx, &id, "update", message).await?;
        }
        let status = given.get("status").and_then(Any::as_str);
        if let Some(status) = status.filter(|status| ["ACTIVE", "MITIGATED", "RESOLVED", "LEGENDARY"].contains(status))
        {
            let resolved = matches!(status, "RESOLVED" | "LEGENDARY").then(At::now);
            let sql = r#"update doctrine_incident set status = $2::text::"DoctrineIncidentStatus",
                "resolvedAt" = coalesce($3, "resolvedAt") where id = $1 returning id"#;
            if ctx.db.all("doctrineIncident.status", sql, &[&id, &status, &resolved]).await?.is_empty() {
                return Err(Fail::broke("no such incident"));
            }
            let line = format!("Incident status changed to {status}.");
            add_event(&ctx, &id, &status.to_ascii_lowercase(), &line).await?;
            ctx.cache.drop_prefix("doctrine:incidents").await;
        }
        let sql = format!("{COLUMNS} where id = $1");
        let found = match ctx.db.one("doctrineIncident.byId", &sql, &[&id]).await? {
            Some(row) => {
                let incident = incident(&row)?;
                let timeline = timelines(&ctx, std::slice::from_ref(&incident.id)).await?;
                Some(WithTimeline { incident, timeline })
            }
            None => None,
        };
        audit(&ctx, &admin, "doctrine.incident.update", "DoctrineIncident", &id, status.unwrap_or("update")).await;
        Reply::json(&Updated { success: true, incident: found })
    };
    caught("PATCH /api/doctrine/admin/incidents", done.await)
}
