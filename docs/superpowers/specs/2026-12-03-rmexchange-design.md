# RMexcHange: a simulated stock and crypto exchange

Status: approved direction, build in progress. Date: 2026-12-03.

## Intent and why

Members want a real-feeling exchange to day-trade on and to write trading bots against. RMexcHange lists 20
parody stocks of real-world giants and 3 RMH cryptos, priced in a fake dollar (RMHUSD). Prices come from a hidden,
randomly evolving "true value" per instrument, and from five competing market-making firms plus background traders
that keep a real limit order book liquid around it. Day traders use a TradingView-style screen; quant members use a
REST + WebSocket API with their existing developer API keys.

There is no real money anywhere: RMHUSD cannot be bought, sold, or converted into RMH Coins or anything else.
That is what keeps this a game (see "Anti-goals").

Success: a member opens `/rmexchange`, sees 23 live markets with real depth at any hour (crypto 24/7, stocks in
market hours), places and cancels orders, and sees positions and P&L; a member's bot trades the same markets through
`/api/v1/exchange/*` and a stream; a skilled bot can find a small, real, noisy edge, and a naive one cannot.

## Goals

1. A matching engine with price-time priority, limit and market orders, cancels, and accounts (cash, positions,
   reserved funds), in Rust.
2. A price simulator modelled on ABIDES (see "Prior art"): hidden fundamental value per instrument with market,
   sector and idiosyncratic factors, mean reversion, volatility clustering, jumps with news headlines, hidden regimes.
3. Five market-making firms with real, tracked balances and distinct viable strategies (at least three per
   instrument), plus noise, value and momentum traders, so books are deep and prices move whether or not humans trade.
4. Deliberate, weak, noisy edges (listed below) that are real but hard to find, re-randomised each season.
5. A public data and trading API (REST + WebSocket) behind the site's existing `DeveloperApiKey` scopes.
6. A TradingView-style trading screen.
7. Seasons with a leaderboard by percentage return.

## Non-goals (v1)

- Leverage on longs, options and futures. (Shorting under Reg-T-style margin was added later; see "Shorting and
  margin".)
- Pairs other than X/RMHUSD.
- Prices driven by real site activity (e.g. RMHTube uploads moving `RMHT`). The value model takes factors as inputs
  so this can be added later.
- Any blockchain.
- A Bazel target for the Rust service (Docker only in v1; `rules_rust` later).

## Anti-goals

- Any path from RMHUSD or exchange results to RMH Coins, real money, or the casino. Leaderboard and profile
  badges only.
- Exposing the true value, the hidden parameters, or the bots' internal state through any API, log line served to
  clients, or timing side channel.
- Real company names, real tickers or real logos (parody names only).

## Prior art and what we take from it

- **ABIDES** (J.P. Morgan, archived): the model of a hidden fundamental "oracle" that mean-reverts with occasional
  "megashocks", observed with noise by agents; the agent mix (zero-intelligence noise, value, momentum, market
  makers); an exchange agent with an ITCH-like event stream. We copy the design, not the code (Python, batch,
  discrete-event; we need a live 24/7 service).
- **PyMarketSim / MarketSim**: mean-reverting fundamental plus private values; confirms the same family.
- **stochastic-rs** (Rust): optional source of process samplers (Kou/Merton jumps, Hawkes). Use it only where it
  saves real code; `rand` + `rand_distr` is acceptable. All randomness must be seedable and deterministic.

## Architecture

```
browser (trading screen) ──HTTP──► web (TanStack/Nitro, TS) ──HTTP (internal)──► rmx-server (Rust, :7020)
bots (API keys) ─────────HTTP──►   /api/v1/exchange/*         │                   ├ engine thread (books, accounts)
                                    auth, scopes, rate limits   │                   ├ sim tasks (value + agents)
browser / bots ───────WS (Apache /exchange-ws/)────────────────┘──────────────────►├ market-data WS fan-out
                                                                                    └ Postgres (sqlx): journal, trades,
                                                                                      candles, accounts, seasons, news
```

- **Rust owns the exchange**: matching, accounts, simulation, bots, candles, market-data stream, persistence.
- **TypeScript owns the edge**: member auth (session or `DeveloperApiKey`), scopes, rate limits, OpenAPI/SDK,
  the UI. TS never computes balances or matches orders; it forwards to Rust with the authenticated member id.
- Internal calls carry `X-RMX-Internal: <shared secret from env RMX_INTERNAL_SECRET>` and
  `X-RMX-Account: <userId>`. rmx-server binds to the Docker network / 127.0.0.1 only.
- The WebSocket is served by Rust directly (Apache routes `/exchange-ws/` to :7020). Public channels need no auth;
  private channels need a short-lived token minted by TS (`POST /api/v1/exchange/stream-token`), an HMAC-SHA256
  over `{userId, exp}` with `RMX_INTERNAL_SECRET`, verified by Rust.
- Database tables are defined by a Prisma schema file and migration (prod applies only committed Prisma
  migrations); Rust reads and writes them with sqlx. Table names are prefixed `exchange_`.

### Repository layout

```
exchange/                      Cargo workspace (new)
  Cargo.toml
  crates/rmx-core/             pure engine: types, book, matching, accounts, fees, sessions. No IO, no async.
  crates/rmx-sim/              pure simulation: value processes, season params, news, agents. No IO.
  crates/rmx-server/           tokio + axum + sqlx: engine thread, HTTP, WS, persistence, sim runner.
  Dockerfile
prisma/schema/exchange.prisma  exchange_* tables
lib/exchange/                  TS: upstream client, contracts (zod), stream-token
app/routes/api/v1/exchange/    thin public routes (or apiRoute modules per lib/api conventions)
features/rmexchange/           manifest, catalog card, ui/ (full-screen app tier), engine/ (client store)
app/routes/rmexchange/        layout route.tsx (owns the store) + index, leaderboard, street, account, api pages;
                               /exchange is taken by gift exchanges
```

## Instruments

Prices are in RMHUSD. Stocks trade weekdays 09:30–16:00 America/New_York (no exchange holidays in v1); crypto 24/7.
Outside hours stock orders may be placed and rest (GTC) but nothing matches; the value process keeps running, so
stocks gap at the open.

| Symbol | Name | Kind | Sector |
|---|---|---|---|
| PEAR | Pear Computer | stock | tech |
| MHRD | Macrohard | stock | tech |
| ABIT | Alphabit | stock | tech |
| AMZM | Amazoom | stock | tech |
| NVY | Envydia | stock | tech |
| BETA | Beta Platforms | stock | tech |
| GSAX | Goldman Sax | stock | banks |
| WCGO | Wells Cargo | stock | banks |
| MSBY | Morgan Standby | stock | banks |
| BOAM | Bank of Amerigo | stock | banks |
| PFZL | Pfizzle | stock | pharma |
| MDRN | Moderno | stock | pharma |
| JNJS | Johnson & Johnston | stock | pharma |
| XMB | ExxonMoBillion | stock | energy |
| SHLF | Shellfish Oil | stock | energy |
| KOKA | Koka-Kola | stock | consumer |
| WALL | Wallmart | stock | consumer |
| MCDG | McDougal's | stock | consumer |
| TSLO | Teslo | stock | auto |
| CHIL | Netchill | stock | media |
| RMHC | RMHCoin | crypto | crypto |
| RMEME | RMEMEcoin | crypto | crypto |
| HODL | RMHODL | crypto | crypto |

`RMH20` is a computed, non-tradable index, equal-weighted across the 20 stocks, base 1000 at season start.

### Units (all integers, no floats in the engine)

- Price: `i64` ticks of 0.01 RMHUSD (cents). Tick size 1 for every instrument in v1.
- Quantity: `i64` in units of `10^-qty_decimals` of the instrument. Stocks `qty_decimals = 0` (whole shares);
  crypto `qty_decimals = 4`.
- Cash: `i64` cents.
- Notional = `price * qty / 10^qty_decimals`; a buyer's debit rounds up, a seller's credit rounds down.
- Fees: by asset class and by 30-day volume tier, never negative (no rebates). Fees are a sink.
  - Stocks charge per share (like US equity access fees); crypto charges a percentage of notional (like crypto
    exchanges).
  - Tier = the account's member-trade notional volume (maker + taker, all instruments, in RMHUSD) over the rolling
    last 30 days, recomputed at least hourly; carried across seasons. Bot accounts are always on Tier 3.

    | Tier | 30-day volume | Stock maker / taker (per share) | Crypto maker / taker (of notional) |
    |---|---|---|---|
    | 0 | < 1,000,000 | $0.0010 / $0.0040 | 0.05% / 0.15% |
    | 1 | ≥ 1,000,000 | $0.0005 / $0.0030 | 0.03% / 0.12% |
    | 2 | ≥ 10,000,000 | $0 / $0.0020 | 0.01% / 0.08% |
    | 3 | ≥ 50,000,000 | $0 / $0.0010 | 0% / 0.05% |

  - Rates are stored in integer micro-units (stock: 1/10,000 cent per share; crypto: 1/100 bp) and the fee of each
    fill is rounded up to a whole cent, with no minimum beyond that rounding (a non-zero fee is at least 1 cent).
  - The fee schedule is config, not code, so it can be re-tuned per season.
- Starting balance per member per season: 100,000.00 RMHUSD.

## rmx-core (engine)

Public API (the contract other crates code against; names may be refined, semantics may not):

```rust
pub type Price = i64; pub type Qty = i64; pub type Cents = i64;
pub type AccountId = u64; pub type OrderId = u64; pub type Seq = u64;
pub enum Side { Buy, Sell }
pub enum OrderType { Limit { price: Price }, Market }
pub enum TimeInForce { Gtc, Ioc, Day }
pub struct NewOrder { account: AccountId, symbol: SymbolId, side: Side, ty: OrderType, qty: Qty,
                      tif: TimeInForce, post_only: bool, client_order_id: Option<String> }
pub enum Event {            // every state change, in order, with a global Seq
    OrderAccepted{..}, OrderRejected{reason,..}, OrderCancelled{..}, Trade{ maker, taker, price, qty, aggressor, ts },
    BookDelta{ symbol, side, price, new_level_qty }, SessionChanged{..}, Balance{..} }
pub trait Venue {           // what bots and the server call
    fn submit(&mut self, o: NewOrder, now: Ts) -> Result<OrderId, Reject>;
    fn cancel(&mut self, account: AccountId, id: OrderId, now: Ts) -> Result<(), Reject>;
    fn cancel_all(&mut self, account: AccountId, symbol: Option<SymbolId>, now: Ts);
    fn top(&self, symbol: SymbolId) -> (Option<(Price, Qty)>, Option<(Price, Qty)>);
    fn depth(&self, symbol: SymbolId, levels: usize) -> Depth;
    fn drain_events(&mut self) -> Vec<(Seq, Event)>;
}
```

Rules: price-time priority; market orders sweep and never rest (IOC semantics); `post_only` rejects if it would
cross; self-trade prevention cancels the resting order (cancel-oldest); buys reserve cash at limit price (market
buys reserve against current asks plus a 5% collar and are capped at available cash); sells reserve position, and a
member's sell beyond it opens a short (see "Shorting and margin"); no negative cash ever, and no negative position
except a member's short; `Day` orders expire at session close; matching is suspended when a stock's session
is closed. Determinism: the same input sequence gives the same event sequence.

Acceptance properties (tests): cash + position value conservation across trades (only fees leave); no account ever
negative; book never crossed after any operation; FIFO at a level; property tests over random order streams;
a single-thread benchmark of at least 200k submit/cancel ops per second on one symbol (release build).

### Shorting and margin

Any member may short any stock or RMH coin; there is no locate or hard-to-borrow list. Bots (firms and background
traders) keep the spot rule, so the simulation's behaviour is unchanged: members' shorts only add sell flow.

- **Positions** are signed; a short is a negative quantity. Equity = cash + Σ qty × mark. For margin the mark is the
  risk mark below; the leaderboard and settlement still value holdings at the last trade, as before.
- **Initial margin (Reg-T style), 150%.** A sell sells the free long first and shorts the rest, atomically in one
  order. The short part needs 150% of its value: its own proceeds (100%) plus 50% from free cash. The order holds
  that 50% (`margin_reserved`) at the better of its limit and the best bid when it is placed, so a resting short
  cannot be outspent; refusals are `insufficient_margin`. As it fills, the proceeds and the 50% are locked as the
  position's collateral (`locked`; the account's total is `margin`). Free cash = cash − reserved − margin. When one
  sell's short part sells shares another open sell had reserved, that reservation and its margin move to the other
  sell, which then opens the short when it fills.
- **Covering.** A buy against a short covers first. It may spend the collateral of the shares it covers: at submit
  it borrows them (pro rata over the shares no other open buy has pledged) into its own hold, and any unspent part
  goes back to the collateral if it ends while the position is still short. Covering to flat releases everything;
  a buy larger than the short covers it and opens a long with free cash (longs stay cash-only).
- **Risk mark.** Margin is measured at a mark colluding accounts cannot set with one off-market print: the book
  mid (the last trade when the book is one-sided), clamped to ±5% of the symbol's VWAP over the last 5 minutes of
  trades (the last trade when there were none). The engine keeps the window with running sums, so it is in
  snapshots and replays exactly. Known limit: wash volume large enough to outweigh 5 minutes of real volume can
  still drag the band.
- **Maintenance, 30%.** On every engine `advance` (the server's 250 ms tick), each member account with a short is
  sampled: equity at the risk marks must be at least 30% of its shorts' value at the risk marks. An account below
  that on **2 samples in a row** is bought in: the engine cancels its open orders and buys every short back with a
  market order (`client_order_id` `buy-in`) that pays at most 5% over the risk mark, emitting `Event::BuyIn` (with
  the risk mark) first. A sample above maintenance resets the count. A short whose stock session is closed, or
  with no offer within that cap, waits for later samples. The account shows
  `marginStatus` `warning` under 1.5× maintenance, and its latest buy-in.
- **Borrow fee.** Once per trading day at the symbol's day boundary (the 16:00 stock close; crypto's midnight New
  York), every short pays `FeeSchedule::borrow_rate` of its value at the risk mark (default 0.02% a day, config), from free
  cash and then from its collateral (`Event::BorrowFee`). It is a fee: it leaves the system.
- **P&L.** Average price is signed (a short's is what it was sold at). Closing part of a holding books realized
  P&L at the average; a flip closes the old side first and opens the rest at the fill price. Unrealized =
  (last − avg) × qty for both sides.
- **Determinism and recovery.** All of this lives in the engine and is driven only by journaled inputs, so replay
  reproduces it (buy-ins and borrow fees are derived, never journaled as inputs). Shorting is a journaled engine
  switch (`Input::SetShorting`), off in a fresh or restored engine and turned on by the server after recovery, so a
  journal written before shorting existed (whose oversells were refused) replays exactly. Snapshots carry a
  `version` (2); a v1 snapshot (no version) loads with shorting off and its marks seeded from the state's last
  prices.

## rmx-sim (prices and agents)

### Hidden fundamental value

Per instrument `i`, log-value `x_i(t)` updated every 250 ms of wall time (Δt), during and outside sessions:

- **Factors**: an equity-market factor `M`, one factor per sector `S_k`, and a crypto factor `C`; each a mean-zero
  OU process. Stocks load on `M` and their sector; crypto loads on `C` (and weakly on `M`).
- **Idiosyncratic**: OU mean reversion of `x_i` toward an anchor `μ_i(t)` with speed `κ_i`, noise `σ_i(t) ε`.
- **Volatility clustering**: `σ_i(t)` follows a GARCH(1,1)-style recursion on the instrument's own shocks, bounded.
- **Jumps**: Poisson arrivals at rate `λ_i`, double-exponential (Kou) sizes; each jump emits a news item
  (template headline by sector and sign, e.g. "Pfizzle drug trial fails"). Rare sector-wide and market-wide jumps.
- **Minor news**: analyst notes, guidance, launches, rumours, exec quotes, crypto community drama (about 1.1 per stock
  per session, in session only; 1.5-5 per coin per day) and market-wide macro blurbs (about 3 per session). 60% move
  the name by an exponential with mean 0.15 of its daily idiosyncratic vol; the rest move nothing; macro blurbs never
  move. Big-jump sizes are shrunk so jump plus minor variance per day stays as drawn. About 50 headlines per weekday in
  all. Headlines fill slotted templates (products per name, analysts, execs, places) from their own random stream and
  never repeat within a UTC day; items carry a public `minor` flag (firms price a minor headline at its small expected
  move).
- **Calm breaks**: while a name's own volatility sits below its median, an unannounced jump (no headline) arrives at
  about 72 per day of calm time, exponential in size with mean 0.2 of the name's daily idiosyncratic vol, and lifts
  its volatility to its cap. Half the move lands at once, the rest follows over about 25 s (an instant-only break left
  a lone spike that pushed |r| autocorrelation below target; a minute-long tail made 1-minute returns trend). Quotes
  resting through a calm stretch can be run over without warning.
- **Regimes**: a hidden 2-state Markov chain per instrument: *trend* (anchor drifts at `±d_i` per day) and
  *revert* (no drift, higher `κ_i`). Mean regime length hours to days.
- **Lead-lag**: in each sector one hidden leader receives sector shocks immediately; the others receive them after a
  per-name delay of 2–8 s.
- **Season parameters**: every parameter above is drawn per instrument at season start from class distributions
  (blue-chip stock, growth stock, bank, pharma, energy, consumer, crypto, meme-crypto) using the season seed.
  `RMEME` draws from the most extreme class; `HODL` has low background activity and large rare jumps.

### Market-making firms

Five fictional firms (parodies of real trading firms) make markets. Each firm is ONE real exchange account
(`is_bot`, `firm_id`) with a finite balance: at season start, 25,000,000.00 RMHUSD cash plus an inventory in each
instrument it quotes worth 1,000,000.00 RMHUSD at the opening value. Firms pay fees like everyone else at Tier 3. Their
cash, positions, realised and mark-to-market P&L, volume, market share and fill markouts are tracked and persisted,
so their performance can be compared. Every instrument has at least three firms quoting it.

| Firm | Quotes | Sees | Strategy |
|---|---|---|---|
| **RMH River Trading** | all 23 | value with ~0.5 s lag + small noise | Speed: 1 level, tightest spread (1 tick to ~5 bp), small size, requotes ~every 200 ms, strong inventory skew, pulls quotes on sharp moves. Wins on spread capture and queue position. |
| **Citadull Securities** | all 23 | value with 3–5 s lag + more noise | Size: 5 levels, wide spread (~20–40 bp), deep size, requotes every 1–2 s; tracks the 5 s markout of its own fills and widens when fills turn toxic, decaying back. Wins on volume from large takers. |
| **Jade Street** | 20 stocks | lagged value of the sector leader and the RMH20 basket | Relative value: updates a follower's fair value from the sector leader's move before its own value feed catches up (it trades on the lead-lag), medium spread. Wins on smarter pricing in correlated names. |
| **Optiverse** | 3 cryptos + the 6 most volatile stocks of the season | lagged value + its own volatility forecast | Volatility: spread and size scale with a GARCH-style forecast of short-term volatility, widen around news and overnight, tighten in calm. Wins in volatile names where others get run over. |
| **Bump Trading** | all 23 | lagged value + EMA momentum | Trend lean: skews quotes in the direction of the recent trend, holds inventory with the trend longer. Wins in trending regimes, loses in reverting ones. |

Competing back: when the market is calm for a firm (its ~4-minute feed variance below its ~1-hour variance, no news
pending) and a member's order rests at the best bid or ask, the firm requotes that step one tick inside it, at three
times its usual size, but never closer to its own centre than 0.2 of its half-spread and never locking the book. A
member joining the touch therefore queues behind a firm at a tighter spread. On a sharp move RMH River Trading first
takes any member quote at the touch that the move has left more than its half-spread on the wrong side of value,
then pulls for 2 s.

Viability: with the season's drawn parameters, every firm must have positive expected P&L over a simulated week
(checked in the round-3 calibration run), while their P&L differs by regime and instrument. Each firm has risk limits:
a maximum inventory per instrument (beyond which it quotes one side only), and a daily loss limit after which it
widens to double spread and halves size until the next trading day. A firm whose equity falls below 20% of its
starting equity stops quoting until season end (members can bankrupt a firm; the other firms keep the book alive).

Public firm stats (`GET /v1/firms`, and a "Street" view in the UI): name, instruments quoted, equity, P&L for the day
and season, and season-to-date volume, market share and average spread (they reset only at a season rollover). To avoid leaking the hidden value through a firm's live inventory
or P&L, firm stats are published with a 15-minute delay (in-session) and positions are never published.

### Other background traders (accounts flagged `is_bot`, excluded from the leaderboard)

Noise traders are one aggregate "RMH Retail Flow" account whose cash and inventory are topped up daily (it loses money
on purpose; it funds the spread everyone else earns). Value and momentum traders are small accounts with finite
balances.

| Agent | Per | Sees | Behaviour |
|---|---|---|---|
| Noise | ~4–8 per instrument | public headlines | Hawkes-clustered arrivals, random side with short persistence, small market / marketable-limit orders; a U-shape over the stock session, and a burst 5–30 s after a headline (leaning its way after a jump headline). Arrivals, order sizes and firm quote sizes each scale with the square root of the name's liquidity weight and of the flow level `RMX_FLOW_MULT` (1 = the round-5 calibration, default 4, clamped 0.5–10). At 4, seed 1's traded-price \|r\| autocorrelation is 0.076, below the 0.1 target (more flow, more bid-ask bounce); its mid-price \|r\| autocorrelation is 0.109 (round-6 run) |
| Value | ~2 per instrument | value with large noise | trades when price deviates beyond a threshold; anchors price |
| Momentum | ~2 per instrument | recent returns | chases returns; creates short post-news drift |

News: market makers incorporate a jump into their estimate over a per-season τ (seconds to a minute), not instantly.
On a headline they price about 65% of the mean jump size for its scope at once; when the jump shows in their value
feed, a share drawn per jump from 40–110% of the remaining surprise goes in at once and the rest over τ (so drift
after news is real on average but noisy). Citadull Securities widens by 1.5× the unincorporated move (others 0.5×).

### Deliberate edges (all weak, all noisy, all re-drawn each season)

1. Stale Citadull Securities quotes can be picked off after a value move; Citadull widens when it is, so the edge decays as it is used.
2. Sector lead-lag: the leader moves first.
3. Post-news drift from gradual MM incorporation and momentum agents.
4. Order-flow imbalance (clustered noise flow, book imbalance) predicts the next few ticks.
5. Hidden regimes: trend vs reversion persistence.
6. Volatility is forecastable; direction mostly is not. Making a passive market when calm still earns spread, but firms
   compete back at the touch and calm stretches can end in an unannounced jump, so it pays only modestly.

Calibration targets (checked by a headless run, rounds 3 and 5, on seeds 1-5 x 5 simulated days each). Market targets, on
every seed: stock 1-minute traded-price returns have median excess kurtosis > 1 and autocorrelation of |r| at lag 1 >
0.1; the lag-1 autocorrelation of 1-minute **mid-price** returns is within ±0.1 (traded-price returns carry bid-ask
bounce, so they are reported but not targeted); median spread on blue-chip stocks within 1–10 bp during sessions; book
depth never empty on either side for more than 5 s during a session; every firm's P&L versus holding its endowment is
positive. Edge targets, pooled over the 25 days: for each edge at least one reasonable reference strategy (seeing only
public data, within the member rate limit) has mean P&L before fees > 0 with a pooled t-statistic ≥ 1.0 (*real*), and
its pooled annualised Sharpe of 1-minute P&L after fees is ≤ 8 with no single seed above 15 (*not easy*). Sharpe is
annualised per class: a stock-only strategy over in-session minutes (390 × 252 = 98,280 a year), anything trading
crypto over every minute (525,600 a year). Rationale: a member gets about a month per season, so an edge should be
findable within a season (t ≈ 2 over ~30 days needs an annualised Sharpe of roughly 5–7) but not revealed by one week.
Round 5 status (firms competing back, calm breaks): edges 1, 5 and 6 meet the bar and every market target passes on all
five seeds; edge 3 is below t 1, and the pegged-maker references for edges 2 and 4 now lose (firms step inside them
and take them on sharp moves), so those two need a different reference or retuning.

## rmx-server

- tokio + axum. One engine thread owns all books and accounts (actor over channels); HTTP handlers and sim tasks send
  commands and await replies. The sim runner drives agents on timers.
- **Persistence**: the engine's inputs are appended to `exchange_journal`, one row per engine pump (batched every
  ≤250 ms, in one transaction); trades, members' orders and fills, candles (1m, 5m, 15m, 1h, 1d), news, account
  balances and positions are written to their tables. Sub-minute candles (1s, 5s, 15s) are never written: the engine
  keeps the last 2 h, 6 h and 12 h of them in memory (about 1 MB per symbol at most) and rebuilds them from
  `exchange_trade` on start (stored trades up to the snapshot, then the journal replay on top). Bot orders and fills are not written (the journal and the trade
  tape cover them). A snapshot is written every minute. On restart the engine rebuilds from the latest snapshot plus
  the journal; the value model is replayed silently from season start to now (it is a pure function of the seed), so
  its path continues and no headline is published twice. Agents restart fresh. The firms' accounting (books, volume,
  spread samples, day start, marks) is part of the snapshot, tagged with the season seed, and the trades the journal
  replay re-runs are booked into it, so the Street's figures continue across a restart. A snapshot without it (older,
  or from the previous season) starts the books from the firms' current equity. If writes fall behind (over 1,200 queued batches, or failing for 15 s) member orders get 503
  `exchange_unavailable` and `/health` answers 503 until they catch up.
- **Retention** (hourly; every DELETE is batched at 10k rows per statement in a loop, so none holds locks for long;
  autovacuum reclaims the space, never VACUUM FULL):
  - snapshots: the newest 5;
  - journal: back to the oldest kept snapshot, plus a 2 h margin. It is internal recovery data, not history;
  - trades (the public tape): 7 days, and past that until the day's archive object is verified (`exchange_archive`,
    see "Research archive"), so no day of the tape is deleted before its copy in R2 is proven;
  - candles, and members' orders and fills: kept forever.

  Steady state, from a measured in-session run (journal 755 MB/day, trades 134 MB/day, candles 9 MB/day written):
  journal about 65-95 MB (2-3 h depending on where the hourly run falls), snapshots under 1 MB, trades about 0.9 GB
  (7 days), so about 1 GB in total, plus candles and member rows growing by roughly 10 MB/day.
- **Env**: `DATABASE_URL`, `RMX_INTERNAL_SECRET`, `RMX_PORT` (7020), `RMX_SEASON_SEED` (optional override),
  `RMX_ARCHIVE_DIR` (optional; the research archive's segment directory, see below), `RMX_FLOW_MULT` (optional;
  background flow level, default 4, clamped 0.5–10, read at start).
- `GET /health` for the Go status dashboard.

### Research archive

A permanent research dataset in the media bucket (`S3_BUCKET`, Cloudflare R2 in production): one gzip CSV per
dataset per UTC day at `exchange/<dataset>/YYYY/MM/YYYY-MM-DD.csv.gz`, each with a header row, and
`exchange/README.md` describing the columns (the text lives in `lib/exchange/archive.server.ts`). Only what the
public API and WebSocket already show: no order-by-order feed, no account data, nothing hidden. Every `ts` is epoch
milliseconds UTC and its UTC day picks the file; prices are decimal RMHUSD, quantities decimals with the instrument's
`qtyDecimals`.

| dataset | source | columns |
|---|---|---|
| `trades` | `exchange_trade` | `ts,symbol,price,qty,aggressor,trade_id` (aggressor = taker side; trade_id = engine seq) |
| `bbo` | recorder | `ts,symbol,bid,bid_qty,ask,ask_qty`, a row when the best bid/ask changed as of a 50 ms book batch (the public `book:` pacing); empty fields = empty side |
| `depth` | recorder | `ts,symbol,bid1,bid1_qty,…,bid10,bid10_qty,ask1,ask1_qty,…,ask10,ask10_qty`, every symbol once a second |
| `news` | `exchange_news` | `ts,news_id,symbols,headline` (symbols `;`-separated) |
| `firms` | `exchange_firm_stats` | `ts,firm_id,equity,pnl_day,pnl_season,volume,market_share_pct,avg_spread_bp`, the per-minute samples `/firms` serves 15 minutes late |

- **Recorder** (rmx-server, `archive.rs`): the engine thread hands bbo and depth rows to a bounded channel (16k rows)
  and never waits; a writer thread appends them to hourly gzip segments on the `exchange-archive` volume
  (`<dir>/<bbo|depth>/<day>/<HH>-<first ts>.csv.gz`, `.part` while open). If the disk stalls the channel fills and rows
  are dropped and counted (`archiveDropped` on `/health`, and a log line). A graceful stop finishes the open segments;
  after a crash the next start salvages a `.part`'s whole rows. An unusable directory turns the recorder off; it never
  stops the engine.
- **Daily upload** (the site's jobs worker, `exchange.archive`, hourly at :40 UTC): for every day that ended at least
  30 minutes ago (after the firm feed's delay) and has no `exchange_archive` row, it builds the object (Postgres pages,
  or a header gzip member followed by the day's segments byte for byte: gzip members concatenate), uploads it with a
  Content-MD5, HEADs it and compares size and ETag, and only then writes the `exchange_archive` row
  (`dataset, day, key, bytes, md5, rows`). A day with an open segment waits; a failure is retried next hour; at most 12
  objects per run, oldest first, so a backlog fills over a few runs. It runs in the jobs worker because that already
  holds the S3 client and credentials (`lib/storage/s3.server.ts`); the engine container stays without them. It needs
  rmx-server's `/v1/markets` for quantity decimals, so trades wait while the exchange is down.
- **Deletes follow verification**: rmx-server's hourly retention deletes a day's trades (past 7 days) and its local
  segment directories only once that day's row exists.
- **Size** (measured in-process, seed 7, 0 rows dropped): a 6.5 h stock session gives about 1.6 MB of trades, 7.5 MB
  of bbo and 20 MB of depth; off-session hours about 0.66 MB/h (mostly depth). About 41 MB per weekday, 16 MB per
  weekend day; local segments stay under that plus a day of backlog.

### Internal HTTP API (consumed by the TS edge; mirrors the public API one to one)

All JSON; prices and cash are returned as decimal strings ("123.45") and quantities as decimal strings with the
instrument's `qtyDecimals`.

| Method & path | Purpose |
|---|---|
| `GET /v1/markets` | `[{symbol, name, kind, sector, tickSize, qtyDecimals, status: open\|closed, nextChange}]` |
| `GET /v1/markets/{sym}/ticker` | `{symbol, last, bid, ask, bidSize, askSize, sessionOpen, high, low, volume, change, changePct, ts}` |
| `GET /v1/markets/{sym}/book?depth=20` | `{seq, ts, bids: [[px, qty]], asks: [[px, qty]]}` |
| `GET /v1/markets/{sym}/trades?limit=100&before=<id>` | `[{id, px, qty, aggressor: buy\|sell, ts}]` |
| `GET /v1/markets/{sym}/candles?interval=1s\|5s\|15s\|1m\|5m\|15m\|1h\|1d&from&to&limit` | `[{t, o, h, l, c, v}]`; 1s/5s/15s reach back 2 h/6 h/12 h only |
| `GET /v1/index/RMH20/candles?...` | same shape |
| `GET /v1/news?symbol&limit&before` | `[{id, ts, symbols, headline}]` |
| `GET /v1/account` | `{cash, reserved, equity, marginUsed, available, shortValue, maintenance, marginStatus, realizedPnl, borrowFees, borrowRatePct, lastBuyIn, positions: [{symbol, qty, side, avgPx, last, unrealizedPnl, realizedPnl, locked, buyInPx}], season, feeTier, volume30d, nextTierAt}` (opens the account on first call; a short's `qty` is negative) |
| `POST /v1/orders` | body `{symbol, side, type: limit\|market, qty, price?, tif: gtc\|ioc\|day, postOnly?, clientOrderId?}` → order |
| `GET /v1/orders?status=open\|all&symbol&limit` | orders |
| `DELETE /v1/orders/{id}` · `DELETE /v1/orders?symbol=` | cancel one / all |
| `GET /v1/fills?symbol&limit&before` | `[{id, orderId, symbol, side, px, qty, fee, liquidity: maker\|taker, ts}]` |
| `GET /v1/leaderboard?season` | `[{rank, userId, returnPct, equity}]` (TS joins display names) |
| `GET /v1/seasons/current` | `{id, startsAt, endsAt}` |

Errors: `{error: {code, message}}` with codes `insufficient_funds`, `insufficient_margin`, `insufficient_position`, `market_closed` (market
orders only), `post_only_would_cross`, `unknown_symbol`, `invalid_qty`, `invalid_price`, `not_found`, `rate_limited`.

### WebSocket `/exchange-ws/v1/stream`

Client sends `{"op":"subscribe","channels":[...]}` / `unsubscribe`; optional `{"op":"auth","token":...}`.
Channels: `ticker:<SYM>`, `book:<SYM>` (snapshot then deltas with `seq`; a gap means resubscribe), `trades:<SYM>`,
`candles:<SYM>:<interval>`, `news`, and private `orders`, `fills`, `account`. Server messages:
`{"ch": "...", "type": "snapshot"|"update", "seq": n, "data": ...}`. Per-connection send buffer is bounded; slow
consumers are dropped with a close reason.

Feed pacing: trades, private `orders`/`fills`/`account` and `news` are sent immediately; `book` deltas are conflated
into 50 ms batches (merged, never dropped; `seq` stays gap-free); `ticker` and the live candle (every interval,
1s to 1d) at most every 250 ms per channel.

Latency: the market-making firms run in-process with no simulated latency (owner decision, like colocated firms).

**Colocation (Pro tier and above, plan id `starter`+):** a stream token carries `colo: true` only when the member's
entitled tier is `starter` or higher (the same bar as `hasApiAccess`; TS decides at mint time, token payload
`{userId, exp, colo}`). A colocated connection may send orders straight to the engine over the socket, skipping the
web tier: `{"op":"order","id":n,"data":<POST /v1/orders body>}`, `{"op":"cancel","id":n,"data":{"orderId"}}`,
`{"op":"cancel_all","id":n,"data":{"symbol"?}}`, answered with `{"op":"ack"|"reject","id":n,"data":...}`. Same
validation, fees and rate limits as REST; without the claim → `reject` `colo_not_entitled`. This removes the web
tier's hop, not the member's own network distance; hosted member bots (true parity with firms) are parked.

## TypeScript edge

- Public routes `/api/v1/exchange/<same paths>` follow the existing v1 conventions (`lib/api/registry.ts`, OpenAPI,
  SDK, idempotency keys on `POST /orders`). Auth: the site session (for the UI) or a `DeveloperApiKey` with scopes
  `read:market` (market data; also allowed unauthenticated at a low rate limit), `read:account`, `trade:orders`.
  Register the new scopes wherever existing scopes are declared.
- Rate limits: market data 20 req/s per key; orders 10/s per key, burst 20.
- `POST /api/v1/exchange/stream-token` → `{token, exp}` (5 min).
- The edge calls rmx-server with `RMX_URL` (default `http://exchange:7020`) and the internal headers above. When
  rmx-server is down, routes answer 503 `{error:{code:"exchange_unavailable"}}`.
- Prisma: `prisma/schema/exchange.prisma` + one migration for `exchange_season`, `exchange_account`
  (`userId` nullable for bots, `isBot`, `seasonId`, `cash`, `reserved`), `exchange_position`, `exchange_order`,
  `exchange_fill`, `exchange_trade`, `exchange_candle` (`symbol`, `interval`, `t`, OHLCV; unique on the three
  keys), `exchange_news`, `exchange_journal` (`seq` bigint PK, `ts`, `event` jsonb), `exchange_snapshot`. BIGINT for
  every money and quantity column.

## UI: the trading screen

A full-screen app (`features/rmexchange`, `delivery` like other full-screen apps, `features/<id>/ui` tier), route
`/rmexchange`, Steel tokens (flat, hairline rules, one typeface, `--site-*` colours; success/danger tokens for up/down
and buy/sell). The chart uses TradingView's open-source **lightweight-charts** (Apache-2.0; keep its required
attribution).

Desktop (≥1280px):

```
┌────────────────────────────────────────────────────────────────────────────────────────────┐
│ RMexcHange   [PEAR ▾ search]  182.44  +1.27%   H 183.10 L 179.80 Vol 1.2M   ● Open 2:14:07 │ Equity 104,220.18 │
├───────────────┬────────────────────────────────────────────────┬───────────────────────────┤
│ Watchlist     │  Tick 1s 5s 15s 1m 5m 15m 1h 1D  SMA EMA VWAP  │ Order book    Trades      │
│ RMH20 1,042 ▲ │                                                │  182.48   1,200           │
│ ── Tech       │                                                │  182.46     300           │
│ PEAR  182.44  │            candlestick chart + volume          │  182.45      80  ← asks   │
│ MHRD  411.02  │                                                │ ─ 182.44 spread 1 ─       │
│ …             │                                                │  182.44     150  ← bids   │
│ ── Banks      │                                                │  182.42   2,400           │
│ … ── Crypto   ├────────────────────────────────────────────────┤───────────────────────────┤
│ RMHC  3.2104  │ Positions | Open orders | Fills | News         │ [Buy] [Sell]              │
│               │ PEAR  50  avg 180.10  P&L +117.00  [Close]     │ Limit ▾  Qty [   ] Px [  ]│
│               │                                                │ GTC ▾  ☐ Post-only        │
│               │                                                │ [ Buy 50 PEAR @ 182.44 ]  │
└───────────────┴────────────────────────────────────────────────┴───────────────────────────┘
```

- Click a book level to load its price into the ticket. Hotkeys: `B` / `S` focus buy/sell, `Enter` submit,
  `Esc` cancel all open orders in this symbol (with an undo-free confirm toggle in settings).
- Phone: symbol header, chart, then a tab bar (Book · Ticket · Positions · News); the ticket is a bottom sheet.
- Other pages, each its own route under one layout that keeps the store and stream alive across them:
  `/rmexchange/leaderboard` (season, rank, return %; virtualized), `/rmexchange/street` (the firms),
  `/rmexchange/account` (balance, season, reset rules; noindex), `/rmexchange/api` (link to developer keys, scopes,
  OpenAPI, a WebSocket quick-start; readable while the exchange is offline).
- Live data arrives over the WebSocket; the chart and book update only on data (no idle animation). The client
  delivers the stream once per frame (`engine/frame-batch.ts`), so a tick's messages are one React commit.
- i18n: one namespace `rmexchange`, literal `t()` keys per repo rules.

## Seasons

Monthly. At season end: final equity ranks the leaderboard (members with any trade only), badges for the top 10,
then all member accounts reset to 100,000 RMHUSD and every hidden parameter is redrawn from a new seed.

## Build plan

Each item is one worker on its own branch off `rmexchange`, in its own git worktree under
`/Users/kaikaidu/Documents/GitHub/rmhstudios-worktrees/<branch>`. The conductor merges finished branches into
`rmexchange`.

Round 1 (parallel, independent):
- **R1-core**: `exchange/` workspace + `rmx-core` per the contract and acceptance properties above.
- **R1-sim-value**: `rmx-sim` value model, season parameters, news generator, per-instrument class config for all 23
  instruments, stylized-fact tests on generated value series. No dependency on rmx-core.
- **R1-edge**: Prisma schema + migration, TS upstream client, public `/api/v1/exchange/*` routes, scopes, stream
  token, OpenAPI entries, tests against a mocked upstream.
- **R1-ui**: the trading screen against a mock data adapter implementing the API and stream shapes above.

Round 2 (needs round 1): **R2-agents** (agents in `rmx-sim` against `Venue`), **R2-server** (`rmx-server`: engine
thread, HTTP, WS, persistence, sim runner).

Round 3: **R3-integrate** (merge, Docker service in `docker-compose.yml`, Apache route, wire UI to the real API,
calibration run against the targets above, tune), then review and a PR.

Build hygiene for every worker (the host is short on memory and disk): `CARGO_TARGET_DIR` shared at
`~/.cache/rmexchange-target`, `CARGO_BUILD_JOBS=2`; no full test suites (targeted vitest files only); never use
`/tmp` for builds (it is nearly full).

## Left to the builders

Internal module structure, crate choices (axum/sqlx/tokio versions, `rand_distr` vs `stochastic-rs`), exact numeric
parameter distributions within the stated ranges, headline templates, UI component breakdown within the Steel rules.
