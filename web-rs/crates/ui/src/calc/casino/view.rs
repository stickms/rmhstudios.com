//! What the four tables share on screen: the controls of the shared kit, the lobby, the room's header and the countdown.

use std::fmt::Write as _;

use serde_json::Value;

use super::{Game, Table, Time, baccarat, blackjack, holdem, roulette};
use crate::calc::html::esc;
use crate::i18n::use_t;
use crate::ui::button::DEFAULT;

/// `CoinIcon`.
pub fn coin(class: &str) -> String {
    [
        r##"<svg class=""##,
        class,
        r##"" viewBox="0 0 16 16" fill="none" aria-hidden="true"><circle cx="8" cy="8" r="7" fill="#F5A623" stroke="#D4920B" stroke-width="1"/><text x="8" y="11.5" text-anchor="middle" fill="#8B6914" font-size="9" font-weight="bold" font-family="sans-serif">R</text></svg>"##,
    ]
    .concat()
}

/// A lucide icon by its shapes.
pub fn icon(body: &str, class: &str) -> String {
    [
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" class=""#,
        class,
        r#"" aria-hidden="true">"#,
        body,
        "</svg>",
    ]
    .concat()
}

pub fn lucide(found: crate::icons::Icon, class: &str) -> String {
    icon(found.data().1, class)
}

/// The kit's button classes as React merges a caller's into them: the base without `drop`, with `add`.
pub fn cn(drop: &str, add: &str) -> String {
    let has = |list: &str, class: &str| list.split_ascii_whitespace().any(|c| c == class);
    let kept: Vec<&str> = DEFAULT.split_ascii_whitespace().filter(|class| !has(drop, class)).collect();
    let added = add.split_ascii_whitespace().filter(|class| !kept.contains(class));
    let mut out = String::with_capacity(DEFAULT.len() + add.len());
    for class in kept.iter().copied().chain(added) {
        out.push_str(class);
        out.push(' ');
    }
    out.pop();
    out
}

/// A `<button>`: `act` is what a press is told by, `inside` is markup.
pub fn button(act: &str, class: &str, extra: &str, inside: &str) -> String {
    [
        r#"<button type="button" data-press=""#,
        &esc(act),
        r#"" class=""#,
        class,
        r#"" "#,
        extra,
        ">",
        inside,
        "</button>",
    ]
    .concat()
}

/// The `Button` of the kit around a plain label.
pub fn label(text: &str) -> String {
    [r#"<span data-slot="button-label" class="contents">"#, &esc(text), "</span>"].concat()
}

pub fn off(disabled: bool) -> &'static str {
    if disabled { r#"disabled="""# } else { "" }
}

pub fn str<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}

pub fn num(value: &Value, key: &str) -> i64 {
    int(&value[key])
}

/// Coins, seats and counts are whole.
pub fn int(value: &Value) -> i64 {
    value.as_i64().unwrap_or_else(|| value.as_f64().unwrap_or_default() as i64)
}

pub fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value[key].as_array().map_or(&[], Vec::as_slice)
}

/// A card's suit sign and colour.
pub fn suit(card: &Value) -> (&'static str, &'static str) {
    match str(card, "suit") {
        "H" => ("\u{2665}", "text-casino-card-red"),
        "D" => ("\u{2666}", "text-casino-card-red"),
        "C" => ("\u{2663}", "text-casino-card-ink"),
        "S" => ("\u{2660}", "text-casino-card-ink"),
        _ => ("", ""),
    }
}

pub const BACK: &str =
    "rounded-site-sm border border-site-accent/40 bg-linear-to-br from-site-accent to-site-accent-hover";

/// A small card of Blackjack's and Hold'em's tables that turns over `delay` ms after it is dealt.
pub fn flip_card(card: &Value, small: bool, delay: usize, time: &Time, key: &str, ms: u32) -> String {
    let (width, text) = if small {
        ("w-7 h-10 sm:w-8 sm:h-11", "text-tiny sm:text-micro")
    } else {
        ("w-9 h-13 sm:w-10 sm:h-14", "text-caption sm:text-xs")
    };
    let (sign, colour) = suit(card);
    let mut out = String::new();
    let turned = if time.live { " rotate-y-180 cas-flip" } else { "" };
    let style = if time.live { format!(r#" style="--d:{delay}ms;--t:{ms}ms""#) } else { String::new() };
    let _ = write!(
        out,
        r#"<div data-key="{key}" class="{width} perspective-500 shrink-0"><div class="relative w-full h-full transition-transform duration-{ms} ease-out transform-3d{turned}"{style}><div class="absolute inset-0 backface-hidden {BACK}"></div><div class="absolute inset-0 backface-hidden rotate-y-180 rounded-site-sm border border-casino-card-edge flex flex-col items-center justify-center bg-casino-card"><span class="{text} font-bold text-casino-card-ink">{rank}</span><span class="{text} {colour}">{sign}</span></div></div></div>"#,
        rank = esc(str(card, "rank")),
    );
    out
}

pub fn card_back(small: bool) -> String {
    let width = if small { "w-7 h-10 sm:w-8 sm:h-11" } else { "w-9 h-13 sm:w-10 sm:h-14" };
    format!(r#"<div class="{width} {BACK} shrink-0"></div>"#)
}

/// A hand's total comes into sight once its last card has turned.
pub fn settles(time: &Time, delay: usize) -> String {
    if time.live { format!(r#" data-settle style="--d:{delay}ms""#) } else { String::new() }
}

pub fn avatar(player: &Value, class: &str) -> String {
    match player["avatarUrl"].as_str().filter(|url| !url.is_empty()) {
        Some(url) => format!(r#"<img src="{}" alt="" class="{class}">"#, esc(url)),
        None => String::new(),
    }
}

/// Players in the order of their seats.
pub fn by_seat(table: &Table) -> Vec<&Value> {
    let mut players: Vec<&Value> = table.store.list("players").iter().collect();
    players.sort_by_key(|p| num(p, "seatIndex"));
    players
}

pub fn quiet(text: &str, pulse: bool) -> String {
    let pulse = if pulse { " animate-pulse" } else { "" };
    format!(r#"<div class="text-center text-site-text-muted py-4"><p class="text-sm{pulse}">{}</p></div>"#, esc(text))
}

pub fn error_line(table: &Table) -> String {
    match table.store.get("error").as_str().filter(|e| !e.is_empty()) {
        Some(error) => format!(r#"<p role="alert" class="text-sm text-site-danger text-center">{}</p>"#, esc(error)),
        None => String::new(),
    }
}

/// `BettingCountdown`.
pub fn countdown(time: &Time) -> String {
    let Some(left) = time.betting else { return String::new() };
    let t = use_t("c-rmhcoins");
    let tone = if left <= 5 { "text-site-danger animate-pulse" } else { "text-site-accent" };
    format!(
        r#"<div class="text-center"><span class="text-sm text-site-text-muted">{}</span><span class="font-bold text-lg tabular-nums {tone}">{left}s</span></div>"#,
        esc(t.s("betting-closes-in", "Betting closes in "))
    )
}

/// A session table's two signed columns and its toggle (`*SessionStats`).
pub fn stats(table: &Table, title: &str, head: [&str; 5], rows: &str) -> String {
    let open = table.ui.stats;
    let chevron =
        lucide(if open { crate::icons::Icon::ChevronUp } else { crate::icons::Icon::ChevronDown }, "w-3.5 h-3.5");
    let mut out = [
        r#"<div class="overflow-hidden">"#,
        &button(
            "stats",
            "w-full flex items-center justify-between px-3 py-2 text-xs font-bold text-site-text-muted hover:text-site-text transition-colors",
            if open { r#"aria-expanded="true""# } else { r#"aria-expanded="false""# },
            &["<span>", &esc(title), "</span>", &chevron].concat(),
        ),
    ]
    .concat();
    if open {
        out += r#"<div class="px-3 pb-3 overflow-x-auto"><table class="w-full text-xs"><thead><tr class="text-site-text-muted border-b border-site-border">"#;
        for (i, column) in head.iter().enumerate() {
            let side = if i == 0 { "text-start" } else { "text-end" };
            let _ = write!(out, r#"<th class="{side} py-1 font-medium">{}</th>"#, esc(column));
        }
        out += &["</tr></thead><tbody>", rows, "</tbody></table></div>"].concat();
    }
    out + "</div>"
}

pub fn coins_cell(n: i64) -> String {
    format!(
        r#"<td class="text-end py-1"><span class="inline-flex items-center gap-0.5">{n}{}</span></td>"#,
        coin("w-2.5 h-2.5")
    )
}

pub fn net_cell(net: i64) -> String {
    let tone = match net {
        1.. => "text-site-success",
        ..=-1 => "text-site-danger",
        0 => "",
    };
    let plus = if net > 0 { "+" } else { "" };
    format!(r#"<td class="text-end py-1 font-bold {tone}" dir="ltr">{plus}{net}</td>"#)
}

// ── Connecting, lobby and room ──────────────────────────────────

pub fn game(table: &Table, coins: i64, time: &Time) -> String {
    let t = use_t("c-rmhcoins");
    let status = table.store.text("connectionStatus");
    if status == "connecting" {
        let words = esc(t.s("connecting", "Connecting..."));
        return format!(
            r#"<div class="flex items-center justify-center py-12"><span class="inline-block shrink-0 align-middle animate-spin motion-reduce:animate-none rounded-full border-2 border-current border-t-transparent opacity-80 text-site-accent" style="width:24px;height:24px" role="status" aria-label="{words}"></span><span aria-hidden="true" class="ms-2 text-sm text-site-text-muted">{words}</span></div>"#
        );
    }
    if status == "error" {
        return format!(
            r#"<div class="text-center py-12"><p role="alert" class="text-sm text-site-danger">{}</p></div>"#,
            esc(t.s("failed-to-connect", "Failed to connect. Please try again."))
        );
    }
    let tone = if status == "connected" { "text-site-success" } else { "text-casino-card-red" };
    // Said as well as coloured: a state is never told by colour alone.
    let said = if status == "connected" {
        String::new()
    } else {
        format!(
            r#"<span data-said class="text-micro text-site-text-muted">{}</span>"#,
            esc(t.s("connecting", "Connecting..."))
        )
    };
    let dot = |extra: &str| lucide(crate::icons::Icon::Circle, &format!("h-3 w-3 fill-current{extra} {tone}"));

    if !table.seated() {
        let title = match table.game {
            Game::Blackjack => t.s("blackjack-rooms", "Blackjack Rooms"),
            Game::Holdem => t.s("texas-holdem-rooms", "Texas Hold'em Rooms"),
            Game::Baccarat => t.s("baccarat-rooms", "Baccarat Rooms"),
            Game::Roulette => t.s("roulette-rooms", "Roulette Rooms"),
        };
        let error = match table.game {
            Game::Holdem => table.store.get("error").as_str().filter(|e| !e.is_empty()),
            _ => None,
        };
        let error = error.map_or_else(String::new, |error| {
            format!(r#"<p role="alert" class="text-sm text-site-danger text-center mt-3">{}</p>"#, esc(error))
        });
        return format!(
            r#"<div class="flex flex-col gap-4 py-4 sm:py-6"><div class="flex items-center justify-between"><h3 class="text-sm font-bold text-site-text">{}</h3>{said}{}</div><div class="max-w-125 mx-auto w-full">{}{error}</div></div>"#,
            esc(title),
            dot(""),
            lobby(table, coins),
        );
    }

    let room = table.store.get("roomInfo");
    let seats = format!("{}/{}", table.store.list("players").len(), num(room, "maxPlayers"));
    let count =
        |text: &str| format!(r#"<span class="text-micro sm:text-xs text-site-text-muted" dir="ltr">{text}</span>"#);
    let mut right = String::new();
    let code = str(room, "joinCode");
    if !code.is_empty() {
        right += &invite(code);
    }
    if table.game == Game::Holdem {
        right += &count(&format!("{}/{}", num(room, "smallBlind"), num(room, "bigBlind")));
    }
    right += &count(&seats);
    right += &said;
    right += &dot(" shrink-0");
    let header = [
        r#"<div class="flex items-center justify-between gap-2 min-w-0"><div class="flex items-center gap-2 min-w-0">"#,
        &button(
            "leave",
            "shrink-0 min-h-8 px-2 text-xs text-site-text-muted hover:text-site-text transition-colors",
            "",
            &["\u{2190} ", &esc(t.s("leave", "Leave"))].concat(),
        ),
        r#"<h3 class="text-sm font-bold text-site-text truncate">"#,
        &esc(str(room, "name")),
        r#"</h3></div><div class="flex items-center gap-1.5 sm:gap-2 shrink-0">"#,
        &right,
        "</div></div>",
    ]
    .concat();

    let play = |part: String| format!(r#"<div data-key="table" class="flex-1 min-w-0 p-3 sm:p-5">{part}</div>"#);
    let side = |part: String| format!(r#"<div class="p-3 sm:p-4">{part}</div>"#);
    let body = match table.game {
        Game::Blackjack => [
            play(blackjack::felt(table, time)),
            format!(
                r#"<div data-key="side" class="w-full @3xl:w-80 shrink-0 flex flex-col gap-3">{}{}</div>"#,
                side(blackjack::controls(table, coins, time)),
                blackjack::session(table),
            ),
        ]
        .concat(),
        Game::Holdem => [
            play(holdem::felt(table, time)),
            format!(
                r#"<div data-key="side" class="w-full @3xl:w-80 shrink-0 flex flex-col gap-3">{}{}</div>"#,
                side(holdem::controls(table, time)),
                holdem::session(table),
            ),
        ]
        .concat(),
        Game::Baccarat => [
            play(baccarat::felt(table, time)),
            format!(
                r#"<div data-key="side" class="w-full @3xl:w-80 shrink-0 p-3 sm:p-4">{}</div>"#,
                baccarat::controls(table, coins, time)
            ),
        ]
        .concat(),
        Game::Roulette => [
            play(roulette::felt(table)),
            format!(
                r#"<div data-key="side" class="w-full @3xl:w-80 shrink-0 p-3 sm:p-4">{}</div>"#,
                roulette::controls(table, coins, time)
            ),
        ]
        .concat(),
    };
    format!(
        r#"<div class="@container flex flex-col gap-4 py-4 sm:py-6">{header}<div class="w-full flex flex-col @3xl:flex-row @3xl:items-start gap-4">{body}</div></div>"#
    )
}

/// `TableInvite`. A self-excluded member is not drawn this page at all.
fn invite(code: &str) -> String {
    let t = use_t("c-rmhcoins");
    let words = esc(t.s("copy-invite-link", "Copy invite link"));
    format!(
        r#"<span class="flex items-center gap-1 text-micro text-site-text-muted sm:text-xs"><span class="hidden sm:inline">{}</span><span class="font-mono font-bold text-site-accent" dir="ltr">{}</span><button type="button" data-invite="{}" class="inline-flex size-9 pointer-coarse:size-11 items-center justify-center rounded-site hover:bg-site-bg-subtle" aria-label="{words}" title="{words}">{}</button></span>"#,
        esc(t.s("code-label", "Code:")),
        esc(code),
        esc(code),
        lucide(crate::icons::Icon::Link2, "size-4"),
    )
}

const FIELD: &str = "surface-field border rounded-site-sm px-3 py-2 text-site-text text-sm focus:outline-none focus:ring-2 focus:ring-site-accent/40";

fn option(value: i64, chosen: i64, shown: &str) -> String {
    let selected = if value == chosen { r#" selected="""# } else { "" };
    format!(r#"<option value="{value}"{selected}>{shown}</option>"#)
}

fn select(name: &str, label: &str, options: &str) -> String {
    format!(
        r#"<div class="flex flex-col gap-1"><label class="text-xs text-site-text-muted" for="cas-{name}">{label}</label><select id="cas-{name}" data-slot="select" data-field="{name}" class="{FIELD} min-h-11">{options}</select></div>"#
    )
}

/// The five lines of `<Game>Lobby.tsx`: join by code, a new room, the rooms.
fn lobby(table: &Table, coins: i64) -> String {
    let t = use_t("c-rmhcoins");
    let ui = &table.ui;
    let holdem = table.game == Game::Holdem;
    let accent = cn(
        "gap-2 bg-site-surface text-site-text hover:bg-site-bg-subtle font-medium",
        "gap-2 bg-site-accent hover:bg-site-accent-hover text-site-accent-fg font-bold rounded-site-sm",
    );
    let wide = cn(
        "shrink-0 bg-site-surface text-site-text hover:bg-site-bg-subtle font-medium",
        "flex-1 bg-site-accent hover:bg-site-accent-hover text-site-accent-fg font-bold rounded-site-sm",
    );
    let join_off = off(ui.join_code.trim().is_empty());
    let mut out = format!(
        r#"<div class="flex flex-col gap-3"><div class="flex gap-2"><input aria-label="{}" type="text" data-field="code" placeholder="{}" value="{}" maxlength="5" autocomplete="off" class="{FIELD} flex-1 font-mono uppercase">{}</div>"#,
        esc(t.s("field-join-code", "Join code")),
        esc(t.s("join-code-placeholder", "Join code...")),
        esc(&ui.join_code),
        button("join-code", &accent, join_off, &label(t.s("join", "Join"))),
    );

    if ui.creating {
        let form = &ui.form;
        let (name_label, name_hint) = if holdem {
            (t.s("field-table-name", "Table name"), t.s("table-name-placeholder", "Table name (optional)"))
        } else {
            (t.s("field-room-name", "Room name"), t.s("room-name-placeholder", "Room name (optional)"))
        };
        let most = if matches!(table.game, Game::Baccarat | Game::Roulette) { 10 } else { 6 };
        let players: String = (2..=most).map(|n| option(n, form.max_players, &n.to_string())).collect();
        let (public, unlisted) = match table.game {
            Game::Baccarat => (t.s("public", "Public"), t.s("unlisted", "Unlisted")),
            _ => (t.s("privacy-public", "Public"), t.s("privacy-unlisted", "Unlisted")),
        };
        let privacy =
            [option(0, i64::from(form.unlisted), public), option(1, i64::from(form.unlisted), unlisted)].concat();
        let mut fields = select("max", &esc(t.s("max-players", "Max players")), &players);
        if holdem {
            let blinds: String =
                [1, 5, 10, 25, 50].iter().map(|&n| option(n, form.small_blind, &format!("{n}/{}", n * 2))).collect();
            fields += &select("blind", &esc(t.s("small-blind", "Small blind")), &blinds);
            let buy_in = esc(t.s("buy-in", "Buy-in"));
            let _ = write!(
                fields,
                r#"<div class="flex flex-col gap-1"><label class="text-xs text-site-text-muted" for="cas-buyin">{buy_in}</label><input id="cas-buyin" data-field="buyin" type="number" dir="ltr" inputmode="numeric" min="{}" value="{}" class="{FIELD} min-h-11"></div>"#,
                form.small_blind * 2,
                form.buy_in,
            );
        }
        fields += &select("privacy", &esc(t.s("privacy", "Privacy")), &privacy);
        let short = holdem && coins < form.buy_in;
        let warning = if short {
            let words = t.with("not-enough-coins", "Not enough coins (need {{buyIn}})", &[("buyIn", &form.buy_in)]);
            format!(r#"<p class="text-xs text-site-danger">{}</p>"#, esc(&words))
        } else {
            String::new()
        };
        let confirm = if holdem { t.s("create-table", "Create Table") } else { t.s("create", "Create") };
        let cancel = cn("shrink-0", "flex-1 rounded-site-sm");
        let _ = write!(
            out,
            r#"<div data-key="form" class="rule-section flex flex-col gap-2"><input aria-label="{}" type="text" data-field="name" placeholder="{}" value="{}" maxlength="30" class="{FIELD} w-full"><div class="grid grid-cols-2 gap-2">{fields}</div>{warning}<div class="flex gap-2">{}{}</div></div>"#,
            esc(name_label),
            esc(name_hint),
            esc(&form.name),
            button("create", &wide, off(short), &label(confirm)),
            button("create-cancel", &cancel, "", &label(t.s("cancel", "Cancel"))),
        );
    } else {
        let create = if holdem { t.s("create-table", "Create Table") } else { t.s("create-room", "Create Room") };
        let refresh = cn(
            "h-9 px-4 pointer-coarse:h-11 has-[>svg]:px-3 text-site-text",
            "size-9 pointer-coarse:size-11 text-site-text-muted hover:text-site-text",
        );
        let plus = lucide(crate::icons::Icon::Plus, "w-4 h-4 mr-1");
        let gap = if holdem { " " } else { "" };
        let words = esc(t.s("refresh", "Refresh"));
        let _ = write!(
            out,
            r#"<div data-key="new" class="flex gap-2">{}{}</div>"#,
            button("create-open", &wide, "", &[&plus, gap, &esc(create)].concat()),
            button(
                "refresh",
                &refresh,
                &format!(r#"aria-label="{words}" data-own-words="aria-label""#),
                &lucide(crate::icons::Icon::RefreshCw, "w-4 h-4")
            ),
        );
    }

    let rooms = table.store.list("roomList");
    if rooms.is_empty() {
        let words = if holdem {
            t.s("no-tables", "No tables yet. Create one to start playing!")
        } else {
            t.s("no-rooms", "No rooms yet. Create one to start playing!")
        };
        let _ = write!(
            out,
            r#"<div class="text-center py-8"><p class="text-sm text-site-text-muted">{}</p></div>"#,
            esc(words)
        );
    } else {
        out += r#"<div data-key="rooms" class="flex flex-col gap-2">"#;
        for room in rooms {
            out += &row(table.game, room);
        }
        out += "</div>";
    }
    out + "</div>"
}

fn row(game: Game, room: &Value) -> String {
    let t = use_t("c-rmhcoins");
    let (players, max) = (num(room, "playerCount"), num(room, "maxPlayers"));
    let full = players >= max;
    let owner = str(room, "ownerName");
    let host = match game {
        Game::Holdem => {
            format!("{}: {}/{}", esc(t.s("blinds", "Blinds")), num(room, "smallBlind"), num(room, "bigBlind"))
        }
        Game::Baccarat => esc(&t.with("hosted-by-baccarat-lobby", "hosted by {{name}}", &[("name", &owner)])),
        _ => esc(&t.with("hosted-by", "hosted by {{ownerName}}", &[("ownerName", &owner)])),
    };
    let progress = if room["inProgress"] == true {
        format!(r#"<span class="ml-1.5 text-site-accent">{}</span>"#, esc(t.s("in-progress", "In progress")))
    } else {
        String::new()
    };
    let tone = if full { "text-site-danger" } else { "text-site-text" };
    let inside = format!(
        r#"<div class="flex flex-col gap-0.5"><span class="text-sm font-bold text-site-text">{}</span><span class="text-xs text-site-text-muted">{host}{progress}</span></div><div class="flex items-center gap-1.5">{}<span class="text-sm font-bold {tone}" dir="ltr">{players}/{max}</span></div>"#,
        esc(str(room, "name")),
        lucide(crate::icons::Icon::Users, "w-3.5 h-3.5 text-site-text-muted"),
    );
    button(
        &format!("join:{}", str(room, "roomId")),
        "row-hover flex items-center justify-between border-b border-site-border py-3 transition-colors text-start disabled:opacity-50 disabled:cursor-not-allowed",
        &[r#"data-key=""#, &esc(str(room, "roomId")), "\" ", off(full)].concat(),
        &inside,
    )
}
