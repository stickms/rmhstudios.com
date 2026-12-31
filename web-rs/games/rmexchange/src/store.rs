//! Where the screen's data comes from and what it holds: `engine/store.ts` over `engine/http-source.ts`. REST under
//! `/api/v1/exchange` and the exchange's WebSocket stream. The stream is leaner than the screen: a list channel opens
//! with the matching REST call, updates that arrive while it loads are folded in, and any `account` message reads the
//! account again. Nothing here works out what the exchange decided.

use std::collections::BTreeMap;

use kit::json::{Raw, read, write};
use kit::{Answer, Cx, Sock};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::Msg;
use crate::engine::book::{Applied, Book};
use crate::engine::tick_bars::{self, BACKFILL_PAGE, TickBars};
use crate::engine::types::*;
use crate::engine::{INDEX_SYMBOL, live::Tickers};

pub const API: &str = "/api/v1/exchange";
const STREAM: &str = "/exchange-ws/v1/stream";
const BOOK_DEPTH: usize = 12;
const TRADES_KEPT: usize = 80;
const TICKS_KEPT: usize = 1_000;
const OFFLINE_RETRY_MS: f64 = 15_000.0;
const ACCOUNT_DEBOUNCE_MS: f64 = 400.0;
const MAX_BACKOFF_MS: f64 = 15_000.0;
/// A dropped stream that is back within this long never shows as offline.
const OFFLINE_GRACE_MS: f64 = 3_000.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Loading,
    Live,
    Offline,
}

/// Which lists have had their first snapshot. Until then a list is loading, not empty.
#[derive(Clone, Copy, Debug, Default)]
pub struct Loaded {
    pub trades: bool,
    pub candles: bool,
    pub news: bool,
    pub orders: bool,
    pub fills: bool,
    pub account: bool,
}

/// What comes from the site and the stream. None of it is a press, so none is written into the page.
#[derive(Debug)]
pub enum Net {
    Markets(Answer),
    Retry,
    Heard(u32, Sock),
    Snapshot(String, u32, Answer),
    Token(u32, Answer),
    Reconnect(u32),
    Grace(u32),
    RefreshAccount,
    History(u32, Answer),
    Resubscribe,
}

struct Channel {
    generation: u32,
    /// Updates that came before the REST snapshot did.
    pending: Option<Vec<String>>,
}

/// Tick-count candles being built.
struct Building {
    n: usize,
    generation: u32,
    /// Live trades held while the history loads.
    pending: Option<Vec<Trade>>,
    history: Vec<Vec<Trade>>,
    got: usize,
}

#[derive(Default)]
pub struct Store {
    pub status: Status,
    pub markets: Vec<Market>,
    pub tickers: Tickers,
    pub symbol: String,
    pub interval: &'static str,
    pub candles: Vec<Candle>,
    /// Grows whenever the candles are another list than a moment ago grown by at most a bar.
    pub candle_set: u32,
    pub book: Option<Book>,
    pub trades: Vec<Trade>,
    /// The symbol's recent trades, oldest first, for the tick chart.
    pub ticks: Vec<Trade>,
    pub news: Vec<NewsItem>,
    pub account: Option<Account>,
    /// Grows with every account that arrives.
    pub account_rev: u32,
    pub orders: Vec<Order>,
    pub fills: Vec<Fill>,
    /// RMH20's daily bar.
    pub index: Option<Candle>,
    pub loaded: Loaded,

    channels: BTreeMap<String, Channel>,
    generation: u32,
    building: Option<Building>,
    tick_bars: TickBars,
    /// The socket's number: what an older one says is not heard.
    connection: u32,
    dialled: bool,
    open: bool,
    opened: bool,
    reconnecting: bool,
    authed: bool,
    signed_out: bool,
    backoff: f64,
    down: Option<u32>,
    account_due: bool,
    book_lost: bool,
}

#[derive(Deserialize)]
struct Envelope {
    #[serde(default)]
    r#type: Option<String>,
    #[serde(default)]
    ok: Option<bool>,
    #[serde(default)]
    ch: Option<String>,
    #[serde(default)]
    seq: Option<Ms>,
    #[serde(default)]
    data: Option<Raw>,
}

#[derive(Serialize)]
struct Op<'a> {
    op: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    channels: Option<&'a [String]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    token: Option<&'a str>,
}

#[derive(Deserialize)]
struct Token {
    token: String,
}

fn private(ch: &str) -> bool {
    matches!(ch, "orders" | "fills" | "account")
}

fn kind(ch: &str) -> &str {
    ch.split(':').next().unwrap_or_default()
}

/// A list, leaving out what is not of its shape.
fn list<T: DeserializeOwned>(text: &str) -> Vec<T> {
    read::<Vec<Raw>>(text).unwrap_or_default().iter().filter_map(|item| read(&item.0)).collect()
}

/// The REST call a list channel opens with.
fn loader(ch: &str) -> Option<String> {
    let mut parts = ch.split(':');
    let (kind, symbol, interval) = (parts.next()?, parts.next(), parts.next());
    Some(match kind {
        // Enough for the tick chart to open with a line, not just the trade list's 80.
        "trades" => format!("{API}/markets/{}/trades?limit=500", symbol?),
        "candles" => {
            let symbol = symbol?;
            let of = if symbol == INDEX_SYMBOL { "index" } else { "markets" };
            format!("{API}/{of}/{symbol}/candles?interval={}&limit=500", interval?)
        }
        "news" => format!("{API}/news?limit=50"),
        "orders" => format!("{API}/orders?status=open"),
        "fills" => format!("{API}/fills?limit=100"),
        "account" => format!("{API}/account"),
        _ => return None,
    })
}

enum Delivery {
    /// The whole list, or what is new of it.
    Snapshot,
    Update,
}

impl Store {
    pub fn new(symbol: String, interval: &'static str) -> Self {
        Self { symbol, interval, backoff: 500.0, ..Self::default() }
    }

    pub fn start(&mut self, cx: &mut Cx<Msg>) {
        cx.get(&[API, "/markets"].concat(), |a| Msg::Net(Net::Markets(a)));
    }

    pub fn market(&self, symbol: &str) -> Option<&Market> {
        self.markets.iter().find(|m| m.symbol == symbol)
    }

    pub fn select(&mut self, symbol: &str, cx: &mut Cx<Msg>) -> bool {
        if symbol == self.symbol {
            return false;
        }
        let old = std::mem::replace(&mut self.symbol, symbol.to_owned());
        self.book = None;
        if self.status != Status::Loading && !self.markets.is_empty() {
            self.unsubscribe(&[["book:", &old].concat(), ["trades:", &old].concat()], cx);
            self.subscribe_symbol(cx);
        }
        true
    }

    pub fn set_interval(&mut self, interval: &'static str, cx: &mut Cx<Msg>) -> bool {
        if interval == self.interval {
            return false;
        }
        self.drop_candles(cx);
        self.interval = interval;
        if !self.markets.is_empty() {
            self.subscribe_candles(cx);
        }
        true
    }

    fn drop_candles(&mut self, cx: &mut Cx<Msg>) {
        let gone: Vec<String> = self
            .channels
            .keys()
            .filter(|ch| kind(ch) == "candles" && ch.split(':').nth(1) != Some(INDEX_SYMBOL))
            .cloned()
            .collect();
        self.unsubscribe(&gone, cx);
    }

    fn subscribe_symbol(&mut self, cx: &mut Cx<Msg>) {
        self.book = None;
        self.trades.clear();
        self.ticks.clear();
        self.loaded.trades = false;
        self.drop_candles(cx);
        self.subscribe(&[["book:", &self.symbol].concat(), ["trades:", &self.symbol].concat()], cx);
        self.subscribe_candles(cx);
    }

    fn subscribe_candles(&mut self, cx: &mut Cx<Msg>) {
        self.building = None;
        self.tick_bars = TickBars::default();
        self.candles.clear();
        self.candle_set += 1;
        self.loaded.candles = false;
        // The tick chart draws the trades channel, which is always subscribed.
        if self.interval == "tick" {
            return;
        }
        if let Some(n) = tick_bars::per_bar(self.interval) {
            self.generation += 1;
            let generation = self.generation;
            self.building = Some(Building { n, generation, pending: Some(Vec::new()), history: Vec::new(), got: 0 });
            self.page_history(None, cx);
            return;
        }
        self.subscribe(&[["candles:", &self.symbol, ":", self.interval].concat()], cx);
    }

    fn page_history(&self, before: Option<&str>, cx: &mut Cx<Msg>) {
        let Some(building) = &self.building else { return };
        let generation = building.generation;
        let mut url = format!("{API}/markets/{}/trades?limit={BACKFILL_PAGE}", self.symbol);
        if let Some(before) = before {
            url.push_str("&before=");
            url.push_str(before);
        }
        cx.get(&url, move |a| Msg::Net(Net::History(generation, a)));
    }

    fn history(&mut self, generation: u32, answer: Answer, cx: &mut Cx<Msg>) {
        let Some(building) = self.building.as_mut().filter(|b| b.generation == generation && b.pending.is_some())
        else {
            return;
        };
        let mut failed = false;
        if answer.ok() {
            let rows: Vec<Trade> = list(&answer.text);
            let count = rows.len();
            let before = rows.last().map(|t| t.id.0.clone());
            if count > 0 {
                building.got += count;
                building.history.push(rows);
            }
            if count >= BACKFILL_PAGE && building.got < tick_bars::backfill(building.n) {
                self.page_history(before.as_deref(), cx);
                return;
            }
        } else {
            failed = true;
        }
        // No history (offline, or an error): the bars start from the live trades.
        let n = building.n;
        let mut history: Vec<Trade> = Vec::new();
        if !failed {
            history = std::mem::take(&mut building.history).into_iter().flatten().collect();
            history.reverse();
        }
        let pending = building.pending.take().unwrap_or_default();
        let mut bars = TickBars::default();
        tick_bars::fold(&mut bars, &history, n);
        tick_bars::fold(&mut bars, &pending, n);
        self.candles.clone_from(&bars.bars);
        self.tick_bars = bars;
        self.candle_set += 1;
        self.loaded.candles = true;
    }

    /// Live trades, oldest first, into the tick-count candles.
    fn feed_bars(&mut self, trades: &[Trade]) {
        let Some(building) = &mut self.building else { return };
        if let Some(pending) = &mut building.pending {
            pending.extend_from_slice(trades);
            return;
        }
        let had = self.tick_bars.bars.len();
        if tick_bars::fold(&mut self.tick_bars, trades, building.n) {
            // A trim, or more than one new bar: not an update of the newest.
            if self.tick_bars.bars.len() < had || self.tick_bars.bars.len() > had + 1 {
                self.candle_set += 1;
            }
            self.candles.clone_from(&self.tick_bars.bars);
        }
    }

    // --- The stream. ---

    fn subscribe(&mut self, channels: &[String], cx: &mut Cx<Msg>) {
        let mut fresh = Vec::new();
        for ch in channels {
            if !self.channels.contains_key(ch) {
                self.generation += 1;
                self.channels.insert(ch.clone(), Channel { generation: self.generation, pending: None });
                fresh.push(ch.clone());
            }
        }
        for ch in &fresh {
            self.snapshot(ch, cx);
        }
        self.connect(cx);
        if self.open {
            self.send(&fresh, cx);
        }
    }

    fn unsubscribe(&mut self, channels: &[String], cx: &mut Cx<Msg>) {
        let gone: Vec<String> = channels.iter().filter(|ch| self.channels.remove(*ch).is_some()).cloned().collect();
        if !gone.is_empty() && self.open {
            say(cx, &Op { op: "unsubscribe", channels: Some(&gone), token: None });
        }
    }

    fn snapshot(&mut self, ch: &str, cx: &mut Cx<Msg>) {
        let Some(url) = loader(ch) else { return };
        let Some(channel) = self.channels.get_mut(ch) else { return };
        channel.pending = Some(Vec::new());
        let (name, generation) = (ch.to_owned(), channel.generation);
        cx.get(&url, move |a| Msg::Net(Net::Snapshot(name, generation, a)));
    }

    fn connect(&mut self, cx: &mut Cx<Msg>) {
        if self.dialled || self.reconnecting {
            return;
        }
        self.connection += 1;
        self.dialled = true;
        self.open = false;
        self.opened = false;
        self.authed = false;
        let connection = self.connection;
        cx.socket(STREAM, move |what| Msg::Net(Net::Heard(connection, what)));
    }

    /// Public channels now, private ones once the stream token is accepted.
    fn send(&mut self, channels: &[String], cx: &mut Cx<Msg>) {
        if !self.open || channels.is_empty() {
            return;
        }
        let (mine, public): (Vec<String>, Vec<String>) = channels.iter().cloned().partition(|ch| private(ch));
        if !public.is_empty() {
            say(cx, &Op { op: "subscribe", channels: Some(&public), token: None });
        }
        if mine.is_empty() || self.signed_out {
            return;
        }
        if self.authed {
            say(cx, &Op { op: "subscribe", channels: Some(&mine), token: None });
            return;
        }
        let connection = self.connection;
        cx.send("POST", &[API, "/stream-token"].concat(), None::<&()>, move |a| Msg::Net(Net::Token(connection, a)));
    }

    pub fn hear(&mut self, net: Net, cx: &mut Cx<Msg>) {
        match net {
            Net::Markets(answer) => self.started(answer, cx),
            Net::Retry => self.start(cx),
            Net::History(generation, answer) => self.history(generation, answer, cx),
            Net::Snapshot(ch, generation, answer) => self.arrived(&ch, generation, answer, cx),
            Net::Token(connection, answer) => {
                if !answer.ok() {
                    self.signed_out = true;
                } else if let Some(Token { token }) = answer.found()
                    && connection == self.connection
                    && self.open
                {
                    say(cx, &Op { op: "auth", channels: None, token: Some(&token) });
                }
            }
            Net::Heard(connection, what) if connection == self.connection => match what {
                Sock::Open => {
                    self.open = true;
                    self.opened = true;
                    self.backoff = 500.0;
                    self.down = None;
                    self.status = Status::Live;
                    let all: Vec<String> = self.channels.keys().cloned().collect();
                    self.send(&all, cx);
                }
                Sock::Frames(frames) => {
                    for frame in frames {
                        self.frame(&frame, cx);
                    }
                }
                Sock::Closed => self.closed(cx),
            },
            Net::Heard(..) => {}
            Net::Reconnect(connection) => {
                if connection == self.connection {
                    self.reconnecting = false;
                    self.connect(cx);
                    // A reconnect missed updates: every list loads again.
                    let all: Vec<String> = self.channels.keys().cloned().collect();
                    for ch in all {
                        self.snapshot(&ch, cx);
                    }
                }
            }
            Net::Grace(connection) => {
                if self.down == Some(connection) {
                    self.down = None;
                    if !self.open {
                        self.status = Status::Offline;
                    }
                }
            }
            Net::RefreshAccount => {
                self.account_due = false;
                self.snapshot("account", cx);
            }
            Net::Resubscribe => {
                if self.book_lost {
                    self.book_lost = false;
                    let ch = ["book:", &self.symbol].concat();
                    self.unsubscribe(std::slice::from_ref(&ch), cx);
                    self.subscribe(&[ch], cx);
                }
            }
        }
    }

    fn started(&mut self, answer: Answer, cx: &mut Cx<Msg>) {
        let Some(markets) = answer.ok().then(|| list::<Market>(&answer.text)).filter(|_| answer.text.starts_with('['))
        else {
            self.status = Status::Offline;
            cx.later(OFFLINE_RETRY_MS, Msg::Net(Net::Retry));
            return;
        };
        self.markets = markets;
        self.status = Status::Live;
        let mut channels: Vec<String> = self.markets.iter().map(|m| ["ticker:", &m.symbol].concat()).collect();
        channels.push(["candles:", INDEX_SYMBOL, ":1d"].concat());
        channels.extend(["news", "orders", "fills", "account"].map(String::from));
        self.subscribe(&channels, cx);
        self.subscribe_symbol(cx);
    }

    fn closed(&mut self, cx: &mut Cx<Msg>) {
        self.dialled = false;
        self.open = false;
        cx.shut();
        if self.channels.is_empty() {
            return;
        }
        // Never connected: the engine is down now. A drop gets a grace period to reconnect first.
        if !self.opened {
            self.status = Status::Offline;
        } else if self.down.is_none() {
            self.down = Some(self.connection);
            cx.later(OFFLINE_GRACE_MS, Msg::Net(Net::Grace(self.connection)));
        }
        self.reconnecting = true;
        cx.later(self.backoff, Msg::Net(Net::Reconnect(self.connection)));
        self.backoff = (self.backoff * 2.0).min(MAX_BACKOFF_MS);
    }

    /// The REST snapshot of a list channel, with what came while it loaded.
    fn arrived(&mut self, ch: &str, generation: u32, answer: Answer, cx: &mut Cx<Msg>) {
        let Some(channel) = self.channels.get_mut(ch).filter(|c| c.generation == generation) else { return };
        let queued = channel.pending.take().unwrap_or_default();
        // Signed out, or the call failed: the list is empty, the public screen still works.
        let text = if answer.ok() { answer.text.as_str() } else { "" };
        match kind(ch) {
            "account" => self.got_account(read(text)),
            "candles" => {
                let mut bars: Vec<Candle> = list(text);
                bars.sort_by(|a, b| a.t.0.total_cmp(&b.t.0));
                for bar in queued.iter().filter_map(|q| read::<Candle>(q)) {
                    merge_bar(&mut bars, bar);
                }
                if ch.split(':').nth(1) == Some(INDEX_SYMBOL) {
                    self.index = bars.pop();
                } else {
                    self.candles = bars;
                    self.candle_set += 1;
                    self.loaded.candles = true;
                }
            }
            other => {
                // Newest first; what was queued and REST already had is dropped.
                let all: Vec<String> = queued
                    .into_iter()
                    .rev()
                    .chain(read::<Vec<Raw>>(text).unwrap_or_default().into_iter().map(|r| r.0))
                    .collect();
                let other = other.to_owned();
                self.take(&other, Delivery::Snapshot, &all, cx);
            }
        }
    }

    fn frame(&mut self, text: &str, cx: &mut Cx<Msg>) {
        let Some(message) = read::<Envelope>(text) else { return };
        if message.r#type.as_deref() == Some("auth") && message.ok == Some(true) {
            self.authed = true;
            let mine: Vec<String> = self.channels.keys().filter(|ch| private(ch)).cloned().collect();
            if !mine.is_empty() {
                say(cx, &Op { op: "subscribe", channels: Some(&mine), token: None });
            }
            return;
        }
        let Some(ch) = message.ch else { return };
        if !self.channels.contains_key(&ch) {
            return;
        }
        let data = message.data.map(|d| d.0).unwrap_or_default();
        let snapshot = message.r#type.as_deref() == Some("snapshot");
        let seq = message.seq.map_or(0.0, |s| s.0);
        match kind(&ch) {
            "account" => {
                if !self.account_due {
                    self.account_due = true;
                    cx.later(ACCOUNT_DEBOUNCE_MS, Msg::Net(Net::RefreshAccount));
                }
            }
            "book" => self.book_frame(snapshot, seq, &data, cx),
            "ticker" => {
                if let Some(ticker) = read::<Ticker>(&data) {
                    self.tickers.insert(ticker.symbol.clone(), ticker);
                }
            }
            name => {
                // One item a message; a candle snapshot is just the live bar.
                if let Some(pending) = self.channels.get_mut(&ch).and_then(|c| c.pending.as_mut()) {
                    pending.push(data);
                } else if name == "candles" {
                    if let Some(bar) = read::<Candle>(&data) {
                        if ch.split(':').nth(1) == Some(INDEX_SYMBOL) {
                            self.index = Some(bar);
                        } else if merge_bar_live(&mut self.candles, bar) {
                            // Older than the last: appended as the TypeScript does, which draws all anew.
                            self.candle_set += 1;
                        }
                    }
                } else {
                    let name = name.to_owned();
                    self.take(&name, Delivery::Update, &[data], cx);
                }
            }
        }
    }

    fn book_frame(&mut self, snapshot: bool, seq: f64, data: &str, cx: &mut Cx<Msg>) {
        let Some(levels) = read::<Levels>(data) else { return };
        if snapshot {
            self.book = Some(Book::new(seq, &levels));
        } else if let Some(book) = &mut self.book
            && book.apply(seq, &levels) == Applied::Gap
        {
            // Messages were lost: drop the copy and ask for a fresh snapshot.
            self.book = None;
            self.book_lost = true;
            cx.later(0.0, Msg::Net(Net::Resubscribe));
        }
    }

    pub fn book_levels(&self, bids: bool) -> Vec<Level> {
        self.book.as_ref().map(|b| b.levels(bids, BOOK_DEPTH)).unwrap_or_default()
    }

    fn got_account(&mut self, account: Option<Account>) {
        if let Some(account) = account {
            self.account = Some(account);
            self.account_rev += 1;
        }
        self.loaded.account = true;
    }

    /// A list channel's items, newest first: the whole list, or what is new of it.
    fn take(&mut self, name: &str, delivery: Delivery, raw: &[String], _: &mut Cx<Msg>) {
        let snapshot = matches!(delivery, Delivery::Snapshot);
        match name {
            "trades" => {
                let items: Vec<Trade> = unique(raw.iter().filter_map(|r| read(r)), |t: &Trade| t.id.clone());
                if snapshot {
                    self.ticks = items.iter().rev().cloned().collect();
                    keep_last(&mut self.ticks, TICKS_KEPT);
                    self.trades = items;
                    self.trades.truncate(TRADES_KEPT);
                    self.loaded.trades = true;
                    return;
                }
                let oldest_first: Vec<Trade> = items.iter().rev().cloned().collect();
                self.feed_bars(&oldest_first);
                let last = self.ticks.last().map_or(f64::NEG_INFINITY, |t| t.ts.0);
                self.ticks.extend(oldest_first.into_iter().filter(|t| t.ts.0 >= last));
                keep_last(&mut self.ticks, TICKS_KEPT);
                self.trades.splice(0..0, items);
                self.trades.truncate(TRADES_KEPT);
            }
            "news" => {
                let items: Vec<NewsItem> = unique(raw.iter().filter_map(|r| read(r)), |n: &NewsItem| n.id.clone());
                if snapshot {
                    self.news = items;
                    self.loaded.news = true;
                } else {
                    self.news.splice(0..0, items);
                    self.news.truncate(100);
                }
            }
            "orders" => {
                if snapshot {
                    let all: Vec<Order> = unique(raw.iter().filter_map(|r| read(r)), |o: &Order| o.id.clone());
                    self.orders = all.into_iter().filter(|o| o.status == OrderStatus::Open).collect();
                    self.loaded.orders = true;
                    return;
                }
                for order in raw.iter().filter_map(|r| read::<Order>(r)) {
                    let at = self.orders.iter().position(|o| o.id == order.id);
                    match (at, order.status == OrderStatus::Open) {
                        (Some(at), true) => self.orders[at] = order,
                        (Some(at), false) => drop(self.orders.remove(at)),
                        (None, true) => self.orders.push(order),
                        (None, false) => {}
                    }
                }
                let made = |o: &Order| o.created_at.map_or(0.0, |t| t.0);
                self.orders.sort_by(|a, b| made(b).total_cmp(&made(a)));
            }
            "fills" => {
                let items: Vec<Fill> = unique(raw.iter().filter_map(|r| read(r)), |f: &Fill| f.id.clone());
                if snapshot {
                    self.fills = items;
                    self.loaded.fills = true;
                } else {
                    self.fills.retain(|f| !items.iter().any(|new| new.id == f.id));
                    self.fills.splice(0..0, items);
                    self.fills.truncate(200);
                }
            }
            _ => {}
        }
    }
}

fn say(cx: &mut Cx<Msg>, op: &Op) {
    if let Some(text) = write(op) {
        cx.write(text);
    }
}

fn keep_last<T>(list: &mut Vec<T>, most: usize) {
    if list.len() > most {
        list.drain(..list.len() - most);
    }
}

/// The first of each id.
fn unique<T, K: Ord>(items: impl Iterator<Item = T>, id: impl Fn(&T) -> K) -> Vec<T> {
    let mut seen = std::collections::BTreeSet::new();
    items.filter(|item| seen.insert(id(item))).collect()
}

/// A queued bar into the snapshot: the newest is replaced, a later one appended, an older one dropped.
fn merge_bar(bars: &mut Vec<Candle>, bar: Candle) {
    match bars.last_mut() {
        Some(last) if last.t == bar.t => *last = bar,
        Some(last) if bar.t.0 <= last.t.0 => {}
        _ => bars.push(bar),
    }
}

/// A live bar. True when it was not the newest or the next one.
fn merge_bar_live(bars: &mut Vec<Candle>, bar: Candle) -> bool {
    match bars.last_mut() {
        Some(last) if last.t == bar.t => *last = bar,
        Some(last) => {
            let older = bar.t.0 < last.t.0;
            bars.push(bar);
            return older;
        }
        None => bars.push(bar),
    }
    false
}
