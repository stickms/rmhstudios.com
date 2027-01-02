//! The daily wheel as it stands (`lib/wheel/api/wheel.server.ts`). The spin stays Node's: it pays XP and
//! achievements.

use http::Method;
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, Who, endpoint};
use crate::fail::Fail;
use crate::js::At;
use crate::reply::Json;

/// `WHEEL_SEGMENTS` (`lib/wheel/wheel.ts`): reward and weight, clockwise.
const SEGMENTS: [(u32, u32); 8] = [(5, 28), (10, 24), (15, 16), (25, 12), (40, 9), (60, 6), (100, 4), (250, 1)];

pub fn endpoints() -> Vec<Endpoint> {
    vec![endpoint(Method::GET, "/api/wheel", wheel).for_whom(Who::Anybody)]
}

#[derive(Serialize)]
struct Spun {
    reward: i32,
    segment: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Wheel {
    segments: [u32; 8],
    weights: [u32; 8],
    signed_in: bool,
    can_spin: bool,
    today: Option<Spun>,
}

async fn wheel(ctx: Ctx, (): ()) -> Result<Json<Wheel>, Fail> {
    let mut wheel = Wheel {
        segments: SEGMENTS.map(|segment| segment.0),
        weights: SEGMENTS.map(|segment| segment.1),
        signed_in: false,
        can_spin: false,
        today: None,
    };
    if let Some(user) = ctx.member() {
        let day = At::now().to_string()[..10].to_owned();
        let sql = r#"select reward, segment from daily_wheel_spin where "userId" = $1 and "dateKey" = $2"#;
        let row = ctx.db.one("dailyWheelSpin.today", sql, &[&user.id, &day]).await?;
        wheel.today =
            row.map(|row| Ok::<_, Fail>(Spun { reward: row.try_get(0)?, segment: row.try_get(1)? })).transpose()?;
        wheel.signed_in = true;
        wheel.can_spin = wheel.today.is_none();
    }
    Ok(Json(wheel))
}
