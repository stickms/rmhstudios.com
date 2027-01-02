//! Visitors' page speed (`readPageSpeed` in `lib/ops/page-speed.server.ts`): the 75th percentiles of each page's Web
//! Vitals, out of the counts that Node writes to `page_speed_day`. The buckets are `lib/ops/page-speed.ts`'s.

use std::collections::BTreeMap;

use http::Method;
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{At, DAY};
use crate::limit::READ;
use crate::reply::Reply;

pub fn endpoints() -> Vec<Endpoint> {
    vec![endpoint(Method::GET, "/api/admin/insights/speed", speed).for_whom(Who::Admin).limit(READ)]
}

const FIRST_EDGE: f64 = 10.0;
const STEP: f64 = 1.1;
const PERCENTILE: f64 = 0.75;

struct Asked {
    days: i64,
    device: &'static str,
}

impl Input for Asked {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let days = match given.query.one_of("days", &["1", "7", "28", "90"])? {
            Some("1") => 1,
            Some("28") => 28,
            Some("90") => 90,
            _ => 7,
        };
        let device = given.query.one_of("device", &["all", "mobile", "tablet", "desktop"])?.unwrap_or("all");
        Ok(Asked { days, device })
    }
}

#[derive(Serialize)]
struct Vital {
    p75: f64,
    budget: f64,
    slow: bool,
}

#[derive(Default, Serialize)]
struct Page {
    route: String,
    loads: i64,
    lcp: Option<Vital>,
    inp: Option<Vital>,
    cls: Option<Vital>,
    ttfb: Option<Vital>,
}

#[derive(Serialize)]
struct Speeds {
    since: Option<String>,
    pages: Vec<Page>,
}

/// The value a `share` of the way through a bucket: whole milliseconds, or thousandths for CLS.
fn bucket_value(metric: &str, bucket: i32, share: f64) -> f64 {
    let low = if bucket == 0 { 0.0 } else { FIRST_EDGE * STEP.powi(bucket - 1) };
    let high = FIRST_EDGE * STEP.powi(bucket);
    let scaled = low + (high - low) * share;
    if metric == "CLS" { (scaled / 10.0).round() / 1000.0 } else { scaled.round() }
}

async fn speed(ctx: Ctx, asked: Asked) -> Result<Reply, Fail> {
    let from = At::now().plus((1 - asked.days) * DAY);
    let sql = r#"with counted as (
            select route, metric, bucket, sum(samples) as n from page_speed_day
            where day >= $1::timestamp::date and ($2::text = 'all' or device = $2::text) group by 1, 2, 3
        ), ranked as (
            select *, sum(n) over (partition by route, metric order by bucket) as upto,
                sum(n) over (partition by route, metric) as total from counted
        )
        select distinct on (route, metric) route, metric, bucket::int, n::bigint, (upto - n)::bigint, total::bigint
        from ranked where upto >= total * 0.75 order by route, metric, bucket"#;
    let rows = ctx.db.all("pageSpeedDay.percentiles", sql, &[&from, &asked.device]).await?;
    let first = ctx.db.one("pageSpeedDay.first", "select min(day)::text from page_speed_day", &[]).await?;
    let known = &ctx.build.page_speed;
    let mut pages = BTreeMap::<String, Page>::new();
    for row in &rows {
        let (route, metric): (String, String) = (row.try_get(0)?, row.try_get(1)?);
        let (samples, below, total): (i64, i64, i64) = (row.try_get(3)?, row.try_get(4)?, row.try_get(5)?);
        let class = known.classes.get(&route).map_or("interactive", String::as_str);
        let budget = known.budgets.get(class).and_then(|budgets| budgets.get(&metric)).copied();
        let page = pages.entry(route.clone()).or_insert_with(|| Page { route, ..Page::default() });
        let share = (total as f64 * PERCENTILE - below as f64) / samples as f64;
        let p75 = bucket_value(&metric, row.try_get(2)?, share);
        let vital = budget.map(|budget| Vital { p75, budget, slow: p75 > budget });
        match metric.as_str() {
            "LCP" => page.lcp = vital,
            "INP" => page.inp = vital,
            "CLS" => page.cls = vital,
            "TTFB" => (page.ttfb, page.loads) = (vital, total),
            _ => {}
        }
    }
    let mut pages: Vec<Page> = pages.into_values().collect();
    pages.sort_by_key(|page| std::cmp::Reverse(page.loads));
    let since = first.map(|row| row.try_get::<_, Option<String>>(0)).transpose()?.flatten();
    Reply::json(&Speeds { since, pages })
}
