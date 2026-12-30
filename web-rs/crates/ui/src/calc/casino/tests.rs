use leptos::prelude::*;
use serde_json::{Map, Value, json};

use super::lock::Lock;
use super::{Game, Table, Time, js_int};
use crate::i18n::Locale;

fn owned(run: impl FnOnce()) {
    Owner::new().with(|| {
        provide_context(Locale::ENGLISH);
        run();
    });
}

fn unescape(text: &str) -> String {
    text.replace("&#x27;", "'")
        .replace("&#39;", "'")
        .replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

const KEPT: [&str; 13] = [
    "class",
    "disabled",
    "type",
    "value",
    "placeholder",
    "min",
    "max",
    "maxLength",
    "maxlength",
    "aria-label",
    "aria-pressed",
    "title",
    "selected",
];

/// The `canonical` of the Vitest file. What only Rust says is marked: `data-said` an element, `data-own-words` the
/// attributes named.
fn canonical(html: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut text = String::new();
    // How deep inside an element that is left out, or an icon.
    let mut skipping = 0usize;
    let mut rest = html;
    while !rest.is_empty() {
        let Some(at) = rest.find('<') else {
            text.push_str(rest);
            break;
        };
        text.push_str(&rest[..at]);
        let end = at + tag_end(&rest[at..]);
        let tag = &rest[at..end];
        rest = &rest[end..];
        let closing = tag.starts_with("</");
        let name: String =
            tag.trim_start_matches(['<', '/']).chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
        if skipping > 0 {
            text.clear();
            if closing {
                skipping -= 1;
                if skipping == 0 && name == "svg" {
                    out.push("icon".into());
                    out.push("/icon".into());
                }
            } else if !tag.ends_with("/>") && !matches!(name.as_str(), "img" | "input" | "br") {
                skipping += 1;
            }
            continue;
        }
        let said = unescape(&text).split_whitespace().collect::<Vec<_>>().join(" ");
        if !said.is_empty() {
            out.push(said);
        }
        text.clear();
        if closing {
            out.push(format!("/{name}"));
            continue;
        }
        let attributes = attributes(&tag[name.len() + 1..]);
        if name == "svg" || attributes.iter().any(|(n, _)| n == "data-said") {
            skipping = 1;
            continue;
        }
        let own = attributes.iter().find(|(n, _)| n == "data-own-words").map(|(_, v)| v.clone()).unwrap_or_default();
        let mut kept: Vec<String> = Vec::new();
        for (attribute, value) in &attributes {
            // Ours say they are buttons; React's leave it unsaid, and no form is around them.
            if name == "button" && attribute == "type" {
                continue;
            }
            if !(KEPT.contains(&attribute.as_str()) || attribute == "src") || own.split(' ').any(|o| o == attribute) {
                continue;
            }
            let mut value = unescape(value);
            if attribute == "class" {
                let mut classes: Vec<&str> = value.split_whitespace().collect();
                classes.sort_unstable();
                value = classes.join(" ");
                if value.is_empty() {
                    continue;
                }
            }
            kept.push(format!("{}={value}", attribute.to_lowercase()));
        }
        kept.sort();
        kept.insert(0, name.clone());
        out.push(kept.join("|"));
        if tag.ends_with("/>") || matches!(name.as_str(), "img" | "input" | "br") {
            out.push(format!("/{name}"));
        }
    }
    let said = unescape(&text).split_whitespace().collect::<Vec<_>>().join(" ");
    if !said.is_empty() {
        out.push(said);
    }
    out.join("\n")
}

/// Where the tag that `from` begins with ends: a `>` inside a quoted value is not it.
fn tag_end(from: &str) -> usize {
    let mut quoted = false;
    for (i, c) in from.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '>' if !quoted => return i + 1,
            _ => {}
        }
    }
    from.len()
}

fn attributes(mut from: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    loop {
        from = from.trim_start();
        let name: String = from.chars().take_while(|c| !c.is_whitespace() && !"=/>".contains(*c)).collect();
        if name.is_empty() {
            break;
        }
        from = &from[name.len()..];
        let mut value = String::new();
        if let Some(quoted) = from.strip_prefix("=\"") {
            let end = quoted.find('"').unwrap_or(quoted.len());
            value = quoted[..end].to_owned();
            from = &quoted[(end + 1).min(quoted.len())..];
        }
        out.push((name, value));
    }
    out
}

/// The buttons of a screen: what each is told by, and whether it can be pressed.
fn buttons(html: &str) -> Vec<(Option<String>, bool)> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(at) = rest.find("<button") {
        let end = at + tag_end(&rest[at..]);
        let tag = &rest[at..end];
        let attributes = attributes(&tag[7..]);
        let act = attributes.iter().find(|(n, _)| n == "data-press").map(|(_, v)| unescape(v));
        out.push((act, attributes.iter().any(|(n, _)| n == "disabled")));
        rest = &rest[end..];
    }
    out
}

fn hash(text: &str) -> String {
    let hash = text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("{hash:016x}")
}

/// The invite button is the kit's `CopyButton` there.
fn without_invite(html: &str) -> String {
    let Some(at) = html.find("<button type=\"button\" data-invite") else { return html.to_owned() };
    let Some(end) = html[at..].find("</button>") else { return html.to_owned() };
    [&html[..at], "<copy-invite></copy-invite>", &html[at + end + 9..]].concat()
}

fn json_of(map: &Map<String, Value>) -> String {
    Value::Object(map.clone()).to_string()
}

fn sends(table: &Table, html: &str, coins: i64) -> String {
    buttons(html)
        .into_iter()
        .map(|(act, disabled)| match act {
            Some(act) if !disabled => {
                let sent = table.clone().press(&act, coins);
                let sent: Vec<Value> = sent
                    .into_iter()
                    .map(|(event, body)| json!([format!("{}:{event}", table.game.prefix()), body]))
                    .collect();
                Value::Array(sent).to_string()
            }
            _ => "-".into(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Every step of every sequence: the same store, the same screen, the same messages for every press.
#[test]
fn replays_react() {
    let traces: Value = serde_json::from_str(include_str!("casino-traces.json")).expect("the traces are JSON");
    let dump = std::env::var("CASINO_TRACES").ok();
    owned(|| {
        let mut steps = 0;
        let mut wrong: Vec<String> = Vec::new();
        for (name, seeds) in traces["tables"].as_object().expect("games") {
            let game = Game::of(name).expect("a game");
            for (seed, run) in seeds.as_array().expect("seeds").iter().enumerate() {
                let mut table = Table::new(game);
                table.store.set("connectionStatus", if seed % 8 == 7 { "reconnecting" } else { "connected" });
                table.store.set("myUserId", "me");
                for (step, at) in run.as_array().expect("steps").iter().enumerate() {
                    let event = at["event"].as_str().expect("an event");
                    let event = event.split(':').nth(1).expect("a name");
                    if event == "stage" {
                        table.store.stage(at["data"].clone());
                    } else {
                        table.store.heard(event, &at["data"]);
                    }
                    let coins = at["coins"].as_i64().expect("coins");
                    // The React screen is mounted anew for each look, so it has only its first state of its own.
                    table.ui = Default::default();
                    let html = table.view(coins, &Time::default());
                    let sent = sends(&table, &without_invite(&html), coins);
                    let screen = canonical(&without_invite(&html));
                    let state = json_of(&table.store.data);
                    let id = format!("{name}-{seed}-{step}");
                    if let Some(folder) = &dump {
                        let all = format!("{state}\n\n{screen}\n\n{sent}\n");
                        std::fs::write(format!("{folder}/{id}.rs.txt"), all).expect("a writable folder");
                    }
                    steps += 1;
                    for (what, got) in [("state", &state), ("screen", &screen), ("sends", &sent)] {
                        if at[what] != hash(got) {
                            wrong.push(format!("{id} {what}"));
                        }
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{} of {steps} steps differ: {:?}", wrong.len(), &wrong[..wrong.len().min(20)]);
        assert!(steps > 500);
    });
}

fn blackjack(phase: &str, seat: Value) -> Table {
    let mut table = Table::new(Game::Blackjack);
    table.store.set("myUserId", "me");
    table.store.heard("room_joined", &json!({"roomId": "r", "name": "T", "maxPlayers": 6, "joinCode": ""}));
    table.store.set("tablePhase", phase);
    table.store.set("players", vec![seat]);
    table.store.set("currentTurnUserId", "me");
    table
}

#[test]
fn a_press_waits_for_its_answer() {
    let seat = json!({"userId": "me", "status": "waiting", "bet": 0});
    let mut table = blackjack("betting", seat);
    let mut lock = Lock::default();
    assert!(lock.send("place_bet", &table, 0.0));
    assert!(!lock.send("place_bet", &table, 500.0), "a second press");
    // Another's bet is not the answer to this one.
    let mut players = table.store.list("players").to_vec();
    players.push(json!({"userId": "u2", "status": "betting", "bet": 5}));
    table.store.set("players", players);
    assert!(!lock.send("place_bet", &table, 900.0));
    table.store.set("players", vec![json!({"userId": "me", "status": "betting", "bet": 5})]);
    assert!(lock.send("place_bet", &table, 1000.0), "answered");

    let mut lock = Lock::default();
    assert!(lock.send("join_room", &table, 0.0));
    assert!(!lock.send("join_room", &table, 100.0));
    assert!(!lock.send("create_room", &table, 100.0), "one buy-in at a time");
    lock.release();
    assert!(lock.send("join_room", &table, 200.0));
    assert!(lock.send("join_room", &table, 200.0 + super::lock::PATIENCE_MS));
    // Lobby and chips are not held.
    assert!(lock.send("list_rooms", &table, 201.0));
    let board = Table::new(Game::Roulette);
    assert!(lock.send("place_bet", &board, 0.0) && lock.send("place_bet", &board, 1.0));
}

#[test]
fn a_room_is_made_as_the_form_says() {
    owned(|| {
        let mut table = Table::new(Game::Holdem);
        table.press("create-open", 100);
        assert!(table.view(100, &Time::default()).contains("Not enough coins (need 200)"));
        assert!(table.press("create", 100).is_empty(), "too few coins to buy in");
        table.ui.form.name = "  Night ".into();
        assert_eq!(
            table.press("create", 200),
            [(
                "create_room",
                json!({"name": "Night", "maxPlayers": 6, "smallBlind": 5, "buyIn": 200, "privacy": "public"})
            )]
        );
        assert!(!table.ui.creating);
        let mut table = Table::new(Game::Roulette);
        table.ui.form.unlisted = true;
        table.ui.form.max_players = 10;
        assert_eq!(table.press("create", 0), [("create_room", json!({"maxPlayers": 10, "privacy": "unlisted"}))]);
        table.ui.join_code = " ab1 ".into();
        assert_eq!(table.press("join-code", 0), [("join_room", json!({"joinCode": "AB1"}))]);
        assert!(table.press("join-code", 0).is_empty());
    });
}

#[test]
fn what_the_reader_holds_goes_with_the_round() {
    let mut table = Table::new(Game::Baccarat);
    table.heard("room_joined", &json!({"roomId": "r"}));
    table.heard("betting_phase", &json!({"countdown": 10, "roundNumber": 1}));
    assert_eq!(table.press("lay:tie", 8), [("place_bet", json!({"type": "tie", "amount": 5}))]);
    assert_eq!(table.press("lay:tie", 8), [("place_bet", json!({"type": "tie", "amount": 3}))]);
    assert!(table.press("lay:tie", 8).is_empty(), "nothing left");
    table.heard("card_reveal", &json!({"target": "player", "cardIndex": 0, "card": {"rank": "5", "suit": "H"}}));
    assert_eq!(table.ui.local[2], 8, "kept through the deal, for the result");
    table.heard("betting_phase", &json!({"countdown": 10, "roundNumber": 2}));
    assert_eq!(table.ui.local, [0; 7]);
    table.heard("room_left", &Value::Null);
    assert_eq!(table.ui, Default::default());
}

#[test]
fn cards_read_as_the_tables_read_them() {
    let cards = |ranks: &[(&str, &str)]| -> Vec<Value> {
        ranks.iter().map(|(rank, suit)| json!({"rank": rank, "suit": suit})).collect()
    };
    let best = |ranks: &[(&str, &str)]| {
        let cards = cards(ranks);
        super::holdem::best(&cards.iter().collect::<Vec<_>>())
    };
    assert_eq!(best(&[("A", "H"), ("2", "S"), ("3", "H"), ("4", "H"), ("5", "H")]), 4, "the wheel");
    assert_eq!(best(&[("A", "H"), ("2", "H"), ("3", "H"), ("4", "H"), ("5", "H")]), 8);
    assert_eq!(best(&[("A", "H"), ("K", "H"), ("Q", "H"), ("J", "H"), ("10", "H"), ("2", "C"), ("2", "D")]), 9);
    assert_eq!(best(&[("9", "H"), ("9", "S"), ("9", "C"), ("4", "H"), ("4", "D"), ("K", "D"), ("2", "D")]), 6);
    assert_eq!(best(&[("9", "H"), ("9", "S"), ("4", "C"), ("4", "H"), ("K", "D")]), 2);
    let hand = cards(&[("A", "H"), ("6", "S")]);
    assert_eq!(super::blackjack::format_hand(&hand), "soft 17");
    assert_eq!(super::blackjack::stake("", 100), 1);
    assert_eq!(super::blackjack::stake("-4", 100), 1);
    assert_eq!(super::blackjack::stake("12.9x", 100), 12);
    assert_eq!(super::blackjack::stake("900", 30), 30);
    assert_eq!(super::blackjack::stake("5", 0), 1);
    assert_eq!(js_int("abc"), None);
}

/// The ball falls here as it does there, step for step.
#[test]
fn the_ball_falls_as_in_react() {
    let traces: Value = serde_json::from_str(include_str!("casino-traces.json")).expect("the traces are JSON");
    let falls = traces["plinko"].as_array().expect("falls");
    assert!(falls.len() > 300);
    for fall in falls {
        let x = fall[0].as_f64().expect("a start");
        let got = super::plinko::fall(x);
        assert_eq!(json!([got.0, got.1]), json!([fall[1], fall[2]]), "from {x}");
    }
}

#[test]
fn a_drop_is_asked_for_once_and_within_the_balance() {
    let mut state = super::plinko::State::default();
    assert_eq!(state.drop_ball(10), None, "no bin");
    state.bin = Some(2);
    state.typed = "50".into();
    assert_eq!(state.drop_ball(10), Some((2, 10)));
    assert_eq!(state.drop_ball(10), None, "a second press");
    let mut state = super::plinko::State { bin: Some(0), ..Default::default() };
    assert_eq!(state.drop_ball(0), None, "no coins");
    state.typed = "-3".into();
    assert_eq!(state.drop_ball(5), Some((0, 1)));
    let mut state = super::plinko::State { bin: Some(0), dropping: true, ..Default::default() };
    assert_eq!(state.drop_ball(5), None, "while the ball is falling");
}

#[test]
fn a_countdown_starts_over_only_for_a_new_number() {
    let mut table = Table::new(Game::Blackjack);
    table.heard("betting_phase", &json!({"countdown": 10, "roundNumber": 1}));
    let mut clocks = super::clock::Clocks::default();
    assert_eq!(clocks.time(&table, 0.0).betting, Some(10));
    assert_eq!(clocks.time(&table, 3_100.0).betting, Some(7));
    table.store.set("bettingCountdown", 10);
    assert_eq!(clocks.time(&table, 4_000.0).betting, Some(6), "the same number again");
    table.store.set("bettingCountdown", 5);
    assert_eq!(clocks.time(&table, 4_000.0).betting, Some(5));
    assert_eq!(clocks.time(&table, 60_000.0).betting, Some(0));
    table.store.set("tablePhase", "results");
    assert_eq!(clocks.time(&table, 61_000.0), Time { live: true, ..Time::default() });
}
