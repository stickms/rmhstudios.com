//! What the card pages share: the frame they are drawn in, the words their presses carry and a card with its buttons
//! (`SellCard.tsx`, `UnpackCard.tsx`, `market-errors.ts`, `trade-errors.ts`, `gems-errors.ts`). What a press sends is in
//! the element's attributes; `browser/cards.rs` sends it, once, and reads the page's part again.

use leptos::prelude::*;
use serde_json::{Map, Value, json};

use super::steam::{self, Frame, Sub};
use crate::calc::cards::{PRICE_MAX, PRICE_MIN};
use crate::i18n::{T, use_t};
use crate::ui::{Size, Variant};

pub const SHEET: &str = concat!(include_str!("../../sheets/steam.css"), include_str!("../../sheets/cards.css"));

pub fn community(path: &str, title: Option<&str>, pending: u32, body: AnyView) -> AnyView {
    steam::frame(Frame { path, title, sub: Sub::Community, pending, class: "cx" }, body)
}

pub fn primary() -> String {
    Variant::Primary.class(Size::Default).to_string()
}

pub fn plain() -> String {
    Variant::Default.class(Size::Default).to_string()
}

/// A counted phrase whose number React names `{{n}}`.
pub fn counted(t: T, key: &str, one: &'static str, other: &'static str, n: i64) -> String {
    t.count(key, one, other, n.unsigned_abs() as usize).replace("{{n}}", &n.to_string())
}

/// The words for each refusal the market's API gives.
pub fn market_codes() -> String {
    let t = use_t("common");
    let gone = t.s("steam-market-err-gone", "That listing is no longer available.");
    json!({
        "INSUFFICIENT_COINS": t.s("steam-market-err-coins", "You do not have enough coins."),
        "NOT_AVAILABLE": gone,
        "NOT_FOUND": gone,
        "SELF_BUY": t.s("steam-market-err-self", "You cannot buy your own listing."),
        "NOT_OWNED": t.s("steam-market-err-owned", "You do not hold that card."),
        "BAD_PRICE": t.s("steam-market-err-price", "Price must be between 10 and 5000 coins."),
        "FAR_ABOVE_MARKET": t.s("steam-market-err-far", "That price is far above recent sales of this card."),
        "TOO_MANY_LISTINGS": t.s("steam-market-err-many", "You have too many active listings."),
        "ACCOUNT_TOO_NEW": t.s("steam-market-err-new", "Your account must be 7 days old before you can sell."),
        "LEVEL_TOO_LOW": t.s("steam-market-err-level", "You must be level 3 or higher to sell."),
        "TOO_MANY_ORDERS": t.s("steam-market-err-orders", "You have too many open buy orders."),
        "ALREADY_ORDERED": t.s("steam-market-err-ordered", "You already have a buy order for this card."),
    })
    .to_string()
}

pub fn market_fail() -> &'static str {
    let t = use_t("common");
    t.s("steam-market-err", "Something went wrong. Try again.")
}

pub fn gems_codes() -> String {
    let t = use_t("common");
    let bad = t.s("steam-gems-err-bad", "That is not possible.");
    json!({
        "INSUFFICIENT_GEMS": t.s("steam-gems-err-gems", "You need 100 gems for a booster pack."),
        "INSUFFICIENT_COINS": t.s("steam-gems-err-coins", "You do not have enough coins."),
        "NOT_ENOUGH": t.s("steam-gems-err-held", "You do not hold that many of that card."),
        "BAD_INPUT": bad,
        "NOT_FOUND": bad,
    })
    .to_string()
}

pub fn gems_fail() -> &'static str {
    let t = use_t("common");
    t.s("steam-gems-err", "Something went wrong. Try again.")
}

pub fn trade_codes() -> String {
    let t = use_t("common");
    let gone = t.s("steam-trade-err-gone", "That offer is no longer available.");
    json!({
        "MISSING_CARDS": t.s("steam-trade-err-missing", "One of you no longer holds those cards."),
        "NOT_FRIENDS": t.s("steam-trade-err-friends", "You can only trade with someone you follow or who follows you."),
        "TOO_MANY_PENDING": t.s("steam-trade-err-pending", "You have too many pending offers."),
        "EXPIRED": t.s("steam-trade-err-expired", "That offer has expired."),
        "NOT_AVAILABLE": gone,
        "NOT_FOUND": gone,
        "FORBIDDEN": gone,
        "BAD_OFFER": t.s("steam-trade-err-bad", "That offer is not valid."),
    })
    .to_string()
}

pub fn trade_fail() -> &'static str {
    let t = use_t("common");
    t.s("steam-trade-err", "Something went wrong. Try again.")
}

/// The plural forms of "You receive {{n}} coins", for the browser to pick from as the price is typed.
fn receive_forms(t: T) -> String {
    let other = t.s("steam-market-receive", "You receive {{n}} coins");
    let mut forms = Map::new();
    for form in ["zero", "one", "two", "few", "many", "other"] {
        let own = t.own(&["steam-market-receive_", form].concat()).unwrap_or(
            if form == "one" && t.own("steam-market-receive").is_none() { "You receive {{n}} coin" } else { other },
        );
        forms.insert(form.to_owned(), Value::String(own.to_owned()));
    }
    Value::Object(forms).to_string()
}

/// Sell one card: a price, what the seller keeps after the burned fee, and List.
pub fn sell(game: &str, index: i64, foil: bool) -> AnyView {
    let t = use_t("games-hub");
    let body = json!({"gameId": game, "cardIndex": index, "foil": foil}).to_string();
    let range = t
        .count("steam-market-range", "{{min}} to {{max}} coin", "{{min}} to {{max}} coins", PRICE_MAX as usize)
        .replace("{{min}}", &PRICE_MIN.to_string())
        .replace("{{max}}", &PRICE_MAX.to_string());
    let ask = t.s("steam-market-ask", "Asking price in coins");
    let shown = range.clone();
    view! {
        <div class="cx-two">
            <button type="button" data-slot="button" class=plain() data-unfold="">
                {t.s("steam-market-sell", "Sell")}
            </button>
            <form
                class="cx-fold"
                hidden=true
                novalidate=""
                data-post="/api/games/market/list"
                data-body=body
                data-price="priceCoins"
                data-wait="15000"
                data-codes=market_codes()
                data-fail=market_fail()
                data-ok=t.s("steam-market-listed", "Listed on the Community Market.")
                data-range=range
                data-receive=receive_forms(t)
            >
                <label>
                    <span class="mq-sr">{ask}</span>
                    <input
                        class="cx-field"
                        type="number"
                        inputmode="numeric"
                        name="price"
                        min=PRICE_MIN
                        max=PRICE_MAX
                        step="1"
                        placeholder=t.s("steam-market-ask-ph", "Price")
                    />
                </label>
                <span class="mq-note" data-note="">{shown}</span>
                <span class="cx-row">
                    <button type="submit" data-slot="button" class=primary() disabled=true>
                        {t.s("steam-market-list", "List")}
                    </button>
                    <button type="button" data-slot="button" class=plain() data-fold="">
                        {t.s("steam-market-cancel", "Cancel")}
                    </button>
                </span>
            </form>
        </div>
    }
    .into_any()
}

/// Turn one card into gems. Two presses, because the card is destroyed.
pub fn unpack(game: &str, index: i64, foil: bool) -> AnyView {
    let t = use_t("games-hub");
    let gems = if foil { 40 } else { 10 };
    let body = json!({"gameId": game, "cardIndex": index, "foil": foil, "qty": 1}).to_string();
    view! {
        <div class="cx-two">
            <button type="button" data-slot="button" class=plain() data-unfold="">
                {t.s("steam-gems-unpack", "Gems")}
            </button>
            <div class="cx-fold cx-row" hidden=true>
                <button
                    type="button"
                    data-slot="button"
                    class=primary()
                    data-post="/api/games/gems/unpack"
                    data-body=body
                    data-wait="15000"
                    data-codes=gems_codes()
                    data-fail=gems_fail()
                    data-fold-after=""
                    data-ok=counted(t, "steam-gems-unpacked", "Turned into {{n}} gem.", "Turned into {{n}} gems.", gems)
                >
                    {counted(t, "steam-gems-confirm", "+{{n}} gem", "+{{n}} gems", gems)}
                </button>
                <button type="button" data-slot="button" class=plain() data-fold="">
                    {t.s("steam-market-cancel", "Cancel")}
                </button>
            </div>
        </div>
    }
    .into_any()
}
