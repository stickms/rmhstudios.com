//! The desk's side of rides (`lib/rideshare/api/admin.*.server.ts`): driver applications, the one decision on each,
//! and the rides there were.

use http::Method;
use serde::Serialize;

use super::admin::log_action;
use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At};
use crate::limit::WRITE;
use crate::reply::Reply;
use crate::valid::{object, one_of, text, trimmed};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/admin/rideshare/applications", applications).for_whom(Who::Admin),
        endpoint(Method::PATCH, "/api/admin/rideshare/applications", decide)
            .for_whom(Who::Admin)
            .limit(WRITE.by_member()),
        endpoint(Method::GET, "/api/admin/rideshare/rides", rides).for_whom(Who::Admin),
    ]
}

#[derive(Serialize)]
struct Rider {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    email: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Application {
    id: String,
    status: String,
    user: Rider,
    vehicle_make: String,
    vehicle_model: String,
    vehicle_year: i32,
    vehicle_color: String,
    license_plate: String,
    vehicle_class: String,
    seats: i32,
    license_number: Option<String>,
    rejection_reason: Option<String>,
    created_at: At,
    reviewed_at: Option<At>,
}

#[derive(Serialize)]
struct Applications {
    items: Vec<Application>,
}

const STATUSES: [&str; 3] = ["PENDING", "APPROVED", "REJECTED"];

async fn applications(ctx: Ctx, query: crate::endpoint::Query) -> Result<Reply, Fail> {
    let asked = query.first("status").unwrap_or("PENDING");
    let status = STATUSES.into_iter().find(|status| *status == asked).unwrap_or("PENDING");
    let order = if status == "PENDING" { "asc" } else { "desc" };
    let sql = format!(
        r#"select d.id, d.status::text, u.id, u.name, u.handle, u.image, u.email, d."vehicleMake",
        d."vehicleModel", d."vehicleYear", d."vehicleColor", d."licensePlate", d."vehicleClass"::text, d.seats,
        d."licenseNumber", d."rejectionReason", d."createdAt", d."reviewedAt"
        from rideshare_driver d join "user" u on u.id = d."userId" where d.status::text = $1
        order by d."createdAt" {order}, d.id limit 100"#
    );
    let mut items = Vec::new();
    for row in ctx.db.all("rideshareDriver.byStatus", &sql, &[&status]).await? {
        items.push(Application {
            id: row.try_get(0)?,
            status: row.try_get(1)?,
            user: Rider {
                id: row.try_get(2)?,
                name: row.try_get(3)?,
                handle: row.try_get(4)?,
                image: row.try_get(5)?,
                email: row.try_get(6)?,
            },
            vehicle_make: row.try_get(7)?,
            vehicle_model: row.try_get(8)?,
            vehicle_year: row.try_get(9)?,
            vehicle_color: row.try_get(10)?,
            license_plate: row.try_get(11)?,
            vehicle_class: row.try_get(12)?,
            seats: row.try_get(13)?,
            license_number: row.try_get(14)?,
            rejection_reason: row.try_get(15)?,
            created_at: row.try_get(16)?,
            reviewed_at: row.try_get(17)?,
        });
    }
    Reply::json(&Applications { items })
}

struct Decision {
    id: String,
    action: &'static str,
    reason: Option<String>,
}

impl Input for Decision {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let refused = |_| Invalid::Saying(Box::new(Reply::error(400, "Invalid request")));
        let read = || {
            let fields = object(given.body)?;
            Ok(Decision {
                id: fields.must("id", text(1..=usize::MAX))?.to_owned(),
                action: fields.must("action", one_of(&["approve", "reject"]))?,
                reason: fields.maybe("rejectionReason", trimmed(0..=500))?.map(str::to_owned),
            })
        };
        read().map_err(|no: crate::valid::No| refused(no))
    }
}

#[derive(Serialize)]
struct Decided {
    status: &'static str,
}

async fn decide(ctx: Ctx, decision: Decision) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = "select status::text from rideshare_driver where id = $1";
    let Some(driver) = ctx.db.one("rideshareDriver.byId", sql, &[&decision.id]).await? else {
        return Ok(Reply::error(404, "Application not found"));
    };
    let reviewed = || Ok(Reply::error(409, "Application already reviewed."));
    if driver.try_get::<_, &str>(0)? != "PENDING" {
        return reviewed();
    }
    let approve = decision.action == "approve";
    let status = if approve { "APPROVED" } else { "REJECTED" };
    let reason = decision.reason.filter(|reason| !reason.is_empty());
    let kept = (!approve).then(|| reason.clone().unwrap_or_else(|| "Application not approved.".to_owned()));
    let sql = r#"update rideshare_driver set status = $2::text::"DriverApplicationStatus", "rejectionReason" = $3,
        "reviewedById" = $4, "reviewedAt" = $5, "updatedAt" = $5 where id = $1 and status = 'PENDING' returning id"#;
    let args = [&decision.id as _, &status as _, &kept as _, me as _, &At::now() as _];
    if ctx.db.all("rideshareDriver.decide", sql, &args).await?.is_empty() {
        return reviewed();
    }
    let action = if approve { "rideshare.driver.approve" } else { "rideshare.driver.reject" };
    let detail = reason.filter(|_| !approve);
    log_action(&ctx, me, action, "rideshare_driver", &decision.id, detail.as_deref()).await;
    Reply::json(&Decided { status })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Ride {
    id: String,
    ride_class: String,
    status: String,
    pickup_label: String,
    dropoff_label: String,
    distance_meters: Option<i32>,
    duration_seconds: Option<i32>,
    estimated_fare_cents: i32,
    scheduled_for: Option<At>,
    requested_at: At,
    accepted_at: Option<At>,
    completed_at: Option<At>,
    cancelled_at: Option<At>,
    rider: Rider,
    driver: Option<Rider>,
}

#[derive(Serialize)]
struct Rides {
    rides: Vec<Ride>,
}

const RIDES: [&str; 6] = ["SCHEDULED", "REQUESTED", "ACCEPTED", "IN_PROGRESS", "COMPLETED", "CANCELLED"];

async fn rides(ctx: Ctx, query: crate::endpoint::Query) -> Result<Reply, Fail> {
    let mut sql = Sql::new(
        r#"select r.id, r."rideClass"::text, r.status::text, r."pickupLabel", r."dropoffLabel", r."distanceMeters",
        r."durationSeconds", r."estimatedFareCents", r."scheduledFor", r."requestedAt", r."acceptedAt",
        r."completedAt", r."cancelledAt", u.id, u.name, u.handle, u.image, u.email, d.id, d.name, d.handle, d.image
        from ride r join "user" u on u.id = r."riderId" left join "user" d on d.id = r."driverId" where true"#,
    );
    if let Some(status) = query.first("status").and_then(|asked| RIDES.into_iter().find(|status| *status == asked)) {
        let status = sql.arg(status);
        sql.push(&format!(" and r.status::text = {status}"));
    }
    if let Some(q) = query.first("q").map(js::trim).filter(|q| !q.is_empty()) {
        let q = sql.arg(format!("%{q}%"));
        sql.push(&format!(
            r#" and (r."pickupLabel" ilike {q} or r."dropoffLabel" ilike {q} or u.name ilike {q}
            or u.handle ilike {q} or d.name ilike {q})"#
        ));
    }
    sql.push(r#" order by r."requestedAt" desc, r.id limit 100"#);
    let mut rides = Vec::new();
    for row in sql.all(&ctx.db, "ride.latest").await? {
        let driver = match row.try_get::<_, Option<String>>(18)? {
            Some(id) => Some(Rider {
                id,
                name: row.try_get(19)?,
                handle: row.try_get(20)?,
                image: row.try_get(21)?,
                email: None,
            }),
            None => None,
        };
        rides.push(Ride {
            id: row.try_get(0)?,
            ride_class: row.try_get(1)?,
            status: row.try_get(2)?,
            pickup_label: row.try_get(3)?,
            dropoff_label: row.try_get(4)?,
            distance_meters: row.try_get(5)?,
            duration_seconds: row.try_get(6)?,
            estimated_fare_cents: row.try_get(7)?,
            scheduled_for: row.try_get(8)?,
            requested_at: row.try_get(9)?,
            accepted_at: row.try_get(10)?,
            completed_at: row.try_get(11)?,
            cancelled_at: row.try_get(12)?,
            rider: Rider {
                id: row.try_get(13)?,
                name: row.try_get(14)?,
                handle: row.try_get(15)?,
                image: row.try_get(16)?,
                email: row.try_get(17)?,
            },
            driver,
        });
    }
    Reply::json(&Rides { rides })
}
