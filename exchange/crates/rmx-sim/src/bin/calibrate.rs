//! Headless calibration run: accelerated simulated time over one season seed, then the numbers
//! the spec's calibration targets are checked against.
//!
//!   cargo run --release -p rmx-sim --features debug-params --bin calibrate -- --days 5 --seed 1
//!
//! The run starts Monday 2026-12-07 00:00 New York, so `--days 5` covers five stock sessions.
//! Reference strategies trade through real member accounts (Tier 0 fees) and see only public data
//! (book, trades, news), except that the lead-lag one is told each sector's leader.

#![allow(clippy::needless_range_loop)]

use std::collections::VecDeque;

use rmx_core::{
    AccountId, NewOrder, OrderId, OrderType, Price, Qty, Side, SymbolId, TimeInForce, Venue,
};
use rmx_sim::{Kind, Market, INSTRUMENTS};

const START_TS: i64 = 1_796_619_600_000;
const STEPS_PER_DAY: u64 = 345_600;
const MIN: u64 = 240;
const BLUE_CHIPS: [usize; 3] = [0, 1, 2]; // PEAR, MHRD, ABIT
const EDGE_CASH: i64 = 1_000_000 * 100;
const EDGE_INVENTORY_USD: f64 = 100_000.0;
/// Lead-lag maker: clip per follower, entry window and flat-by deadline (steps).
const LL_USD: f64 = 10_000.0;
const LL_ENTRY: u64 = 40;
const LL_FLAT: u64 = 120;
/// Order-flow maker: 30 s net aggressor notional that triggers it, direction (+1 fade, -1 follow).
const FLOW_USD: f64 = 150_000.0;
const FLOW_SIGN: i64 = 1;
const FLOW_ENTRY: u64 = 40;
const FLOW_FLAT: u64 = 240;
/// Volatility maker: names quoted (a member's rate budget covers a few), clip, inventory cap, and
/// the calm test (10-minute variance below this share of the day's).
/// Regime: +1 fades the last session (reversion), -1 follows it (trend).
const REGIME_SIGN: i64 = 1;
const VOL_SYMS: [usize; 4] = [0, 1, 2, 3];
const VOL_CLIP_USD: f64 = 5_000.0;
const VOL_LIMIT_USD: f64 = 15_000.0;
const VOL_RATIO: f64 = 1.0;

fn arg(name: &str, default: u64) -> u64 {
    let args: Vec<String> = std::env::args().collect();
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn is_stock(sym: usize) -> bool {
    INSTRUMENTS[sym].kind == Kind::Stock
}

fn unit(sym: usize) -> f64 {
    if is_stock(sym) {
        1.0
    } else {
        10_000.0
    }
}

fn mid(m: &Market, sym: usize) -> Option<f64> {
    match m.top(SymbolId(sym as u16)) {
        (Some((b, _)), Some((a, _))) => Some((a + b) as f64 / 2.0),
        _ => None,
    }
}

/// Quantity worth `usd` at `cents` per unit.
fn qty(usd: f64, cents: f64, sym: usize) -> Qty {
    ((usd * 100.0 / cents) * unit(sym)).floor().max(1.0) as Qty
}

#[derive(Clone, Copy, PartialEq)]
enum EdgeKind {
    StalePickoff,
    LeadLag,
    NewsDrift,
    FlowImbalance,
    Regime,
    Volatility,
}

impl EdgeKind {
    const ALL: [EdgeKind; 6] = [
        EdgeKind::StalePickoff,
        EdgeKind::LeadLag,
        EdgeKind::NewsDrift,
        EdgeKind::FlowImbalance,
        EdgeKind::Regime,
        EdgeKind::Volatility,
    ];
    fn name(self) -> &'static str {
        match self {
            EdgeKind::StalePickoff => "1 stale quotes (mid +1s..+5s after news moves >2bp with headline, take, 120s)",
            EdgeKind::LeadLag => "2 lead-lag, pegged maker (leader 2s >4bp: join followers 10s, exit pegged, take at 30s; knows hidden leader)",
            EdgeKind::NewsDrift => "3 post-news drift (headline dir at +2s, take, hold 120s)",
            EdgeKind::FlowImbalance => "4 order flow, pegged maker (30s net aggressor >$150k: join against it 10s, exit pegged, take at 60s)",
            EdgeKind::Regime => "5 regime (fade last-session move vs cross-section median, $20k/name, rebalance 10:00)",
            EdgeKind::Volatility => "6 vol, pegged maker (4 names, two-sided $5k when 10m vol < 1d vol, cap $15k)",
        }
    }
}

struct Edge {
    kind: EdgeKind,
    account: AccountId,
    start: Vec<Qty>,
    exit_at: Vec<Option<u64>>,
    cool: Vec<u64>,
    /// Per minute: (P&L before fees, after fees, stock session open).
    pnl_series: Vec<(f64, f64, bool)>,
    /// Traded a crypto at least once (annualise over every minute, not stock trading minutes).
    crypto: bool,
    /// StalePickoff: (sym, step to decide, mid at news + 1 s, headline up).
    stale_watch: Vec<(usize, u64, f64, bool)>,
    /// NewsDrift: (sym, step to decide, mid at news).
    pending_news: Vec<(usize, u64, f64, bool)>,
    /// Order-rate budget: the spec's member limit, 10 orders/s with a burst of 20.
    tokens: f64,
    /// Passive references: the resting pegged order per symbol and side (0 bid, 1 ask).
    quotes: Vec<[Option<(OrderId, Price)>; 2]>,
    /// Passive references: wanted position change from start, until `tgt_until`; flat by `flat_by`.
    tgt: Vec<Qty>,
    tgt_until: Vec<u64>,
    flat_by: Vec<u64>,
}

impl Edge {
    fn pos(&self, m: &Market, sym: usize) -> Qty {
        m.engine()
            .account(self.account)
            .unwrap()
            .position(SymbolId(sym as u16))
            .qty
    }

    fn take(&self, m: &mut Market, sym: usize, side: Side, q: Qty) {
        if q <= 0 {
            return;
        }
        let ts = m.now();
        let _ = m.submit(
            NewOrder {
                account: self.account,
                symbol: SymbolId(sym as u16),
                side,
                ty: OrderType::Market,
                qty: q,
                tif: TimeInForce::Ioc,
                post_only: false,
                client_order_id: None,
            },
            ts,
        );
    }

    fn flatten(&self, m: &mut Market, sym: usize) {
        let d = self.pos(m, sym) - self.start[sym];
        if d > 0 {
            self.take(m, sym, Side::Sell, d);
        } else if d < 0 {
            self.take(m, sym, Side::Buy, -d);
        }
    }

    fn enter(&mut self, m: &mut Market, sym: usize, up: bool, usd: f64, n: u64, hold: u64) {
        let Some(px) = mid(m, sym) else { return };
        let q = qty(usd, px, sym);
        self.take(m, sym, if up { Side::Buy } else { Side::Sell }, q);
        self.exit_at[sym] = Some(n + hold);
    }

    fn spend(&mut self, k: f64) -> bool {
        if self.tokens >= k {
            self.tokens -= k;
            true
        } else {
            false
        }
    }

    /// Keeps one post-only order for `want` at the best price other members show on that side
    /// (side 0 bid, 1 ask), or none when `want` is 0. Repegs when that price moves, so the order
    /// never sits alone as a stale best quote. Each submit or cancel spends one token.
    fn peg(&mut self, m: &mut Market, sym: usize, side: usize, want: Qty) {
        let cur = self.quotes[sym][side]
            .and_then(|(id, p)| m.engine().order(id).map(|o| (id, p, o.remaining)));
        let ts = m.now();
        if want <= 0 {
            if let Some((id, _, _)) = cur {
                if self.spend(1.0) {
                    let _ = m.cancel(self.account, id, ts);
                    self.quotes[sym][side] = None;
                }
            } else {
                self.quotes[sym][side] = None;
            }
            return;
        }
        let d = m.depth(SymbolId(sym as u16), 2);
        let lv = if side == 0 { &d.bids } else { &d.asks };
        let best = match (lv.first(), cur) {
            (Some(&(p, q)), Some((_, cp, rem))) if p == cp && q <= rem => lv.get(1).map(|x| x.0),
            (Some(&(p, _)), _) => Some(p),
            _ => None,
        };
        let Some(px) = best else { return };
        if let Some((_, p, _)) = cur {
            if p == px {
                return;
            }
        }
        if !self.spend(if cur.is_some() { 2.0 } else { 1.0 }) {
            return;
        }
        if let Some((id, _, _)) = cur {
            let _ = m.cancel(self.account, id, ts);
        }
        let r = m.submit(
            NewOrder {
                account: self.account,
                symbol: SymbolId(sym as u16),
                side: if side == 0 { Side::Buy } else { Side::Sell },
                ty: OrderType::Limit { price: px },
                qty: want,
                tif: TimeInForce::Gtc,
                post_only: true,
                client_order_id: None,
            },
            ts,
        );
        self.quotes[sym][side] = r
            .ok()
            .filter(|id| m.engine().order(*id).is_some())
            .map(|id| (id, px));
    }

    /// Passive round trip toward `tgt` (position change from start), then back to flat; after
    /// `flat_by`, whatever is left is taken out at market.
    fn work(&mut self, m: &mut Market, sym: usize, n: u64) {
        let dev = self.pos(m, sym) - self.start[sym];
        if n >= self.tgt_until[sym] {
            self.tgt[sym] = 0;
        }
        if dev == 0 && self.tgt[sym] == 0 && self.quotes[sym].iter().all(|q| q.is_none()) {
            return;
        }
        if n >= self.flat_by[sym] && dev != 0 && self.tgt[sym] == 0 {
            if self.spend(2.0) {
                let ts = m.now();
                m.cancel_all(self.account, Some(SymbolId(sym as u16)), ts);
                self.quotes[sym] = [None, None];
                self.flatten(m, sym);
            }
            return;
        }
        let need = self.tgt[sym] - dev;
        self.peg(m, sym, 0, need.max(0));
        self.peg(m, sym, 1, (-need).max(0));
    }

    /// (P&L vs holding the start inventory before fees, after fees), cents.
    fn pnl(&self, m: &Market) -> (f64, f64) {
        let a = m.engine().account(self.account).unwrap();
        let mut x = (a.cash - EDGE_CASH) as f64;
        for sym in 0..INSTRUMENTS.len() {
            let d = a.position(SymbolId(sym as u16)).qty - self.start[sym];
            x += d as f64 / unit(sym) * m.mark(SymbolId(sym as u16));
        }
        (x + m.fees_paid(self.account) as f64, x)
    }
}

/// Excess kurtosis, lag-1 autocorrelation of r and of |r|.
fn ret_stats(r: &[f64]) -> (f64, f64, f64) {
    let n = r.len() as f64;
    if r.len() < 10 {
        return (f64::NAN, f64::NAN, f64::NAN);
    }
    let mean = r.iter().sum::<f64>() / n;
    let m2 = r.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n;
    let m4 = r.iter().map(|x| (x - mean).powi(4)).sum::<f64>() / n;
    let ac = |v: &[f64]| {
        let mu = v.iter().sum::<f64>() / v.len() as f64;
        let den: f64 = v.iter().map(|x| (x - mu).powi(2)).sum();
        let num: f64 = v.windows(2).map(|w| (w[0] - mu) * (w[1] - mu)).sum();
        if den > 0.0 {
            num / den
        } else {
            f64::NAN
        }
    };
    let abs: Vec<f64> = r.iter().map(|x| x.abs()).collect();
    (m4 / (m2 * m2) - 3.0, ac(r), ac(&abs))
}

/// Event study: mean signed mid move (bp) at fixed horizons after each signal, to compare a
/// signal's strength with the spread before blaming a reference strategy.
const HZ: [u64; 7] = [4, 8, 20, 40, 120, 240, 480];
const STUDY: [&str; 7] = [
    "leader 2s >4bp -> followers",
    "leader 2s >4bp -> leader",
    "sector news -> non-leaders (from news)",
    "company news (from +2s)",
    "sector news (from +2s)",
    "30s net flow >$150k",
    "30s net flow >$50k",
];

struct Study {
    sum: Vec<[f64; 7]>,
    cnt: Vec<[u64; 7]>,
    hs: Vec<f64>,
    n: Vec<u64>,
    cool: Vec<Vec<u64>>,
    open: Vec<(usize, usize, u64, f64, f64)>,
    pending: Vec<(usize, usize, u64, f64)>,
}

impl Study {
    fn new(n_sym: usize) -> Self {
        let k = STUDY.len();
        Study {
            sum: vec![[0.0; 7]; k],
            cnt: vec![[0; 7]; k],
            hs: vec![0.0; k],
            n: vec![0; k],
            cool: vec![vec![0; n_sym]; k],
            open: Vec::new(),
            pending: Vec::new(),
        }
    }
    fn add(&mut self, m: &Market, label: usize, sym: usize, n: u64, sign: f64) {
        if n < self.cool[label][sym] {
            return;
        }
        let (Some((b, _)), Some((a, _))) = m.top(SymbolId(sym as u16)) else {
            return;
        };
        let mid = (a + b) as f64 / 2.0;
        self.cool[label][sym] = n + 20;
        self.hs[label] += (a - b) as f64 / mid / 2.0 * 1e4;
        self.n[label] += 1;
        self.open.push((label, sym, n, sign, mid));
    }
    fn step(&mut self, m: &Market, n: u64) {
        for &(label, sym, n0, sign, mid0) in &self.open {
            if let Some(h) = HZ.iter().position(|&h| n0 + h == n) {
                if let Some(px) = mid(m, sym) {
                    self.sum[label][h] += sign * (px / mid0).ln() * 1e4;
                    self.cnt[label][h] += 1;
                }
            }
        }
        self.open.retain(|o| o.2 + HZ[HZ.len() - 1] > n);
    }
    fn print(&self) {
        println!("| signal | n | half-spread bp | +1s | +2s | +5s | +10s | +30s | +60s | +120s |");
        println!("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
        for (k, name) in STUDY.iter().enumerate() {
            let cells: Vec<String> = (0..HZ.len())
                .map(|h| format!("{:.2}", self.sum[k][h] / self.cnt[k][h].max(1) as f64))
                .collect();
            println!(
                "| {name} | {} | {:.2} | {} |",
                self.n[k],
                self.hs[k] / self.n[k].max(1) as f64,
                cells.join(" | ")
            );
        }
    }
}

fn median(v: &[f64]) -> f64 {
    let mut v: Vec<f64> = v.iter().copied().filter(|x| x.is_finite()).collect();
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

fn main() {
    let days = arg("--days", 5);
    let seed = arg("--seed", 1);
    let t0 = std::time::Instant::now();
    let flow_mult: f64 = std::env::args()
        .skip_while(|a| a != "--flow")
        .nth(1)
        .and_then(|v| v.parse().ok())
        .unwrap_or(rmx_sim::DEFAULT_FLOW_MULT);
    let mut m = Market::new(seed, START_TS);
    m.set_flow_mult(flow_mult);
    let n_sym = INSTRUMENTS.len();
    let leaders = m.debug_leaders();

    let mut edges: Vec<Edge> = Vec::new();
    for (k, &kind) in EdgeKind::ALL.iter().enumerate() {
        let account = 1 + k as AccountId;
        m.engine_mut().open_account(account, EDGE_CASH, false);
        let mut start = vec![0; n_sym];
        for (sym, s) in start.iter_mut().enumerate() {
            *s = qty(EDGE_INVENTORY_USD, m.mark(SymbolId(sym as u16)), sym);
            m.engine_mut()
                .set_position(account, SymbolId(sym as u16), *s)
                .unwrap();
        }
        edges.push(Edge {
            kind,
            account,
            start,
            exit_at: vec![None; n_sym],
            cool: vec![0; n_sym],
            pnl_series: Vec::new(),
            crypto: false,
            pending_news: Vec::new(),
            stale_watch: Vec::new(),
            tokens: 20.0,
            quotes: vec![[None, None]; n_sym],
            tgt: vec![0; n_sym],
            tgt_until: vec![0; n_sym],
            flat_by: vec![0; n_sym],
        });
    }

    let mut spreads: Vec<f32> = Vec::new();
    let mut empty_run = vec![[0i64; 2]; n_sym];
    let mut empty_max = vec![[0i64; 2]; n_sym];
    let mut prev_bar: Vec<Option<f64>> = vec![None; n_sym];
    let mut rets: Vec<Vec<f64>> = vec![Vec::new(); n_sym];
    let mut mids: Vec<VecDeque<f64>> = vec![VecDeque::new(); n_sym]; // last 9 steps
    let mut min_bars: Vec<VecDeque<f64>> = vec![VecDeque::new(); n_sym]; // in-session minute marks
    let mut vol_s = vec![0.0f64; n_sym];
    let mut vol_l = vec![0.0f64; n_sym];
    let mut news_count = 0usize;
    let mut headlines = std::collections::HashSet::new();
    let mut trades = 0u64;
    // Public trade prints: per symbol, (step, signed aggressor notional USD) over the last 30 s.
    let mut flow: Vec<VecDeque<(u64, f64)>> = vec![VecDeque::new(); n_sym];
    let mut mid_prev: Vec<Option<f64>> = vec![None; n_sym];
    let mut opened_bars = vec![0u32; n_sym];
    let mut trace: Vec<(usize, u64, f64, bool, usize)> = Vec::new();
    let mut mid_rets: Vec<Vec<f64>> = vec![Vec::new(); n_sym];
    m.set_record_events(true);
    let mut study = Study::new(n_sym);

    let total = days * STEPS_PER_DAY;
    for n in 1..=total {
        m.advance(250);
        let open: Vec<bool> = (0..n_sym)
            .map(|s| m.engine().session_open(SymbolId(s as u16)))
            .collect();
        for sym in 0..n_sym {
            let (b, a) = m.top(SymbolId(sym as u16));
            if open[sym] {
                for (side, present) in [(0, b.is_some()), (1, a.is_some())] {
                    if present {
                        empty_run[sym][side] = 0;
                    } else {
                        empty_run[sym][side] += 250;
                        empty_max[sym][side] = empty_max[sym][side].max(empty_run[sym][side]);
                        if std::env::var("RMX_DEBUG").is_ok() && empty_run[sym][side] == 10_000 {
                            let fs = m.firm_stats();
                            let pos: Vec<String> = fs
                                .iter()
                                .map(|f| {
                                    format!(
                                        "{}:{:?}",
                                        f.name,
                                        f.positions.iter().find(|p| p.0 == INSTRUMENTS[sym].symbol)
                                    )
                                })
                                .collect();
                            eprintln!(
                                "empty {} side {} at step {} cash {:?} {:?}",
                                INSTRUMENTS[sym].symbol,
                                side,
                                n,
                                fs.iter().map(|f| f.cash / 100).collect::<Vec<_>>(),
                                pos
                            );
                        }
                    }
                }
                if let (Some((b, _)), Some((a, _))) = (b, a) {
                    if BLUE_CHIPS.contains(&sym) {
                        spreads.push(((a - b) as f64 / ((a + b) as f64 / 2.0) * 1e4) as f32);
                    }
                }
            } else {
                empty_run[sym] = [0, 0];
            }
            let q = &mut mids[sym];
            if q.len() == 9 {
                q.pop_front();
            }
            q.push_back(mid(&m, sym).unwrap_or(f64::NAN));
        }

        if n % MIN == 0 {
            for sym in 0..n_sym {
                if !open[sym] {
                    prev_bar[sym] = None;
                    mid_prev[sym] = None;
                    opened_bars[sym] = 0;
                    continue;
                }
                let p = m
                    .last_trade(SymbolId(sym as u16))
                    .map(|p| p as f64)
                    .unwrap_or(f64::NAN);
                opened_bars[sym] += 1;
                if opened_bars[sym] == 1 {
                    // The session's first bar: the last trade may be from the previous session.
                    continue;
                }
                if let (Some(prev), true) = (prev_bar[sym], p.is_finite()) {
                    let r = (p / prev).ln();
                    rets[sym].push(r);
                    vol_s[sym] += (r * r - vol_s[sym]) / 10.0;
                    vol_l[sym] += (r * r - vol_l[sym]) / 390.0;
                }
                if p.is_finite() {
                    prev_bar[sym] = Some(p);
                }
                if let (Some(prev), Some(mm)) = (mid_prev[sym], mid(&m, sym)) {
                    mid_rets[sym].push((mm / prev).ln());
                }
                mid_prev[sym] = mid(&m, sym);
                let bars = &mut min_bars[sym];
                if bars.len() == 390 {
                    bars.pop_front();
                }
                bars.push_back(m.mark(SymbolId(sym as u16)));
            }
            for e in &mut edges {
                let (before, after) = e.pnl(&m);
                e.pnl_series.push((before, after, open[0]));
                if (20..n_sym).any(|c| e.pos(&m, c) != e.start[c]) {
                    e.crypto = true;
                }
            }
        }

        for (_, ev) in m.drain_events() {
            if let rmx_core::Event::Trade {
                symbol,
                price,
                qty: q,
                aggressor,
                ..
            } = ev
            {
                trades += 1;
                let sym = symbol.0 as usize;
                let usd = price as f64 * q as f64 / unit(sym) / 100.0;
                flow[sym].push_back((n, if aggressor == Side::Buy { usd } else { -usd }));
            }
        }
        for f in flow.iter_mut() {
            while f.front().is_some_and(|x| x.0 + 120 < n) {
                f.pop_front();
            }
        }
        let news = m.drain_news();
        news_count += news.len();
        for item in &news {
            headlines.insert((item.ts / 86_400_000, item.headline.clone()));
        }
        study.step(&m, n);
        for &l in &leaders {
            let q = &mids[l];
            let r = (q[q.len() - 1] / q[0]).ln();
            if open[l] && r.is_finite() && r.abs() > 4e-4 {
                study.add(&m, 1, l, n, r.signum());
                for f in 0..n_sym {
                    if f != l && INSTRUMENTS[f].sector == INSTRUMENTS[l].sector {
                        study.add(&m, 0, f, n, r.signum());
                    }
                }
            }
        }
        for item in &news {
            if item.symbols.len() > 6 {
                continue;
            }
            let sign = if item.up { 1.0 } else { -1.0 };
            for s in &item.symbols {
                let sym = INSTRUMENTS.iter().position(|i| i.symbol == *s).unwrap();
                if !open[sym] {
                    continue;
                }
                if item.symbols.len() > 1 && !leaders.contains(&sym) {
                    study.add(&m, 2, sym, n, sign);
                }
                study
                    .pending
                    .push((if item.symbols.len() > 1 { 4 } else { 3 }, sym, n + 8, sign));
            }
        }
        let due: Vec<(usize, usize, u64, f64)> =
            study.pending.iter().copied().filter(|p| p.2 <= n).collect();
        study.pending.retain(|p| p.2 > n);
        for (label, sym, _, sign) in due {
            if open[sym] {
                study.add(&m, label, sym, n, sign);
            }
        }
        if n % 4 == 0 {
            for sym in 0..20 {
                if !open[sym] {
                    continue;
                }
                let net: f64 = flow[sym].iter().map(|x| x.1).sum();
                if net.abs() > 150_000.0 {
                    study.add(&m, 5, sym, n, net.signum());
                }
                if net.abs() > 50_000.0 {
                    study.add(&m, 6, sym, n, net.signum());
                }
            }
        }
        if std::env::var("RMX_DEBUG").is_ok() {
            for item in &news {
                if item.symbols.len() <= 6 {
                    for sy in &item.symbols {
                        let sym = INSTRUMENTS.iter().position(|i| i.symbol == *sy).unwrap();
                        if open[sym] {
                            trace.push((
                                sym,
                                n,
                                mid(&m, sym).unwrap_or(f64::NAN),
                                item.up,
                                item.symbols.len(),
                            ));
                        }
                    }
                }
            }
            trace.retain(|&(sym, t, px0, up, k)| {
                if [8, 40, 120, 240].contains(&(n - t)) {
                    eprintln!(
                        "{} {} k={} +{}s {:.1}bp",
                        INSTRUMENTS[sym].symbol,
                        if up { "up" } else { "dn" },
                        k,
                        (n - t) / 4,
                        (mid(&m, sym).unwrap_or(px0) / px0).ln() * 1e4
                    );
                }
                n - t < 240
            });
        }

        for e in &mut edges {
            e.tokens = (e.tokens + 2.5).min(20.0);
            for sym in 0..n_sym {
                if e.exit_at[sym].is_some_and(|t| n >= t) && open[sym] {
                    let ts = m.now();
                    m.cancel_all(e.account, Some(SymbolId(sym as u16)), ts);
                    e.flatten(&mut m, sym);
                    e.exit_at[sym] = None;
                }
            }
            match e.kind {
                EdgeKind::StalePickoff | EdgeKind::NewsDrift => {
                    let stale = e.kind == EdgeKind::StalePickoff;
                    for item in &news {
                        if item.symbols.len() > 6 || item.minor {
                            continue; // market-wide, or a minor headline (no or a small move)
                        }
                        for s in &item.symbols {
                            let sym = INSTRUMENTS.iter().position(|i| i.symbol == *s).unwrap();
                            if let Some(px) = mid(&m, sym) {
                                e.pending_news.push((
                                    sym,
                                    n + if stale { 4 } else { 8 },
                                    px,
                                    item.up,
                                ));
                            }
                        }
                    }
                    let due: Vec<(usize, u64, f64, bool)> = e
                        .pending_news
                        .iter()
                        .copied()
                        .filter(|p| p.1 <= n)
                        .collect();
                    e.pending_news.retain(|p| p.1 > n);
                    for (sym, _, _, up) in due {
                        if !open[sym] || e.exit_at[sym].is_some() {
                            continue;
                        }
                        if stale {
                            // Watch +1s..+5s: a further move with the headline means the feed's
                            // surprise is arriving and slower quotes are still behind it.
                            if let Some(px) = mid(&m, sym) {
                                e.stale_watch.push((sym, n + 16, px, up));
                            }
                        } else {
                            e.enter(&mut m, sym, up, 10_000.0, n, 480);
                        }
                    }
                }
                _ => {}
            }
            if e.kind == EdgeKind::StalePickoff {
                let due: Vec<(usize, u64, f64, bool)> =
                    e.stale_watch.iter().copied().filter(|p| p.1 <= n).collect();
                e.stale_watch.retain(|p| p.1 > n);
                for (sym, _, px1, up) in due {
                    if !open[sym] || e.exit_at[sym].is_some() {
                        continue;
                    }
                    let Some(px) = mid(&m, sym) else { continue };
                    let r = (px / px1).ln() * if up { 1.0 } else { -1.0 };
                    if r > 2e-4 {
                        e.enter(&mut m, sym, up, 10_000.0, n, 480);
                    }
                }
            }
            match e.kind {
                EdgeKind::StalePickoff | EdgeKind::NewsDrift => {}
                EdgeKind::LeadLag => {
                    for &l in &leaders {
                        if !open[l] || n < e.cool[l] {
                            continue;
                        }
                        let q = &mids[l];
                        let r = (q[q.len() - 1] / q[0]).ln();
                        if r.is_finite() && r.abs() > 4e-4 {
                            let sector = INSTRUMENTS[l].sector;
                            for f in 0..n_sym {
                                if f != l
                                    && INSTRUMENTS[f].sector == sector
                                    && open[f]
                                    && e.tgt[f] == 0
                                {
                                    let Some(px) = mid(&m, f) else { continue };
                                    let q = qty(LL_USD, px, f);
                                    e.tgt[f] = if r > 0.0 { q } else { -q };
                                    e.tgt_until[f] = n + LL_ENTRY;
                                    e.flat_by[f] = n + LL_FLAT;
                                }
                            }
                            e.cool[l] = n + 40;
                        }
                    }
                    for sym in 0..n_sym {
                        if open[sym] {
                            e.work(&mut m, sym, n);
                        }
                    }
                }
                EdgeKind::FlowImbalance => {
                    for sym in 0..n_sym {
                        if !is_stock(sym) || !open[sym] {
                            continue;
                        }
                        let net: f64 = flow[sym].iter().map(|x| x.1).sum();
                        if net.abs() > FLOW_USD && e.tgt[sym] == 0 && n >= e.cool[sym] {
                            let Some(px) = mid(&m, sym) else { continue };
                            let q = qty(10_000.0, px, sym);
                            // Fade: sell into net buying, buy into net selling.
                            e.tgt[sym] = if net > 0.0 { -q } else { q } * FLOW_SIGN;
                            e.tgt_until[sym] = n + FLOW_ENTRY;
                            e.flat_by[sym] = n + FLOW_FLAT;
                            e.cool[sym] = n + FLOW_FLAT;
                        }
                        e.work(&mut m, sym, n);
                    }
                }
                EdgeKind::Regime => {
                    if n % STEPS_PER_DAY != 10 * 60 * MIN {
                        continue;
                    }
                    // Market-neutral reversal: lean against each stock's last-session move relative
                    // to the cross-section (reverting regimes pay, trending ones cost).
                    let r: Vec<Option<f64>> = (0..n_sym)
                        .map(|sym| {
                            let bars = &min_bars[sym];
                            (is_stock(sym) && open[sym] && bars.len() >= 120)
                                .then(|| (bars[bars.len() - 1] / bars[0]).ln())
                        })
                        .collect();
                    let med = median(&r.iter().flatten().copied().collect::<Vec<f64>>());
                    for sym in 0..n_sym {
                        let Some(ri) = r[sym] else { continue };
                        let px = min_bars[sym][min_bars[sym].len() - 1];
                        let lean = qty(20_000.0, px, sym) * REGIME_SIGN;
                        let want = e.start[sym] + if ri > med { -lean } else { lean };
                        let d = want - e.pos(&m, sym);
                        if d > 0 {
                            e.take(&mut m, sym, Side::Buy, d);
                        } else {
                            e.take(&mut m, sym, Side::Sell, -d);
                        }
                    }
                }
                EdgeKind::Volatility => {
                    for &sym in &VOL_SYMS {
                        if !open[sym] || vol_l[sym] == 0.0 {
                            continue;
                        }
                        let Some(px) = mid(&m, sym) else { continue };
                        let dev = e.pos(&m, sym) - e.start[sym];
                        let clip = qty(VOL_CLIP_USD, px, sym);
                        let lim = qty(VOL_LIMIT_USD, px, sym);
                        if vol_s[sym] < VOL_RATIO * vol_l[sym] {
                            // Calm forecast: make a two-sided market at the touch, inventory-capped.
                            e.flat_by[sym] = n + 240;
                            e.peg(&mut m, sym, 0, if dev < lim { clip } else { 0 });
                            e.peg(&mut m, sym, 1, if dev > -lim { clip } else { 0 });
                        } else {
                            // Volatile: stop making; work the inventory out passively, then take.
                            e.tgt[sym] = 0;
                            e.work(&mut m, sym, n);
                        }
                    }
                }
            }
        }
    }

    let distinct = headlines.len();
    println!(
        "seed {seed}, {days} simulated days, flow x{flow_mult}, {news_count} news items ({distinct} distinct), {trades} trades, {:.0}s wall",
        t0.elapsed().as_secs_f64()
    );
    println!();
    println!("| firm | status | P&L | P&L vs hold | realised | fees | volume | share | avg spread bp | 5s markout bp |");
    println!("|---|---|---:|---:|---:|---:|---:|---:|---:|---:|");
    for f in m.firm_stats() {
        println!(
            "| {} | {:?} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0} | {:.1}% | {:.2} | {:.2} |",
            f.name,
            f.status,
            f.pnl as f64 / 100.0,
            f.pnl_vs_hold as f64 / 100.0,
            f.realised_pnl as f64 / 100.0,
            f.fees as f64 / 100.0,
            f.volume as f64 / 100.0,
            f.market_share * 100.0,
            f.avg_spread_bp,
            f.markout_5s_bp,
        );
    }
    println!();
    let sp: Vec<f64> = spreads.iter().map(|&x| x as f64).collect();
    println!(
        "median blue-chip spread in session: {:.2} bp ({} samples)",
        median(&sp),
        sp.len()
    );
    let (worst, ws, wside) = (0..n_sym)
        .flat_map(|s| [(empty_max[s][0], s, "bid"), (empty_max[s][1], s, "ask")])
        .max_by_key(|x| x.0)
        .unwrap();
    println!(
        "max empty book side in session: {:.2} s ({} {})",
        worst as f64 / 1000.0,
        INSTRUMENTS[ws].symbol,
        wside
    );
    println!();
    println!("1-minute traded-price returns (in session):");
    println!("| group | excess kurtosis | ac1(r) | ac1(abs r) |");
    println!("|---|---:|---:|---:|");
    let stats: Vec<(f64, f64, f64)> = rets.iter().map(|r| ret_stats(r)).collect();
    let col = |f: fn(&(f64, f64, f64)) -> f64| -> Vec<f64> { stats[..20].iter().map(f).collect() };
    let (k, a, b) = (col(|s| s.0), col(|s| s.1), col(|s| s.2));
    println!(
        "| stocks (median of 20) | {:.2} | {:.3} | {:.3} |",
        median(&k),
        median(&a),
        median(&b)
    );
    let fin = |v: &[f64]| {
        v.iter()
            .copied()
            .filter(|x| x.is_finite())
            .collect::<Vec<f64>>()
    };
    let worst_ac = fin(&a)
        .into_iter()
        .fold(0.0f64, |w, x| if x.abs() > w.abs() { x } else { w });
    let min_b = fin(&b).into_iter().fold(f64::INFINITY, f64::min);
    let min_k = fin(&k).into_iter().fold(f64::INFINITY, f64::min);
    println!("| stocks (worst) | {min_k:.2} | {worst_ac:.3} | {min_b:.3} |");
    for s in 20..n_sym {
        println!(
            "| {} | {:.2} | {:.3} | {:.3} |",
            INSTRUMENTS[s].symbol, stats[s].0, stats[s].1, stats[s].2
        );
    }
    let ms: Vec<(f64, f64, f64)> = mid_rets.iter().map(|r| ret_stats(r)).collect();
    let mcol = |f: fn(&(f64, f64, f64)) -> f64| -> Vec<f64> { ms[..20].iter().map(f).collect() };
    println!(
        "| stocks, mid-price (median of 20) | {:.2} | {:.3} | {:.3} |",
        median(&mcol(|s| s.0)),
        median(&mcol(|s| s.1)),
        median(&mcol(|s| s.2))
    );
    // Realised daily vol from 1-minute mid returns: stocks over a 390-minute session, coins 24 h.
    let dvol = |s: usize| {
        let r = &mid_rets[s];
        let ss = r.iter().map(|x| x * x).sum::<f64>() / r.len().max(1) as f64;
        (ss * if is_stock(s) { 390.0 } else { 1440.0 }).sqrt()
    };
    let sv: Vec<f64> = (0..20).map(dvol).collect();
    println!();
    println!(
        "realised daily vol (1-min mid): stocks median {:.4} min {:.4} max {:.4}; {}",
        median(&sv),
        sv.iter().copied().fold(f64::INFINITY, f64::min),
        sv.iter().copied().fold(0.0, f64::max),
        (20..n_sym)
            .map(|s| format!("{} {:.4}", INSTRUMENTS[s].symbol, dvol(s)))
            .collect::<Vec<_>>()
            .join(", ")
    );
    println!();
    study.print();
    println!();
    println!("| edge reference strategy | P&L before fees | fees | P&L after fees | t before fees | Sharpe after fees (ann.) |");
    println!("|---|---:|---:|---:|---:|---:|");
    let mut machine = Vec::new();
    for (k, e) in edges.iter().enumerate() {
        let (before, after) = e.pnl(&m);
        // Stock-only references: in-session minutes, 98,280 a year; any crypto: every minute.
        let (mut nb, mut sb, mut qb, mut sa, mut qa) = (0f64, 0f64, 0f64, 0f64, 0f64);
        for w in e.pnl_series.windows(2) {
            if !(e.crypto || w[1].2 && w[0].2) {
                continue;
            }
            let (db, da) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
            nb += 1.0;
            sb += db;
            qb += db * db;
            sa += da;
            qa += da * da;
        }
        let ann = if e.crypto { 525_600f64 } else { 98_280f64 };
        let sd = |s: f64, q: f64| {
            ((q / nb.max(1.0)) - (s / nb.max(1.0)).powi(2))
                .max(1e-12)
                .sqrt()
        };
        let t = sb / nb.max(1.0) / sd(sb, qb) * nb.sqrt();
        let sharpe = sa / nb.max(1.0) / sd(sa, qa) * ann.sqrt();
        println!(
            "| {} | {:.0} | {:.0} | {:.0} | {:.2} | {:.2} |",
            e.kind.name(),
            before / 100.0,
            (before - after) / 100.0,
            after / 100.0,
            t,
            sharpe
        );
        machine.push(format!(
            "EDGESTAT {} {} {} {} {} {} {} {}",
            k + 1,
            e.crypto as u8,
            nb,
            sb,
            qb,
            sa,
            qa,
            ann
        ));
    }
    println!();
    for l in machine {
        println!("{l}");
    }
}
