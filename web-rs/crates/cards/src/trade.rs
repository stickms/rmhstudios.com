//! A shared RMexcHange trade's card (`lib/og/trade-card.server.ts`): the page card, with the trade's chart as its
//! picture. It is read as nobody (`readTradeCard` with no viewer), so it exists only while a stranger may read its post.

use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use site_api::endpoint::Ctx;
use site_api::fail::Fail;
use site_api::js::At;

use crate::chrome::{LANDSCAPE, Stat};
use crate::html::{img, svg_uri};
use crate::page_card::{self, Byline, PageCard};
use crate::theme::{DANGER, INK, MUTED, SUCCESS, WELL};
use crate::{Env, Size, Undrawn};

const W: f64 = 640.0;
const H: f64 = 400.0;
const KEEP: Duration = Duration::from_secs(30 * 60);

/// `INSTRUMENTS` (features/rmexchange/engine/instruments.ts): symbol and name.
const INSTRUMENTS: &[(&str, &str)] = &[
    ("PEAR", "Pear Computer"),
    ("MHRD", "Macrohard"),
    ("ABIT", "Alphabit"),
    ("AMZM", "Amazoom"),
    ("NVY", "Envydia"),
    ("BETA", "Beta Platforms"),
    ("GSAX", "Goldman Sax"),
    ("WCGO", "Wells Cargo"),
    ("MSBY", "Morgan Standby"),
    ("BOAM", "Bank of Amerigo"),
    ("PFZL", "Pfizzle"),
    ("MDRN", "Moderno"),
    ("JNJS", "Johnson & Johnston"),
    ("XMB", "ExxonMoBillion"),
    ("SHLF", "Shellfish Oil"),
    ("KOKA", "Koka-Kola"),
    ("WALL", "Wallmart"),
    ("MCDG", "McDougal's"),
    ("TSLO", "Teslo"),
    ("CHIL", "Netchill"),
    ("RMHC", "RMHCoin"),
    ("RMEME", "RMEMEcoin"),
    ("HODL", "RMHODL"),
];

/// What the card draws of a share. Money is in cents.
pub struct Trade {
    pub id: String,
    season: i64,
    symbol: String,
    open: bool,
    entry_px: i64,
    exit_px: i64,
    entry_at: i64,
    exit_at: i64,
    pnl_bp: i32,
    /// None when the member chose to show the percentage only.
    pnl: Option<i64>,
    points: Vec<(f64, f64)>,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

/// The post's own rules, for a viewer who is nobody: not deleted, not expired, public, in no private community, free and
/// not sensitive. Anything else is no card.
const READ: &str = r#"select s.id, s.season_id, s.symbol::text, s.status::text, s.entry_px, s.exit_px,
    (extract(epoch from s.entry_at) * 1000)::bigint, (extract(epoch from s.exit_at) * 1000)::bigint,
    s.pnl_bp, s.pnl, s.show_amount, s.chart::text,
    coalesce(f."displayName", u.name), u.handle, coalesce(f."customImage", u.image)
  from exchange_trade_share s
  join rmheet p on p.id = s.post_id
  join "user" u on u.id = p."userId"
  left join user_profile f on f."userId" = u.id
  where s.id = $1 and p."deletedAt" is null and p.audience = 'PUBLIC'
    and (p."expiresAt" is null or p."expiresAt" > $2)
    and (p."communityId" is null
      or exists (select 1 from community c where c.id = p."communityId" and not c."isPrivate"))
    and coalesce(p."unlockPrice", 0) <= 0 and not p."isSensitive""#;

pub async fn read(ctx: &Ctx, id: &str) -> Result<Option<Trade>, Fail> {
    let Some(row) = ctx.db.one("og.tradeShare", READ, &[&id, &At::now()]).await? else { return Ok(None) };
    let chart: String = row.try_get(11)?;
    let points = serde_json::from_str(&chart).unwrap_or_default();
    let show: bool = row.try_get(10)?;
    let pnl: i64 = row.try_get(9)?;
    let status: String = row.try_get(3)?;
    Ok(Some(Trade {
        id: row.try_get(0)?,
        season: row.try_get(1)?,
        symbol: row.try_get(2)?,
        open: status == "open",
        entry_px: row.try_get(4)?,
        exit_px: row.try_get(5)?,
        entry_at: row.try_get(6)?,
        exit_at: row.try_get(7)?,
        pnl_bp: row.try_get(8)?,
        pnl: show.then_some(pnl),
        points,
        name: row.try_get(12)?,
        handle: row.try_get(13)?,
        image: row.try_get(14)?,
    }))
}

/// Cents as a decimal: `-5` is `-0.05`.
fn decimal(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let cents = cents.unsigned_abs();
    format!("{sign}{}.{:02}", cents / 100, cents % 100)
}

/// Basis points as a signed percentage with two places.
fn percent(bp: i64) -> String {
    let text = decimal(bp);
    if bp >= 0 { format!("+{text}") } else { text }
}

/// "45m", "3h 20m", "2d 4h".
fn held(ms: i64) -> String {
    let minutes = (ms / 60_000).max(0);
    if minutes < 60 {
        return format!("{minutes}m");
    }
    let hours = minutes / 60;
    if hours < 48 {
        return if minutes % 60 > 0 { format!("{hours}h {}m", minutes % 60) } else { format!("{hours}h") };
    }
    let days = hours / 24;
    if hours % 24 > 0 { format!("{days}d {}h", hours % 24) } else { format!("{days}d") }
}

/// The chart (`sparkGeometry`): the closes, and the entry and exit at their own price and time.
fn chart(trade: &Trade) -> String {
    const PAD: f64 = 40.0;
    let colour = if trade.pnl_bp >= 0 { SUCCESS } else { DANGER };
    let entry = (trade.entry_at as f64, trade.entry_px as f64);
    let exit = (trade.exit_at as f64, trade.exit_px as f64);
    let all = || trade.points.iter().copied().chain([entry, exit]);
    let (t0, t1) = all().fold((f64::MAX, f64::MIN), |(low, high), (t, _)| (low.min(t), high.max(t)));
    let (p0, p1) = all().fold((f64::MAX, f64::MIN), |(low, high), (_, p)| (low.min(p), high.max(p)));
    let span = |low: f64, high: f64| if high - low == 0.0 { 1.0 } else { high - low };
    let round = |n: f64| (n * 10.0 + 0.5).floor() / 10.0;
    let x = |t: f64| round(PAD + (t - t0) / span(t0, t1) * (W - 2.0 * PAD));
    let y = |p: f64| round(H - PAD - (p - p0) / span(p0, p1) * (H - 2.0 * PAD));
    let d: Vec<String> = trade
        .points
        .iter()
        .enumerate()
        .map(|(i, (t, p))| format!("{}{} {}", if i == 0 { 'M' } else { 'L' }, x(*t), y(*p)))
        .collect();
    let line = if d.is_empty() {
        String::new()
    } else {
        format!(
            "<path d=\"{}\" fill=\"none\" stroke=\"{MUTED}\" stroke-width=\"4\" stroke-linejoin=\"round\"/>",
            d.join(" ")
        )
    };
    let (ex, ey, lx, ly) = (x(entry.0), y(entry.1), x(exit.0), y(exit.1));
    format!(
        "<rect width=\"{W}\" height=\"{H}\" fill=\"{WELL}\"/>{line}<line x1=\"{ex}\" y1=\"{ey}\" x2=\"{lx}\" y2=\"{ly}\" stroke=\"{colour}\" stroke-width=\"3\" stroke-dasharray=\"10 8\"/><circle cx=\"{ex}\" cy=\"{ey}\" r=\"12\" fill=\"{INK}\"/><circle cx=\"{lx}\" cy=\"{ly}\" r=\"12\" fill=\"{colour}\"/>"
    )
}

pub async fn card(env: &Arc<Env>, trade: Trade) -> Result<Bytes, Undrawn> {
    // The snapshot never changes, so the share id is the whole identity.
    let key = format!("rmexchange-trade:{}", trade.id);
    env.kept(key.clone(), KEEP, async {
        // The page card takes a raster picture, so the chart is drawn first.
        let picture = img(&svg_uri(W, H, &chart(&trade)), W, H, "");
        let chart = env.draw(picture, Size::new(W as u32, H as u32)).await?;
        let pct = format!("{}%", percent(trade.pnl_bp.into()));
        let label = if trade.open { "unrealized" } else { "P&L" };
        let mut stats = vec![Stat { value: pct.clone(), label: label.into(), lead: true }];
        if let Some(pnl) = trade.pnl {
            let sign = if trade.pnl_bp >= 0 { "+" } else { "" };
            stats.push(Stat::new(format!("{sign}{}", decimal(pnl)), "RMHUSD"));
        }
        let held_label = if trade.open { "held so far" } else { "held" };
        stats.push(Stat::new(held(trade.exit_at - trade.entry_at), held_label));
        let name = INSTRUMENTS.iter().find(|(symbol, _)| *symbol == trade.symbol);
        let name = name.map_or(trade.symbol.as_str(), |(_, name)| name);
        let author = trade.name.clone().filter(|name| !name.is_empty());
        let handle = trade.handle.clone().filter(|handle| !handle.is_empty());
        let byline = (author.is_some() || handle.is_some()).then(|| Byline {
            name: author.unwrap_or_else(|| format!("@{}", handle.as_deref().unwrap_or(""))),
            handle: handle.clone(),
            image: trade.image.clone(),
        });
        let data = PageCard {
            key,
            eyebrow: "RMexcHange trade".into(),
            lead: format!("{name} · long"),
            title: format!("{} {pct}", trade.symbol),
            subtitle: format!(
                "Bought at {}, {} {}. Season {}. Simulated, play money.",
                decimal(trade.entry_px),
                if trade.open { "now" } else { "sold at" },
                decimal(trade.exit_px),
                trade.season
            ),
            stats,
            byline,
            art_bytes: Some(chart.to_vec()),
            path: Some(format!("/rmexchange/trade/{}", trade.id)),
            ..PageCard::default()
        };
        let html = page_card::html(env, &data).await;
        env.draw(html, Size::new(LANDSCAPE.0, LANDSCAPE.1)).await
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_and_time_are_written_as_the_site_writes_them() {
        assert_eq!(decimal(-5), "-0.05");
        assert_eq!(percent(1234), "+12.34");
        assert_eq!(percent(0), "+0.00");
        assert_eq!(held(12_000_000), "3h 20m");
        assert_eq!(held(187_200_000), "2d 4h");
    }
}
