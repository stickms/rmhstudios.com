//! The app: what is pressed and what comes of it. Every write to the exchange starts here, and each is held while it is
//! on its way, so that a second press sends nothing.

use std::collections::{BTreeMap, BTreeSet};

use kit::json::{Raw, read, write};
use kit::{Answer, Cx, Game, Html, Key, Pointer, Pointing, Start, use_t};
use serde::{Deserialize, Serialize};

use crate::chart::{Chart, DRAWINGS_PREFIX, INDICATORS_KEY, Prefs, Tool, clamp_period};
use crate::engine::decimal::number;
use crate::engine::drawings::{self, TEXT_MAX};
use crate::engine::margin::Funds;
use crate::engine::share::Card;
use crate::engine::ticket::{Around, Form, Ticket};
use crate::engine::types::*;
use crate::engine::{INDEX_SYMBOL, INTERVALS, instrument, live};
use crate::store::{API, Net, Status, Store};
use crate::ui;

const INTERVAL_KEY: &str = "rmexchange.chartInterval";
const ESC_KEY: &str = "rmexchange.escConfirm";
const DAY_MS: f64 = 86_400_000.0;
/// `MAX_RMHARK_LENGTH`.
pub const CAPTION_MAX: usize = 280;
const TOAST_MS: f64 = 4_000.0;
/// A closed position is held until the account is read again, and no longer than this.
const CLOSE_HOLD_MS: f64 = 8_000.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Page {
    #[default]
    Trade,
    Leaderboard,
    Street,
    Account,
    Api,
}

impl Page {
    pub const ALL: [Page; 5] = [Page::Trade, Page::Leaderboard, Page::Street, Page::Account, Page::Api];

    pub fn path(self) -> &'static str {
        match self {
            Page::Trade => "/rmexchange",
            Page::Leaderboard => "/rmexchange/leaderboard",
            Page::Street => "/rmexchange/street",
            Page::Account => "/rmexchange/account",
            Page::Api => "/rmexchange/api",
        }
    }

    /// The document's title, as the React route's `head` has it.
    pub fn title(self) -> &'static str {
        match self {
            Page::Trade => "RMexcHange | RMH Studios",
            Page::Leaderboard => "RMexcHange Leaderboard | RMH Studios",
            Page::Street => "RMexcHange Street | RMH Studios",
            Page::Account => "RMexcHange Account | RMH Studios",
            Page::Api => "RMexcHange API | RMH Studios",
        }
    }

    pub fn of(path: &str) -> Self {
        let path = path.trim_end_matches('/');
        Self::ALL.into_iter().find(|p| path.ends_with(p.path())).unwrap_or(Page::Trade)
    }
}

/// The trade a member would share: the position in a symbol, or the sell that closed a round trip.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeRef {
    pub symbol: String,
    pub order: Option<String>,
}

impl TradeRef {
    fn kind(&self) -> &'static str {
        if self.order.is_some() { "closed" } else { "open" }
    }
}

#[derive(Clone, Debug)]
pub enum Phase {
    Loading,
    /// The status of what failed.
    Error(u16),
    Ready(Box<Card>),
    Posting(Box<Card>),
    Posted(Box<Card>, String),
}

pub struct Share {
    pub target: TradeRef,
    pub generation: u32,
    pub phase: Phase,
    pub caption: String,
    pub show_amount: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Plain,
    Success,
    Error,
}

pub struct Toast {
    pub id: u32,
    pub tone: Tone,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Menu {
    Draw,
    Indicators,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Nav(Page),
    Symbol(String),
    Interval(String),
    Side(Side),
    Kind(String),
    Tif(String),
    PostOnly,
    Qty(String),
    Price(String),
    /// A level of the book, into the ticket.
    Level(String),
    Submit,
    Close(String),
    Cancel(String),
    Bottom(u8),
    Phone(u8),
    Sheet(Option<Side>),
    SheetClose,
    ConfirmYes,
    ConfirmNo,
    EscConfirm,
    Tool(Tool),
    Magnet,
    DeleteDrawing,
    ClearDrawings,
    Note(String),
    Menu(Option<Menu>),
    Indicator(String),
    Period(String, String),
    Share(TradeRef),
    ShareClose,
    Caption(String),
    ShowAmount,
    Post,
    CopyLink(String),
    /// Whether the clipboard took it.
    Copied(bool),
    Key(String),
    /// Nothing: a press that only stays inside a dialog.
    Nothing,

    #[serde(skip)]
    Net(Net),
    #[serde(skip)]
    Pointer(Pointer),
    #[serde(skip)]
    Tick,
    #[serde(skip)]
    Width(f64),
    #[serde(skip)]
    Moved(Page),
    #[serde(skip)]
    Placed(NewOrder, Answer),
    #[serde(skip)]
    ClosedPosition(String, Answer),
    #[serde(skip)]
    Unhold(String, u32),
    #[serde(skip)]
    Cancelled(String, Answer),
    #[serde(skip)]
    CancelledAll(Answer),
    #[serde(skip)]
    Leaders(Answer),
    #[serde(skip)]
    Season(Answer),
    #[serde(skip)]
    Firms(Answer),
    #[serde(skip)]
    Preview(u32, Answer),
    #[serde(skip)]
    Posted(u32, TradeRef, Answer),
    #[serde(skip)]
    PostCard(u32, String, Box<Card>, Answer),
    #[serde(skip)]
    Untoast(u32),
}

pub struct App {
    pub store: Store,
    pub page: Page,
    pub wide: bool,
    /// `Date.now()` of the last message.
    pub now: f64,
    pub form: Form,
    /// An order from the ticket is on its way.
    pub placing: bool,
    /// Positions being closed. None while the order is on its way; then the account's revision when it was answered and
    /// the hold's number, until a newer account is read.
    pub closing: BTreeMap<String, Option<(u32, u32)>>,
    pub cancelling: BTreeSet<String>,
    pub cancelling_all: bool,
    pub toasts: Vec<Toast>,
    /// The symbol and count the Esc question is about.
    pub confirm: Option<(String, usize)>,
    pub esc_confirm: bool,
    pub sheet: bool,
    pub bottom: u8,
    pub phone: u8,
    pub chart: Chart,
    pub menu: Option<Menu>,
    pub leaders: Option<Vec<Leader>>,
    pub season: Option<Season>,
    pub firms: Option<Vec<Firm>>,
    pub share: Option<Share>,
    /// Trades whose post is on its way.
    pub posting: Vec<TradeRef>,
    serial: u32,
    /// A test's storage of drawings, by symbol; the browser reads its own.
    #[cfg(not(target_arch = "wasm32"))]
    pub kept: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct ErrorBody {
    error: Option<ErrorOf>,
}
#[derive(Deserialize)]
struct ErrorOf {
    #[serde(default)]
    code: Option<String>,
}

/// What `call` of `engine/http-source.ts` throws: the code the edge says, else what the status means.
fn failure(answer: &Answer) -> String {
    if answer.status == 0 {
        return "exchange_unavailable".into();
    }
    let code = read::<ErrorBody>(&answer.text).and_then(|b| b.error?.code);
    code.unwrap_or_else(|| if answer.status >= 500 { "exchange_unavailable" } else { "not_found" }.into())
}

pub fn error_message(code: &str) -> &'static str {
    let t = use_t("rmexchange");
    match code {
        "insufficient_funds" => t.s("error.insufficientFunds", "Not enough cash for this order."),
        "insufficient_position" => t.s("error.insufficientPosition", "Not enough of this holding free to sell."),
        "insufficient_margin" => t.s(
            "error.insufficientMargin",
            "Not enough free cash for the short: it needs 50% of its value on top of the proceeds.",
        ),
        "market_closed" => {
            t.s("error.marketClosed", "The market is closed. Place a limit order to rest until the open.")
        }
        "post_only_would_cross" => t.s("error.postOnly", "Post-only would cross the book, so it was rejected."),
        "unknown_symbol" => t.s("error.unknownSymbol", "Unknown symbol."),
        "invalid_qty" => t.s("error.invalidQty", "That quantity is not valid for this instrument."),
        "invalid_price" => t.s("error.invalidPrice", "That price is not on the tick."),
        "not_found" => t.s("error.notFound", "That order is no longer open."),
        "rate_limited" => t.s("error.rateLimited", "Too many requests. Wait a moment."),
        _ => t.s("error.unavailable", "The exchange is unavailable. Try again shortly."),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TradeBody<'a> {
    kind: &'a str,
    symbol: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    order_id: Option<&'a str>,
    show_amount: bool,
}

#[derive(Serialize)]
struct PostBody<'a> {
    content: &'a str,
    trade: TradeBody<'a>,
}

#[derive(Deserialize)]
struct PostId {
    id: Id,
}

#[derive(Deserialize)]
struct Cancelled {
    cancelled: u32,
}

impl App {
    /// The ticket with the account at live prices, which the short's preview needs.
    pub fn with_ticket<R>(&self, then: impl FnOnce(&Ticket) -> R) -> R {
        let store = &self.store;
        let account = store.account.as_ref();
        let equity = account.map(|a| live::live_equity(a, &store.tickers));
        let shorts = account.and_then(|a| live::live_short_value(a, &store.tickers));
        let ticker = store.tickers.get(&store.symbol);
        let held =
            account.and_then(|a| a.positions.iter().find(|p| p.symbol == store.symbol)).map_or("0", |p| p.qty.as_str());
        let funds = account.zip(equity.as_deref()).map(|(a, equity)| Funds {
            equity,
            short_value: shorts.as_deref().or(a.short_value.as_deref()),
            available: a.available.as_deref(),
            cash: &a.cash,
            reserved: &a.reserved,
        });
        let around = Around {
            symbol: &store.symbol,
            market: store.market(&store.symbol),
            bid: ticker.and_then(|t| t.bid.as_deref()),
            ask: ticker.and_then(|t| t.ask.as_deref()),
            tier: account.map_or(0, |a| a.fee_tier),
            funds,
            held,
        };
        then(&Ticket::of(&self.form, around))
    }

    pub fn offline(&self) -> bool {
        self.store.status == Status::Offline && self.page != Page::Api
    }

    pub fn open_count(&self) -> usize {
        self.store.orders.iter().filter(|o| o.symbol == self.store.symbol).count()
    }

    /// The ticket is on the screen.
    fn ticket_shown(&self) -> bool {
        self.page == Page::Trade && !self.offline() && (self.wide || self.sheet)
    }

    fn modal(&self) -> bool {
        self.confirm.is_some() || self.share.is_some() || (self.sheet && !self.wide && self.page == Page::Trade)
    }

    pub fn recent_buy_in(&self) -> Option<&BuyInNotice> {
        self.store.account.as_ref()?.last_buy_in.as_ref().filter(|b| self.now - b.ts.0 < DAY_MS)
    }

    fn toast(&mut self, tone: Tone, text: String, cx: &mut Cx<Msg>) {
        self.serial += 1;
        self.toasts.push(Toast { id: self.serial, tone, text });
        if self.toasts.len() > 3 {
            self.toasts.remove(0);
        }
        cx.later(TOAST_MS, Msg::Untoast(self.serial));
    }

    fn fail(&mut self, answer: &Answer, cx: &mut Cx<Msg>) {
        let text = error_message(&failure(answer)).to_owned();
        self.toast(Tone::Error, text, cx);
    }

    fn order(&mut self, order: &NewOrder, cx: &mut Cx<Msg>, then: impl FnOnce(Answer) -> Msg + 'static) {
        cx.send_once("POST", &[API, "/orders"].concat(), write(order), Vec::new(), then);
    }

    fn submit(&mut self, cx: &mut Cx<Msg>) {
        if self.placing || !self.ticket_shown() {
            return;
        }
        let form = self.form.clone();
        let Some(order) = self.with_ticket(|t| t.order(&form)) else { return };
        self.placing = true;
        let sent = order.clone();
        self.order(&order, cx, move |a| Msg::Placed(sent, a));
    }

    fn placed(&mut self, sent: &NewOrder, answer: &Answer, cx: &mut Cx<Msg>) {
        self.placing = false;
        let order = if answer.status != 204 { answer.clone().found::<Order>() } else { None };
        let Some(order) = order else {
            // An answer that is no order says nothing of what happened.
            if answer.ok() {
                self.toast(Tone::Error, error_message("exchange_unavailable").to_owned(), cx);
            } else {
                self.fail(answer, cx);
            }
            return;
        };
        let t = use_t("rmexchange");
        let text = match order.status {
            OrderStatus::Filled => {
                let side = match sent.side {
                    Side::Buy => t.s("ticket.buy", "Buy"),
                    Side::Sell => t.s("ticket.sell", "Sell"),
                };
                t.with(
                    "ticket.filled",
                    "Filled: {{side}} {{qty}} {{symbol}}",
                    &[("side", &side), ("qty", &sent.qty), ("symbol", &sent.symbol)],
                )
                .into_owned()
            }
            OrderStatus::Open => t.s("ticket.placed", "Order placed").to_owned(),
            _ => t.s("ticket.notFilled", "Nothing filled; the order was cancelled").to_owned(),
        };
        self.toast(Tone::Success, text, cx);
        self.sheet = false;
    }

    /// Close sells a long, Cover buys a short back: at market while the session is open, else a limit at the last.
    fn close(&mut self, symbol: &str, cx: &mut Cx<Msg>) {
        if self.closing.contains_key(symbol) {
            return;
        }
        let Some(p) = self.store.account.as_ref().and_then(|a| a.positions.iter().find(|p| p.symbol == symbol)) else {
            return;
        };
        let short = p.short();
        let qty = if short { p.qty.strip_prefix('-').unwrap_or(&p.qty) } else { &p.qty }.to_owned();
        let side = if short { Side::Buy } else { Side::Sell };
        let open = self.store.market(symbol).is_some_and(|m| m.status == "open");
        let price = live::position_last(p, &self.store.tickers).unwrap_or_else(|| p.avg_px.clone());
        let order = NewOrder {
            symbol: symbol.to_owned(),
            side,
            kind: if open { OrderKind::Market } else { OrderKind::Limit },
            qty,
            price: (!open).then_some(price),
            tif: if open { Tif::Ioc } else { Tif::Gtc },
            post_only: None,
        };
        self.closing.insert(symbol.to_owned(), None);
        let name = symbol.to_owned();
        self.order(&order, cx, move |a| Msg::ClosedPosition(name, a));
    }

    fn cancel_all(&mut self, symbol: &str, cx: &mut Cx<Msg>) {
        if self.cancelling_all {
            return;
        }
        self.cancelling_all = true;
        let path = [API, "/orders?symbol=", symbol].concat();
        cx.send_once("DELETE", &path, None, Vec::new(), Msg::CancelledAll);
    }

    fn open_share(&mut self, target: TradeRef, cx: &mut Cx<Msg>) {
        self.serial += 1;
        let generation = self.serial;
        let mut path = ["/api/rmexchange/share/preview?kind=", target.kind(), "&symbol=", &target.symbol].concat();
        if let Some(order) = &target.order {
            path.push_str("&orderId=");
            path.push_str(order);
        }
        cx.get(&path, move |a| Msg::Preview(generation, a));
        self.share =
            Some(Share { target, generation, phase: Phase::Loading, caption: String::new(), show_amount: true });
    }

    fn post(&mut self, cx: &mut Cx<Msg>) {
        let Some(share) = &mut self.share else { return };
        let Phase::Ready(card) = &share.phase else { return };
        if self.posting.contains(&share.target) {
            return;
        }
        let card = card.clone();
        let target = share.target.clone();
        let body = write(&PostBody {
            content: share.caption.trim(),
            trade: TradeBody {
                kind: target.kind(),
                symbol: &target.symbol,
                order_id: target.order.as_deref(),
                show_amount: share.show_amount,
            },
        });
        share.phase = Phase::Posting(card);
        let generation = share.generation;
        self.posting.push(target.clone());
        let key = uuid(cx);
        cx.send_once("POST", "/api/rmharks", body, vec![("Idempotency-Key", key)], move |a| {
            Msg::Posted(generation, target, a)
        });
    }

    fn share_of(&mut self, generation: u32) -> Option<&mut Share> {
        self.share.as_mut().filter(|s| s.generation == generation)
    }

    fn go(&mut self, page: Page, cx: &mut Cx<Msg>) {
        if page == self.page {
            return;
        }
        if self.page == Page::Trade {
            // The ticket, the tabs and the chart's view are the screen's own, and begin again with it.
            self.form = Form { side: self.form.side, qty: self.form.qty.clone(), ..Form::default() };
            self.bottom = 0;
            self.phone = 0;
            self.chart.offset = 0.0;
            self.chart.hover = None;
            self.chart.hands = Default::default();
            self.chart.selected = None;
            self.chart.set_tool(Tool::Select);
        }
        self.sheet = false;
        self.menu = None;
        self.share = None;
        self.confirm = None;
        self.page = page;
        self.load_page(cx);
    }

    /// The views that have no stream read once, each time they are opened.
    fn load_page(&mut self, cx: &mut Cx<Msg>) {
        match self.page {
            Page::Leaderboard => {
                (self.leaders, self.season) = (None, None);
                cx.get(&[API, "/leaderboard"].concat(), Msg::Leaders);
                cx.get(&[API, "/seasons/current"].concat(), Msg::Season);
            }
            Page::Street => {
                self.firms = None;
                cx.get(&[API, "/firms"].concat(), Msg::Firms);
            }
            _ => {}
        }
    }

    fn save_drawings(&self, cx: &mut Cx<Msg>) {
        let key = [DRAWINGS_PREFIX, &self.store.symbol].concat();
        if self.chart.drawings.is_empty() {
            cx.forget(&key);
        } else {
            cx.store(&key, &drawings::serialize(&self.chart.drawings));
        }
    }

    fn load_drawings(&mut self, kept: Option<String>) {
        self.chart.load_drawings(drawings::parse(kept.as_deref()));
    }

    fn select(&mut self, symbol: &str, cx: &mut Cx<Msg>) {
        if instrument(symbol).is_none() || symbol == INDEX_SYMBOL || !self.store.select(symbol, cx) {
            return;
        }
        // A price typed for one symbol means nothing for the next.
        self.form.price.clear();
        #[cfg(target_arch = "wasm32")]
        {
            let kept = kit::browser::kept(&[DRAWINGS_PREFIX, symbol].concat());
            self.load_drawings(kept);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let kept = self.kept.get(symbol).cloned();
            self.load_drawings(kept);
        }
    }

    fn key_pressed(&mut self, key: &str, cx: &mut Cx<Msg>) {
        if key == "escape" {
            if self.confirm.is_some() {
                self.confirm = None;
                return;
            }
            if self.share.is_some() {
                self.share = None;
                return;
            }
            if self.menu.is_some() {
                self.menu = None;
                return;
            }
            if self.sheet && !self.wide {
                self.sheet = false;
                return;
            }
        }
        if self.page != Page::Trade || self.offline() || self.modal() {
            return;
        }
        match key {
            "b" | "s" => {
                self.form.side = if key == "b" { Side::Buy } else { Side::Sell };
                self.sheet = !self.wide;
                cx.focus("#rmx-qty");
            }
            "enter" => self.submit(cx),
            "escape" => {
                if self.chart.tool != Tool::Select {
                    self.chart.set_tool(Tool::Select);
                }
                let count = self.open_count();
                if count == 0 {
                    return;
                }
                let symbol = self.store.symbol.clone();
                if self.esc_confirm {
                    self.confirm = Some((symbol, count));
                } else {
                    self.cancel_all(&symbol, cx);
                }
            }
            "delete" | "backspace" => self.delete_drawing(cx),
            _ => {}
        }
    }

    fn delete_drawing(&mut self, cx: &mut Cx<Msg>) {
        let Some(id) = self.chart.selected.take() else { return };
        self.chart.drawings.retain(|d| d.id != id);
        self.save_drawings(cx);
    }

    fn apply(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Nothing => {}
            Msg::Net(net) => self.store.hear(net, cx),
            Msg::Nav(page) => {
                if page != self.page {
                    cx.push(page.path(), page.title());
                    self.go(page, cx);
                }
            }
            Msg::Moved(page) => self.go(page, cx),
            Msg::Width(width) => {
                self.wide = width >= 1280.0;
                self.menu = None;
                if self.wide {
                    self.sheet = false;
                }
            }
            Msg::Tick => cx.later(1000.0, Msg::Tick),
            Msg::Symbol(symbol) => self.select(&symbol, cx),
            Msg::Interval(interval) => {
                if let Some(interval) = INTERVALS.into_iter().find(|i| **i == interval)
                    && self.store.set_interval(interval, cx)
                {
                    cx.store(INTERVAL_KEY, interval);
                    self.chart.set_tool(Tool::Select);
                }
            }
            Msg::Side(side) => self.form.side = side,
            Msg::Kind(kind) => {
                self.form.kind = if kind == "market" { OrderKind::Market } else { OrderKind::Limit };
            }
            Msg::Tif(tif) => {
                self.form.tif = match tif.as_str() {
                    "ioc" => Tif::Ioc,
                    "day" => Tif::Day,
                    _ => Tif::Gtc,
                };
            }
            Msg::PostOnly => {
                if self.form.kind != OrderKind::Market {
                    self.form.post_only = !self.form.post_only;
                }
            }
            Msg::Qty(qty) => self.form.qty = qty,
            Msg::Price(price) => self.form.price = price,
            Msg::Level(price) => self.form.price = price,
            Msg::Submit => self.submit(cx),
            Msg::Placed(sent, answer) => self.placed(&sent, &answer, cx),
            Msg::Close(symbol) => self.close(&symbol, cx),
            Msg::ClosedPosition(symbol, answer) => {
                if answer.ok() {
                    // Held until the account says what the order left, so that no second one goes after it.
                    self.serial += 1;
                    self.closing.insert(symbol.clone(), Some((self.store.account_rev, self.serial)));
                    cx.later(CLOSE_HOLD_MS, Msg::Unhold(symbol, self.serial));
                } else {
                    self.closing.remove(&symbol);
                    self.fail(&answer, cx);
                }
            }
            Msg::Unhold(symbol, hold) => {
                if self.closing.get(&symbol).copied().flatten().is_some_and(|(_, h)| h == hold) {
                    self.closing.remove(&symbol);
                }
            }
            Msg::Cancel(id) => {
                if self.store.orders.iter().any(|o| o.id.0 == id) && self.cancelling.insert(id.clone()) {
                    let path = [API, "/orders/", &id].concat();
                    cx.send_once("DELETE", &path, None, Vec::new(), move |a| Msg::Cancelled(id, a));
                }
            }
            Msg::Cancelled(id, answer) => {
                if !answer.ok() {
                    self.cancelling.remove(&id);
                    self.fail(&answer, cx);
                }
            }
            Msg::ConfirmYes => {
                if let Some((symbol, _)) = self.confirm.take() {
                    self.cancel_all(&symbol, cx);
                }
            }
            Msg::ConfirmNo => self.confirm = None,
            Msg::CancelledAll(answer) => {
                self.cancelling_all = false;
                match answer.clone().found::<Cancelled>() {
                    Some(Cancelled { cancelled }) => {
                        let text = use_t("rmexchange")
                            .with("hotkey.cancelled", "Cancelled {{n}} orders", &[("n", &cancelled)])
                            .into_owned();
                        self.toast(Tone::Plain, text, cx);
                    }
                    None => self.fail(&answer, cx),
                }
            }
            Msg::EscConfirm => {
                self.esc_confirm = !self.esc_confirm;
                cx.store(ESC_KEY, if self.esc_confirm { "on" } else { "off" });
            }
            Msg::Bottom(tab) => self.bottom = tab,
            // The second phone tab is the ticket, which is a sheet.
            Msg::Phone(tab) => {
                if tab == 1 {
                    self.sheet = true;
                } else {
                    self.phone = tab;
                }
            }
            Msg::Sheet(side) => {
                if let Some(side) = side {
                    self.form.side = side;
                }
                self.sheet = true;
            }
            Msg::SheetClose => self.sheet = false,
            Msg::Tool(tool) => {
                self.chart.set_tool(tool);
                self.menu = None;
            }
            Msg::Magnet => {
                self.chart.magnet = !self.chart.magnet;
                self.menu = None;
            }
            Msg::DeleteDrawing => {
                self.menu = None;
                self.delete_drawing(cx);
            }
            Msg::ClearDrawings => {
                self.menu = None;
                self.chart.drawings.clear();
                self.chart.selected = None;
                self.save_drawings(cx);
            }
            Msg::Note(text) => {
                let id = self.chart.selected.clone();
                if let Some(d) = self.chart.drawings.iter_mut().find(|d| Some(&d.id) == id.as_ref() && d.text.is_some())
                {
                    d.text = Some(drawings::slice(&text, TEXT_MAX));
                    self.save_drawings(cx);
                }
            }
            Msg::Menu(menu) => self.menu = menu,
            Msg::Indicator(which) => {
                self.chart.prefs.flip(&which);
                cx.store(INDICATORS_KEY, &self.chart.prefs.kept());
            }
            Msg::Period(which, value) => {
                let period = clamp_period(number(&value));
                let average = if which == "ema" { &mut self.chart.prefs.ema } else { &mut self.chart.prefs.ma };
                average.period = period;
                cx.store(INDICATORS_KEY, &self.chart.prefs.kept());
            }
            Msg::Pointer(pointer) => {
                if pointer.what == Pointing::Down {
                    self.menu = None;
                }
                let id = ["d", &base36((cx.random() * 2e9) as u64), &base36(cx.clock as u64)].concat();
                if self.chart.touch(&pointer, &self.store, &id) {
                    self.save_drawings(cx);
                }
            }
            Msg::Key(key) => self.key_pressed(&key, cx),
            Msg::Leaders(answer) => {
                if let Some(rows) = answer.found::<Vec<Raw>>() {
                    self.leaders = Some(rows.iter().filter_map(|r| read(&r.0)).collect());
                }
            }
            Msg::Season(answer) => {
                if let Some(season) = answer.found() {
                    self.season = Some(season);
                }
            }
            Msg::Firms(answer) => {
                if let Some(rows) = answer.found::<Vec<Raw>>() {
                    self.firms = Some(rows.iter().filter_map(|r| read(&r.0)).collect());
                }
            }
            Msg::Share(target) => self.open_share(target, cx),
            Msg::ShareClose => self.share = None,
            Msg::Caption(caption) => {
                if let Some(share) = &mut self.share {
                    share.caption = drawings::slice(&caption, CAPTION_MAX);
                }
            }
            Msg::ShowAmount => {
                if let Some(share) = &mut self.share {
                    share.show_amount = !share.show_amount;
                }
            }
            Msg::Preview(generation, answer) => {
                let status = answer.status;
                let card = answer.found::<Card>();
                if let Some(share) = self.share_of(generation) {
                    share.phase = match card {
                        Some(card) => Phase::Ready(Box::new(card)),
                        None => Phase::Error(status),
                    };
                }
            }
            Msg::Post => self.post(cx),
            Msg::Posted(generation, target, answer) => {
                self.posting.retain(|t| *t != target);
                let status = answer.status;
                let id = answer.found::<PostId>().map(|p| p.id.0);
                let Some(share) = self.share_of(generation) else { return };
                let Phase::Posting(preview) = &share.phase else { return };
                match id {
                    Some(id) => {
                        let preview = preview.clone();
                        let path = ["/api/rmharks/", &id, "/trade"].concat();
                        cx.get(&path, move |a| Msg::PostCard(generation, id, preview, a));
                    }
                    None => share.phase = Phase::Error(status),
                }
            }
            Msg::PostCard(generation, id, preview, answer) => {
                let card = answer.found::<Card>().map_or(preview, Box::new);
                if let Some(share) = self.share_of(generation) {
                    let url = match &card.author.handle {
                        Some(handle) if !handle.is_empty() => ["/u/", handle, "/post/", &id].concat(),
                        _ => "/".into(),
                    };
                    share.phase = Phase::Posted(card, url);
                }
            }
            Msg::CopyLink(url) => {
                cx.copy(&url, Msg::Copied);
            }
            Msg::Copied(done) if done => {
                let text = use_t("rmexchange").s("share.copied", "Copied").to_owned();
                self.toast(Tone::Success, text, cx);
            }
            Msg::Copied(_) => {}
            Msg::Untoast(id) => self.toasts.retain(|t| t.id != id),
        }
    }
}

fn base36(mut n: u64) -> String {
    let mut out = Vec::new();
    loop {
        out.push(char::from_digit((n % 36) as u32, 36).unwrap_or('0'));
        n /= 36;
        if n == 0 {
            break;
        }
    }
    out.iter().rev().collect()
}

/// A version 4 UUID for the post's `Idempotency-Key`.
fn uuid(cx: &mut Cx<Msg>) -> String {
    let mut out = String::with_capacity(36);
    for i in 0..32 {
        if matches!(i, 8 | 12 | 16 | 20) {
            out.push('-');
        }
        let random = (cx.random() * 16.0) as u32 & 15;
        let digit = match i {
            12 => 4,
            16 => 8 | (random & 3),
            _ => random,
        };
        out.push(char::from_digit(digit, 16).unwrap_or('0'));
    }
    out
}

impl Game for App {
    const ID: &'static str = "rmexchange";
    const NAME: &'static str = "RMexcHange";
    const CANVAS: bool = true;
    type Msg = Msg;

    fn cover() -> Html {
        ui::cover()
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let symbol = start.query("symbol").filter(|s| instrument(s).is_some()).unwrap_or("PEAR").to_owned();
        let kept = start.read(INTERVAL_KEY);
        let interval = INTERVALS.into_iter().find(|i| Some(*i) == kept.as_deref()).unwrap_or("1m");
        let mut chart = Chart::new(Prefs::load(start.read(INDICATORS_KEY).as_deref()));
        chart.load_drawings(drawings::parse(start.read(&[DRAWINGS_PREFIX, &symbol].concat()).as_deref()));
        let mut app = Self {
            store: Store::new(symbol, interval),
            page: Page::of(start.path()),
            wide: start.width == 0.0 || start.width >= 1280.0,
            now: cx.clock,
            form: Form::default(),
            placing: false,
            closing: BTreeMap::new(),
            cancelling: BTreeSet::new(),
            cancelling_all: false,
            toasts: Vec::new(),
            confirm: None,
            esc_confirm: start.read(ESC_KEY).as_deref() != Some("off"),
            sheet: false,
            bottom: 0,
            phone: 0,
            chart,
            menu: None,
            leaders: None,
            season: None,
            firms: None,
            share: None,
            posting: Vec::new(),
            serial: 0,
            #[cfg(not(target_arch = "wasm32"))]
            kept: BTreeMap::new(),
        };
        app.store.start(cx);
        app.load_page(cx);
        cx.later(1000.0, Msg::Tick);
        app
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        self.now = cx.clock;
        let sheet = self.sheet;
        self.apply(msg, cx);
        // The sheet's ticket is new each time it opens: a limit order, good till cancelled, not post-only.
        if sheet && !self.sheet {
            self.form = Form {
                side: self.form.side,
                qty: self.form.qty.clone(),
                price: self.form.price.clone(),
                ..Form::default()
            };
        }
        let rev = self.store.account_rev;
        self.closing.retain(|_, hold| hold.is_none_or(|(answered, _)| answered == rev));
        self.cancelling.retain(|id| self.store.orders.iter().any(|o| o.id.0 == *id));
        self.chart.follow(&self.store);
    }

    fn view(&self) -> Html {
        ui::view(self)
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        let name = key.key.to_lowercase();
        let trade = self.page == Page::Trade && !self.offline() && !key.dialog;
        let wanted = match name.as_str() {
            "escape" => {
                self.modal()
                    || self.menu.is_some()
                    || trade && (self.chart.tool != Tool::Select || self.open_count() > 0)
            }
            "b" | "s" => trade && self.menu.is_none() && !key.repeat,
            "enter" => trade && self.menu.is_none() && self.wide && !key.repeat,
            "delete" | "backspace" => trade && self.chart.selected.is_some(),
            _ => false,
        };
        wanted.then_some(Msg::Key(name))
    }

    fn window(&self, width: f64) -> Option<Msg> {
        ((width >= 1280.0) != self.wide).then_some(Msg::Width(width))
    }

    fn address(&self, path: &str, _query: &str) -> Option<Msg> {
        Some(Msg::Moved(Page::of(path)))
    }

    fn pointer(&self, pointer: &Pointer) -> Option<Msg> {
        self.chart.cares(pointer).then_some(Msg::Pointer(pointer.clone()))
    }

    #[cfg(target_arch = "wasm32")]
    fn draw(&mut self, on: &kit::browser::Canvas) {
        if self.page == Page::Trade {
            crate::chart::paint::draw(&mut self.chart, &self.store, on);
        }
    }
}
