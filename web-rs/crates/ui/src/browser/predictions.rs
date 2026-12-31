//! The departures board of /predictions: the stake and its quote, buying, selling, claiming, opening a market, a
//! market's discussion, and the rows read again afterwards.

use std::cell::Cell;
use std::rc::Rc;

use leptos::task::spawn_local;
use serde::Serialize;
use serde_json::Value;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlButtonElement, HtmlElement, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement};

use super::dom::{act, all, find, number, parsed, set_attr};
use super::post::prompt_sign_in;
use super::{api, document, lazy, listen, visible};
use crate::calc::flaps::flaps;
use crate::calc::lmsr::{State, cents, quote};
use crate::i18n::use_t;
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::dialogs::Confirm;
use crate::islands::toast;

/// `staleTime` of React's list.
const STALE: f64 = 30_000.0;

/// `AI_TIMEOUT_MS`.
const MODEL_MS: u32 = 60_000;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Trade<'a> {
    side: &'a str,
    amount: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    min_shares: Option<f64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Selling<'a> {
    side: &'a str,
    shares: f64,
    min_proceeds: i64,
    key: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct New {
    title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    closes_at: Option<String>,
}

#[derive(Serialize)]
struct Said {
    body: String,
}

#[derive(Serialize)]
struct Side<'a> {
    side: &'a str,
}

struct Board {
    root: Element,
    /// When the rows were last read, and the newest reading asked for.
    read: Cell<f64>,
    asked: Cell<u32>,
}

impl Board {
    fn board(&self) -> Option<Element> {
        find(&self.root, ".dep-board")
    }

    fn signed_in(&self) -> bool {
        self.board().is_some_and(|b| b.has_attribute("data-signed"))
    }

    fn filter(&self) -> String {
        self.board().and_then(|b| b.get_attribute("data-filter")).unwrap_or_default()
    }

    fn coins(&self) -> Option<i64> {
        find::<Element>(&self.root, ".dep-balance")?.get_attribute("data-coins")?.parse().ok()
    }

    fn balance(&self, coins: i64) {
        balance(coins);
    }
}

/// The balance as it now is: said, turned on its flaps, with the offer of more when it is low. The coin games hear it.
pub(super) fn balance(coins: i64) {
    let Some(root) = document().query_selector(".dep-page").ok().flatten() else { return };
    let Some(shown) = find::<Element>(&root, ".dep-balance") else { return };
    set_attr(&shown, "data-coins", Some(&coins.to_string()));
    let c = use_t("c-rmhcoins");
    let digits = coins.to_string();
    if let Some(words) = find::<Element>(&shown, ".sr-only") {
        words.set_text_content(Some(&[&digits, " ", c.s("rmh-coins", "RMH Coins")].concat()));
    }
    if let Some(tiles) = find::<Element>(&shown, ".dep-flaps") {
        tiles.set_outer_html(&flaps(&digits));
    }
    if let Some(claim) = find::<Element>(&root, "[data-act=claim]") {
        set_attr(&claim, "hidden", (coins >= 10).then_some(""));
    }
    if let Ok(event) = web_sys::Event::new("rmh:coins") {
        let _ = document().dispatch_event(&event);
    }
}

fn dataset(element: &Element, name: &str) -> String {
    element.get_attribute(name).unwrap_or_default()
}

fn market_of(article: &Element) -> State {
    let at = |name| parsed(&dataset(article, name));
    State { yes: at("data-qy"), no: at("data-qn"), b: at("data-b") }
}

/// The stake typed or chosen, as React reads it: whole, never less than none.
fn stake(article: &Element) -> i64 {
    let typed = find::<HtmlInputElement>(article, ".dep-amount input").map(|i| i.value()).unwrap_or_default();
    let n = parsed(&typed);
    if n > 0.0 { n.floor().min(1e12) as i64 } else { 0 }
}

/// The quote under each button, for the stake as it stands.
fn requote(article: &Element) {
    let amount = stake(article);
    for buy in all::<Element>(article, ".dep-buy") {
        if let Some(words) = find::<Element>(&buy, ".dep-quote") {
            words.set_inner_html(&quote(market_of(article), dataset(&buy, "data-side") == "YES", amount));
        }
    }
    for chip in all::<Element>(article, "[data-act=chip]") {
        let pressed = dataset(&chip, "data-amount") == amount.to_string();
        set_attr(&chip, "aria-pressed", Some(if pressed { "true" } else { "false" }));
    }
}

fn busy(within: &Element, pressed: &Element, on: bool) {
    for button in all::<HtmlButtonElement>(within, "[data-act=buy]") {
        button.set_disabled(on);
    }
    set_attr(pressed, "aria-busy", on.then_some("true"));
}

/// Takes `fresh`'s word for everything about a market but what the reader has in hand: the stake and the discussion.
fn patch(old: &Element, fresh: &Element) {
    if dataset(old, "data-state") != dataset(fresh, "data-state") {
        old.set_outer_html(&fresh.outer_html());
        return;
    }
    for name in ["data-qy", "data-qn", "data-b", "data-yh", "data-nh"] {
        set_attr(old, name, fresh.get_attribute(name).as_deref());
    }
    for part in [".dep-face", ".dep-held"] {
        if let (Some(mine), Some(theirs)) = (find::<Element>(old, part), find::<Element>(fresh, part))
            && mine.inner_html() != theirs.inner_html()
        {
            mine.set_inner_html(&theirs.inner_html());
        }
    }
    for side in ["YES", "NO"] {
        let label = ["[data-side=", side, "] [data-slot=button-label]"].concat();
        if let (Some(mine), Some(theirs)) = (find::<Element>(old, &label), find::<Element>(fresh, &label)) {
            mine.set_inner_html(&theirs.inner_html());
        }
    }
    requote(old);
}

/// The rows as they now are.
async fn reread(board: &Board) {
    let asked = board.asked.get().wrapping_add(1);
    board.asked.set(asked);
    let path = ["/api/rs/predictions?filter=", &board.filter()].concat();
    let Ok(html) = api::part(&path).await else { return };
    // A later reading was asked for: this one is old news.
    if board.asked.get() != asked {
        return;
    }
    board.read.set(js_sys::Date::now());
    let Some(fresh) = super::dom::build(&html) else { return };
    let Some(list) = find::<Element>(&board.root, "ol.dep-list") else { return };
    let new: Vec<Element> = all(&fresh, "article.dep");
    let old: Vec<Element> = all(&list, "article.dep");
    let same = new.len() == old.len()
        && new.iter().zip(&old).all(|(a, b)| a.get_attribute("data-id") == b.get_attribute("data-id"));
    if same && !new.is_empty() {
        for (old, fresh) in old.iter().zip(&new) {
            patch(old, fresh);
        }
        return;
    }
    // Markets came or went: each that stays keeps its element, with what the reader has in it.
    for article in &new {
        let id = article.get_attribute("data-id");
        if let Some(kept) = old.iter().find(|a| a.get_attribute("data-id") == id) {
            patch(kept, article);
            // A patch of another state replaced the element; the new one is already this one.
            if kept.is_connected()
                && let Some(row) = article.parent_element()
            {
                row.set_inner_html("");
                let _ = row.append_child(kept);
            }
        }
    }
    list.set_inner_html("");
    for row in all::<Element>(&fresh, ":scope > li") {
        let _ = list.append_child(&row);
    }
}

/// The balance as the server has it, for after a refusal: what is shown must be what is there.
async fn recount(board: &Board) {
    if let Ok(answer) = api::get::<Value>("/api/coins").await
        && let Some(coins) = answer["coins"].as_i64()
    {
        board.balance(coins);
    }
}

/// What a refused request says (`useRefusalText().maybe`, then the caller's own line).
fn refusal(error: &api::ApiError, namespace: &str, key: &str, english: &'static str) -> String {
    let t = use_t(namespace);
    if error.status == 0 {
        return t.s("network-error", "Network error").to_owned();
    }
    match error.message.as_deref() {
        Some(m) if !m.is_empty() => m.to_owned(),
        _ => t.s(key, english).to_owned(),
    }
}

fn buy(board: &Rc<Board>, article: &Element, pressed: &Element) {
    // One trade at a time on a market: a second press finds the first still out.
    if article.has_attribute("data-busy") {
        return;
    }
    let t = use_t("c-predictions");
    if !board.signed_in() {
        prompt_sign_in(t.s("trade-sign-in", "Sign in to back a prediction."));
        return;
    }
    let amount = stake(article);
    if amount < 1 {
        toast::error(t.s("enter-amount", "Enter an amount first"));
        return;
    }
    if board.coins().is_some_and(|coins| amount > coins) {
        toast::error(t.s("not-enough", "Not enough coins"));
        return;
    }
    let side = if dataset(pressed, "data-side") == "YES" { "YES" } else { "NO" };
    let shares = market_of(article).buy(side == "YES", amount).shares;
    let path = ["/api/predictions/", &dataset(article, "data-id"), "/trade"].concat();
    set_attr(article, "data-busy", Some(""));
    busy(article, pressed, true);
    let (board, article, pressed) = (board.clone(), article.clone(), pressed.clone());
    spawn_local(async move {
        // The quote less 2%: the server refuses a buy the price has moved past.
        let body = Trade { side, amount, min_shares: (shares > 0.0).then_some(shares * 0.98) };
        match api::send::<Value>("POST", &path, &body).await {
            Ok(answer) => {
                if let Some(coins) = answer["newBalance"].as_i64() {
                    board.balance(coins);
                }
                let got = answer["sharesBought"].as_f64().unwrap_or_default().round() as i64;
                let words = use_t("c-predictions").with(
                    "bought",
                    "Bought {{shares}} {{side}} shares",
                    &[("shares", &got), ("side", &side)],
                );
                toast::success(words.into_owned());
                reread(&board).await;
            }
            Err(error) => {
                toast::error(refusal(&error, "c-predictions", "trade-failed", "Trade failed"));
                reread(&board).await;
                recount(&board).await;
            }
        }
        busy(&article, &pressed, false);
        set_attr(&article, "data-busy", None);
    });
}

/// A sale's key: one for each sale a member means, the same one if they press again after no answer.
fn key() -> String {
    let crypto = super::field(&js_sys::global(), "crypto");
    let made = super::field(&crypto, "randomUUID")
        .dyn_into::<js_sys::Function>()
        .ok()
        .and_then(|make| make.call0(&crypto).ok()?.as_string());
    made.unwrap_or_else(|| {
        ["k", &number(js_sys::Date::now()), "-", &number((js_sys::Math::random() * 1e9).floor())].concat()
    })
}

fn value_of(form: &Element, selector: &str) -> String {
    find::<HtmlInputElement>(form, selector).map(|i| i.value()).unwrap_or_default()
}

fn template(board: &Board, class: &str) -> Option<String> {
    find::<Element>(&board.root, &["template.", class].concat()).map(|t| t.inner_html())
}

fn sell(board: &Rc<Board>, article: &Element) {
    let Some(html) = template(board, "dep-sell") else { return };
    let Some(dialog) = Dialog::open(Look::new(dialog::SM), &html, || {}) else { return };
    let yes = parsed(&dataset(article, "data-yh"));
    let no = parsed(&dataset(article, "data-nh"));
    let content = dialog.content().clone();
    if !(yes > 0.5 && no > 0.5)
        && let Some(field) = find::<Element>(&content, ".dep-field--side")
    {
        set_attr(&field, "hidden", Some(""));
    }
    if let Some(side) = find::<HtmlSelectElement>(&content, "select") {
        side.set_value(if yes >= no { "YES" } else { "NO" });
    }
    let key = Rc::new(key());
    let market = article.clone();
    let holding = move |content: &Element| {
        let side = find::<HtmlSelectElement>(content, "select").map(|s| s.value()).unwrap_or_default();
        let held = if side == "YES" { yes } else { no };
        (side == "YES", held)
    };
    let fill = {
        let market = market.clone();
        move |content: &Element| {
            let (side_yes, held) = holding(content);
            let shares = parsed(&value_of(content, "[name=shares]"));
            let valid = shares > 0.0 && shares <= held + 1e-9;
            let t = use_t("prediction-trades");
            let sale = valid.then(|| market_of(&market).sale(side_yes, shares.min(held)));
            let words = match &sale {
                Some(sale) => t
                    .with(
                        "sell-quote",
                        "{{coins}} coins, average {{price}} each; YES would move to {{percent}}%",
                        &[
                            ("coins", &sale.coins),
                            ("price", &cents(sale.coins as f64 / shares.min(held))),
                            ("percent", &sale.percent),
                        ],
                    )
                    .into_owned(),
                None => t.s("sell-quote-empty", "Enter a number of shares you hold").to_owned(),
            };
            if let Some(shown) = find::<Element>(content, "[data-quote]") {
                shown.set_text_content(Some(&words));
            }
            let sellable = sale.as_ref().is_some_and(|s| s.coins >= 1);
            if let Some(small) = find::<Element>(content, "[data-small]") {
                set_attr(&small, "hidden", (sale.is_none() || sellable).then_some(""));
            }
            if let Some(confirm) = find::<HtmlButtonElement>(content, "[type=submit]") {
                confirm.set_disabled(!sellable || confirm.has_attribute("aria-busy"));
            }
        }
    };
    let whole = move |content: &Element| {
        if let Some(input) = find::<HtmlInputElement>(content, "[name=shares]") {
            input.set_value(&number(holding(content).1));
        }
    };
    whole(&content);
    fill(&content);
    let typed = fill.clone();
    dialog.on("input", move |content, _| typed(content));
    {
        let (changed, shown) = (fill.clone(), dialog.clone());
        dialog.on("change", move |content, event| {
            if event.target().is_some_and(|t| t.dyn_ref::<HtmlSelectElement>().is_some()) {
                whole(content);
                changed(content);
            }
        });
        let fill = fill.clone();
        dialog.on("click", move |content, event| match act(&event).as_deref() {
            Some("cancel") => shown.close(),
            Some("all") => {
                whole(content);
                fill(content);
            }
            _ => {}
        });
    }
    let (board, shown) = (board.clone(), dialog.clone());
    dialog.on("submit", move |content, event| {
        event.prevent_default();
        let Some(confirm) = find::<HtmlButtonElement>(content, "[type=submit]") else { return };
        if confirm.disabled() {
            return;
        }
        let (side_yes, held) = holding(content);
        let shares = parsed(&value_of(content, "[name=shares]")).min(held);
        let sale = market_of(&market).sale(side_yes, shares);
        if sale.coins < 1 {
            return;
        }
        confirm.set_disabled(true);
        set_attr(&confirm, "aria-busy", Some("true"));
        let path = ["/api/predictions/", &dataset(&market, "data-id"), "/sell"].concat();
        let (board, shown, key) = (board.clone(), shown.clone(), key.clone());
        spawn_local(async move {
            let side = if side_yes { "YES" } else { "NO" };
            // The server's floor of 98%, as `quoteSale` sends it.
            let body = Selling { side, shares, min_proceeds: sale.coins * 98 / 100, key: &key };
            match api::send::<Value>("POST", &path, &body).await {
                Ok(answer) => {
                    if let Some(coins) = answer["newBalance"].as_i64() {
                        board.balance(coins);
                    }
                    let t = use_t("prediction-trades");
                    let coins = answer["proceeds"].as_i64().unwrap_or_default();
                    let words = if answer["replayed"] == true {
                        t.with(
                            "sold-already",
                            "That sale already went through for {{coins}} coins",
                            &[("coins", &coins)],
                        )
                    } else {
                        let sold = crate::calc::lmsr::hundredths(answer["sharesSold"].as_f64().unwrap_or_default());
                        t.with(
                            "sold",
                            "Sold {{shares}} {{side}} shares for {{coins}} coins",
                            &[("shares", &sold), ("side", &side), ("coins", &coins)],
                        )
                    };
                    toast::success(words.into_owned());
                    shown.close();
                    reread(&board).await;
                }
                Err(error) => {
                    toast::error(refusal(&error, "prediction-trades", "sell-failed", "The sale did not go through"));
                    set_attr(&confirm, "aria-busy", None);
                    confirm.set_disabled(false);
                    reread(&board).await;
                    recount(&board).await;
                }
            }
        });
    });
}

fn open_market(board: &Rc<Board>) {
    let t = use_t("c-predictions");
    if !board.signed_in() {
        prompt_sign_in(t.s("create-sign-in", "Sign in to open a market."));
        return;
    }
    let Some(html) = template(board, "dep-create") else { return };
    let Some(dialog) = Dialog::open(Look::new(dialog::LG), &html, || {}) else { return };
    let (board, shown) = (board.clone(), dialog.clone());
    dialog.on("submit", move |content, event| {
        event.prevent_default();
        let Some(submit) = find::<HtmlButtonElement>(content, "[type=submit]") else { return };
        if submit.disabled() {
            return;
        }
        let t = use_t("c-predictions");
        let title = value_of(content, "[name=title]").trim().to_owned();
        if title.encode_utf16().count() < 8 {
            toast::error(t.s("title-too-short", "Give your prediction a clear title (8+ chars)."));
            return;
        }
        let description = find::<HtmlTextAreaElement>(content, "textarea").map(|a| a.value().trim().to_owned());
        let closes = value_of(content, "[name=closes]");
        let closes_at = (!closes.is_empty())
            .then(|| js_sys::Date::new(&JsValue::from_str(&closes)))
            .filter(|at| !at.get_time().is_nan())
            .map(|at| String::from(at.to_iso_string()));
        let body = New { title, description: description.filter(|d| !d.is_empty()), closes_at };
        submit.set_disabled(true);
        set_attr(&submit, "aria-busy", Some("true"));
        let (board, shown) = (board.clone(), shown.clone());
        spawn_local(async move {
            match api::send::<Value>("POST", "/api/predictions", &body).await {
                Ok(_) => {
                    let t = use_t("c-predictions");
                    toast::success(t.s("submitted", "Submitted! An admin will review it shortly."));
                    shown.close();
                    // It is pending: it shows under Mine.
                    if board.filter() == "mine" {
                        reread(&board).await;
                    }
                }
                Err(error) => {
                    toast::error(refusal(&error, "c-predictions", "create-failed", "Could not submit prediction"));
                    set_attr(&submit, "aria-busy", None);
                    submit.set_disabled(false);
                }
            }
        });
    });
}

fn claim(board: &Rc<Board>, pressed: &Element) {
    let button: HtmlButtonElement = pressed.clone().unchecked_into();
    if button.disabled() || board.coins().is_some_and(|c| c >= 10) {
        return;
    }
    button.set_disabled(true);
    let board = board.clone();
    spawn_local(async move {
        match api::act::<Value>("POST", "/api/coins/claim").await {
            Ok(answer) => {
                if let Some(coins) = answer["newBalance"].as_i64() {
                    board.balance(coins);
                }
                toast::success(use_t("c-rmhcoins").s("coins-added", "+10 coins added!"));
            }
            Err(error) => {
                toast::error(refusal(&error, "c-rmhcoins", "claim-failed", "Claim failed"));
                recount(&board).await;
            }
        }
        button.set_disabled(false);
    });
}

/// The part that holds one market's discussion.
fn talk_path(article: &Element, cursor: &str) -> String {
    let yes = parsed(&dataset(article, "data-yh"));
    let no = parsed(&dataset(article, "data-nh"));
    let held = if yes <= 0.5 && no <= 0.5 {
        ""
    } else if yes >= no {
        "YES"
    } else {
        "NO"
    };
    let mut path = ["/api/rs/prediction-talk/", &dataset(article, "data-id"), "?held=", held].concat();
    if !cursor.is_empty() {
        path += &["&cursor=", &String::from(js_sys::encode_uri_component(cursor))].concat();
    }
    path
}

fn discuss(article: &Element, pressed: &Element) {
    let Some(talk) = find::<Element>(article, ".dep-talk") else { return };
    let open = dataset(pressed, "aria-expanded") != "true";
    set_attr(pressed, "aria-expanded", Some(if open { "true" } else { "false" }));
    let t = use_t("f-forecasting");
    let label = if open { t.s("hide", "Hide discussion") } else { t.s("discuss", "Discuss") };
    if let Some(shown) = find::<Element>(pressed, "[data-slot=button-label]") {
        shown.set_text_content(Some(label));
    }
    set_attr(&talk, "hidden", (!open).then_some(""));
    if !open {
        return;
    }
    talk.set_inner_html(r#"<span class="dep-wait" role="status" aria-busy="true">…</span>"#);
    let path = talk_path(article, "");
    spawn_local(async move {
        let t = use_t("f-forecasting");
        match api::part(&path).await {
            Ok(html) => talk.set_inner_html(&html),
            Err(_) => talk.set_inner_html(&super::dom::esc(t.s("no-comments", "No comments yet."))),
        }
    });
}

/// Adds the rows of `html` that are not in the thread yet: at its top for a new one, at its foot for earlier ones.
fn take(talk: &Element, html: &str, top: bool) -> Option<Element> {
    let fresh = super::dom::build(html)?;
    let list = find::<Element>(talk, ".dep-comments")?;
    let had: Vec<String> = all::<Element>(&list, "li").iter().map(|li| dataset(li, "data-id")).collect();
    let first = list.first_element_child();
    for li in all::<Element>(&fresh, ".dep-comments li") {
        if had.contains(&dataset(&li, "data-id")) {
            continue;
        }
        if top {
            let _ = list.insert_before(&li, first.as_deref());
        } else {
            let _ = list.append_child(&li);
        }
    }
    if let Some(none) = find::<Element>(talk, ".dep-none")
        && list.first_element_child().is_some()
    {
        none.remove();
    }
    Some(fresh)
}

fn talking(article: &Element, pressed: &Element, what: &str) {
    let Some(talk) = find::<Element>(article, ".dep-talk") else { return };
    let button: HtmlButtonElement = pressed.clone().unchecked_into();
    let row = pressed.closest("li[data-id]").ok().flatten();
    match what {
        "post" => {
            let Some(area) = find::<HtmlTextAreaElement>(&talk, "textarea") else { return };
            let body = area.value();
            if body.trim().is_empty() {
                return;
            }
            button.set_disabled(true);
            let path = ["/api/predictions/", &dataset(article, "data-id"), "/comments"].concat();
            let first = talk_path(article, "");
            spawn_local(async move {
                match api::send::<Value>("POST", &path, &Said { body }).await {
                    Ok(_) => {
                        area.set_value("");
                        if let Ok(html) = api::part(&first).await {
                            take(&talk, &html, true);
                        }
                    }
                    Err(_) => {
                        toast::error(use_t("f-forecasting").s("post-failed", "Could not post your comment"));
                        button.set_disabled(false);
                    }
                }
            });
        }
        "earlier" => {
            button.set_disabled(true);
            let path = talk_path(article, &dataset(pressed, "data-cursor"));
            spawn_local(async move {
                let next = match api::part(&path).await {
                    Ok(html) => take(&talk, &html, false),
                    Err(_) => None,
                };
                let Some(fresh) = next else {
                    let t = use_t("prediction-comments");
                    toast::error(t.s("load-more-failed", "Could not load earlier comments"));
                    button.set_disabled(false);
                    return;
                };
                match find::<Element>(&fresh, "[data-act=earlier]") {
                    Some(more) => {
                        set_attr(&button, "data-cursor", more.get_attribute("data-cursor").as_deref());
                        button.set_disabled(false);
                    }
                    None => button.remove(),
                }
            });
        }
        "advocate" => {
            let side = dataset(pressed, "data-side");
            let path = ["/api/predictions/", &dataset(article, "data-id"), "/devils-advocate"].concat();
            button.set_disabled(true);
            set_attr(&button, "aria-busy", Some("true"));
            spawn_local(async move {
                let answer: Result<Value, _> = api::post_within(&path, &Side { side: &side }, MODEL_MS).await;
                match answer.ok().and_then(|a| a["argument"].as_str().map(str::to_owned)) {
                    Some(argument) => {
                        if let Some(shown) = find::<Element>(&talk, ".dep-argument") {
                            if let Some(text) = find::<Element>(&shown, "p") {
                                text.set_text_content(Some(&argument));
                            }
                            set_attr(&shown, "hidden", None);
                        }
                    }
                    None => {
                        let t = use_t("f-forecasting");
                        toast::error(t.s("advocate-failed", "Could not generate an argument right now"));
                    }
                }
                set_attr(&button, "aria-busy", None);
                button.set_disabled(false);
            });
        }
        "report" => {
            if let Some(id) = row.map(|r| dataset(&r, "data-id")) {
                spawn_local(async move {
                    let _ = lazy::report("prediction-comment", id).await;
                });
            }
        }
        "delete" => {
            let Some(row) = row else { return };
            spawn_local(async move {
                let t = use_t("prediction-comments");
                let question = Confirm {
                    title: t.s("delete-title", "Delete this comment?").into(),
                    description: Some(
                        t.s("delete-body", "It is removed for everyone and cannot be brought back.").into(),
                    ),
                    confirm_label: Some(t.s("delete", "Delete").into()),
                    danger: true,
                    ..Confirm::default()
                };
                let Ok(answer) = lazy::confirm(question).await else { return };
                if !answer.await {
                    return;
                }
                let path = ["/api/predictions/comments/", &dataset(&row, "data-id")].concat();
                if api::act::<Value>("DELETE", &path).await.is_ok() {
                    row.remove();
                } else {
                    toast::error(t.s("delete-failed", "Could not delete the comment"));
                }
            });
        }
        _ => {}
    }
}

pub fn attach() {
    let Some(root) = document().query_selector(".dep-page").ok().flatten() else { return };
    let board = Rc::new(Board { root, read: Cell::new(js_sys::Date::now()), asked: Cell::new(0) });
    let clicks = board.clone();
    listen(&board.root, "click", false, move |event| {
        let Some(what) = act(&event) else { return };
        let Some(pressed) = event.target().and_then(|t| t.dyn_into::<Element>().ok()?.closest("[data-act]").ok()?)
        else {
            return;
        };
        match what.as_str() {
            "create" => return open_market(&clicks),
            "claim" => return claim(&clicks, &pressed),
            _ => {}
        }
        let Some(article) = pressed.closest("article.dep").ok().flatten() else { return };
        match what.as_str() {
            "chip" => {
                if let Some(input) = find::<HtmlInputElement>(&article, ".dep-amount input") {
                    input.set_value(&dataset(&pressed, "data-amount"));
                }
                requote(&article);
            }
            "buy" => buy(&clicks, &article, &pressed),
            "sell" => sell(&clicks, &article),
            "discuss" => discuss(&article, &pressed),
            other => talking(&article, &pressed, other),
        }
    });
    listen(&board.root, "input", false, |event| {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<HtmlElement>().ok()) else { return };
        if target.tag_name() == "TEXTAREA" {
            let empty = target.unchecked_ref::<HtmlTextAreaElement>().value().trim().is_empty();
            if let Some(post) = target.parent_element().and_then(|p| find::<HtmlButtonElement>(&p, "[data-act=post]")) {
                post.set_disabled(empty);
            }
        } else if let Some(article) =
            target.closest(".dep-amount").ok().flatten().and_then(|a| a.closest("article").ok()?)
        {
            requote(&article);
        }
    });
    listen(&board.root, "submit", false, |event| {
        let Some(form) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if form.has_attribute("data-season") {
            event.prevent_default();
            new_season(form);
        }
    });
    // A reader who comes back to the tab sees the board as it now is.
    listen(&document(), "visibilitychange", false, move |_| {
        if visible() && js_sys::Date::now() - board.read.get() > STALE && board.board().is_some() {
            let board = board.clone();
            spawn_local(async move { reread(&board).await });
        }
    });
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Season {
    title: String,
    starts_at: String,
    ends_at: String,
    market_ids: Vec<String>,
}

/// An admin's new season (`SeasonAdminForm.tsx`); the tab is drawn again with it.
fn new_season(form: Element) {
    let Some(submit) = find::<HtmlButtonElement>(&form, "[type=submit]") else { return };
    let said = |name: &str| form.get_attribute(name).unwrap_or_default();
    let (created, failed) = (said("data-created"), said("data-failed"));
    let iso = |name: &str| {
        let day = value_of(&form, &["[name=", name, "]"].concat());
        let at = js_sys::Date::new(&JsValue::from_str(&day));
        (!at.get_time().is_nan()).then(|| String::from(at.to_iso_string()))
    };
    let body = Season {
        title: value_of(&form, "[name=title]"),
        starts_at: iso("starts").unwrap_or_default(),
        ends_at: iso("ends").unwrap_or_default(),
        market_ids: all::<HtmlInputElement>(&form, "[name=market]")
            .iter()
            .filter(|market| market.checked())
            .map(|market| market.value())
            .collect(),
    };
    if body.title.is_empty() || body.starts_at.is_empty() || body.ends_at.is_empty() || body.market_ids.is_empty() {
        toast::error(failed);
        return;
    }
    submit.set_disabled(true);
    spawn_local(async move {
        match api::send::<Value>("POST", "/api/admin/forecasting/seasons", &body).await {
            Ok(_) => {
                toast::success(created);
                super::stay::go("/predictions?tab=forecasting");
            }
            Err(_) => {
                submit.set_disabled(false);
                toast::error(failed);
            }
        }
    });
}
