//! The page as a player has it: what the hub says is drawn, and every press says what React's says.

use std::collections::BTreeSet;
use std::path::Path;

use gabriels_horn::ui::{Horn, Msg};
use kit::cx::{Live, User};
use kit::headless::{Stage, cover};
use kit::js::mulberry32;
use kit::{Game, Start};
use serde_json::{Value, json};

const CODE: &str = "session:gh:table-code";
const BOARD: &str = "/api/gabriels-horn/leaderboard?limit=8";
const HOUSE_RULE: &str = "/api/gabriels-horn/house-rule";
const TABLE_READ: &str = "/api/gabriels-horn/table-read";

fn start(user: bool, kept: &[(&str, &str)], query: &str) -> Start {
    let user = user.then(|| User { id: "u1".into(), name: Some("Ada".into()), ..User::default() });
    Start::with(user, kept).hubbed().at(&["?", query].concat())
}

fn member(kept: &[(&str, &str)]) -> Stage<Horn> {
    Stage::new(start(true, kept, ""))
}

#[allow(clippy::needless_pass_by_value)]
fn hear(stage: &mut Stage<Horn>, name: &str, data: Value) {
    stage.hear(Live::Event(name.into(), data.to_string()));
}

/// The events since the last look, with what went with them.
fn sent(stage: &mut Stage<Horn>) -> Vec<(String, Value)> {
    std::mem::take(&mut stage.emitted)
        .into_iter()
        .map(|(name, data)| (name, serde_json::from_str(&data).unwrap()))
        .collect()
}

fn one(stage: &mut Stage<Horn>, name: &str, data: Value) {
    assert_eq!(sent(stage), [(name.to_owned(), data)]);
}

fn player(id: &str, name: &str, host: bool, ready: bool) -> Value {
    json!({ "socketId": id, "userId": id, "name": name, "bot": null, "avatarUrl": null, "ready": ready, "isHost": host })
}

fn bot(id: &str) -> Value {
    json!({ "socketId": id, "userId": id, "name": "", "bot": { "n": 1, "level": "sharp" }, "avatarUrl": null,
        "ready": true, "isHost": false })
}

fn lobby(players: Vec<Value>) -> Value {
    json!({ "code": "AB12CD", "hostSocketId": "me", "state": "waiting", "isPublic": true, "maxPlayers": 6,
        "practice": false, "players": players })
}

fn seat(id: &str, name: &str, cards: i32) -> Value {
    json!({ "socketId": id, "seatNo": 1, "userId": id, "name": name, "bot": null, "avatarUrl": null,
        "handCount": cards, "warded": false, "finalDone": false, "connected": true })
}

/// A table with this seat ("me") and one other, in a phase, on whose turn.
fn view(phase: &str, active: &str) -> Value {
    json!({
        "code": "AB12CD", "phase": phase, "round": 2, "activeSocketId": active, "selfSocketId": "me",
        "players": [seat("me", "Ada", 2), seat("bo", "<Bo>", 9)],
        "hand": [{ "id": "c0", "color": "azure", "rank": 1 }, { "id": "c6", "color": "azure", "rank": 7 }],
        "dice": { "faces": null, "total": null, "glimpsed": false }, "claims": [], "deckCount": 30,
        "phaseEndsAt": 1_800_000_040_000_i64, "endCalledBy": null, "outcome": null, "scry": null, "practice": false,
        "log": [{ "id": 1, "kind": "deal", "at": 0, "amount": 4 }, { "id": 2, "kind": "roll", "at": 0, "actorName": "Ada" }],
    })
}

fn hosting() -> Stage<Horn> {
    let mut stage = member(&[]);
    stage.press(&Msg::Host);
    assert_eq!(stage.joined.as_deref(), Some("/socket/"));
    assert!(sent(&mut stage).is_empty(), "it waits for the connection");
    stage.hear(Live::Connected { again: false });
    one(&mut stage, "gh:create", json!({ "isPublic": true }));
    hear(&mut stage, "gh:joined", json!({ "code": "AB12CD", "socketId": "me" }));
    hear(&mut stage, "gh:lobby", lobby(vec![player("me", "Ada", true, false)]));
    assert_eq!(stage.stored[CODE], "AB12CD");
    stage
}

#[test]
fn the_cover_is_what_the_menu_begins_with() {
    cover::<Horn>(&Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
}

#[test]
fn a_visitor_is_asked_to_sign_in_and_keeps_the_invite() {
    let mut stage = Stage::<Horn>::new(start(false, &[], "lobby=ab12cd"));
    assert!(stage.html.contains("href=\"/login?callbackURL=%2Fgabriels-horn%3Flobby%3Dab12cd\""));
    assert!(!stage.html.contains("Find a table") && stage.joined.is_none());
    stage.send(Msg::Quick);
    assert!(stage.joined.is_none(), "there is no seat without an account");
    stage.press(&Msg::Rules(true));
    assert!(stage.html.contains("aria-modal") && stage.html.contains("about 90 seconds"));
    stage.key("Escape");
    assert!(!stage.html.contains("aria-modal"));
    assert!(stage.answer(BOARD, 200, json!({ "rows": [{ "username": "<Eve>", "wins": 3, "gamesPlayed": 5 }] })));
    assert!(stage.html.contains("&lt;Eve&gt;") && stage.html.contains("3 of 5"));
}

#[test]
fn the_board_says_when_it_cannot_be_read() {
    let mut stage = member(&[]);
    stage.answer(BOARD, 500, json!({}));
    assert!(stage.html.contains("The record is unavailable"));
}

#[test]
fn an_invite_is_taken_up_once() {
    let mut stage = Stage::<Horn>::new(start(true, &[(CODE, "OLD111")], "lobby=ab12cd"));
    assert_eq!(stage.address.as_deref(), Some("/gabriels-horn"));
    stage.hear(Live::Connected { again: false });
    // The hub's own order: the tab's table, then what was asked for.
    assert_eq!(
        sent(&mut stage),
        [("gh:join".to_owned(), json!({ "code": "OLD111" })), ("gh:join".to_owned(), json!({ "code": "AB12CD" })),]
    );
}

#[test]
fn a_reload_goes_back_to_the_table_and_gives_up_if_refused() {
    let mut stage = member(&[(CODE, "AB12CD")]);
    assert!(stage.html.contains("Returning you to your table"));
    stage.hear(Live::Connected { again: false });
    sent(&mut stage);
    hear(&mut stage, "gh:error", json!({ "message": "lobby-not-found" }));
    assert!(!stage.html.contains("Returning") && stage.html.contains("No table with that code."));
    assert!(!stage.stored.contains_key(CODE));
    stage.wait(5_000.0);
    assert!(!stage.html.contains("No table with that code."));
    // And it does not stay for ever on a hub that says nothing.
    let mut stage = member(&[(CODE, "AB12CD")]);
    stage.wait(12_000.0);
    assert!(stage.html.contains("Find a table"));
}

#[test]
fn a_party_ticket_is_redeemed() {
    let mut stage = member(&[("history:partyTicket", r#"{"token":"tkt","game":"gabriels-horn"}"#), (CODE, "OLD111")]);
    stage.hear(Live::Connected { again: false });
    let sent = sent(&mut stage);
    assert_eq!(sent.last().unwrap(), &("gh:ticket".to_owned(), json!({ "token": "tkt" })));
}

#[test]
fn the_host_runs_the_lobby() {
    let mut stage = hosting();
    assert!(stage.html.contains("Seats 1 / 6") && stage.html.contains("Needs 2 players."));
    assert!(!stage.presses().contains(&kit::act(&Msg::Start)));
    stage.send(Msg::Level(serde_json::from_value(json!("sharp")).unwrap()));
    stage.press(&Msg::AddBot);
    one(&mut stage, "gh:add-bot", json!({ "level": "sharp" }));
    hear(&mut stage, "gh:lobby", lobby(vec![player("me", "Ada", true, false), bot("bot:1")]));
    assert!(stage.html.contains("Bot 1 · Sharp"));
    stage.press(&Msg::RemoveBot("bot:1".into()));
    one(&mut stage, "gh:remove-bot", json!({ "seatId": "bot:1" }));
    stage.press(&Msg::Start);
    one(&mut stage, "gh:start", json!({}));
    stage.send(Msg::Public(false));
    one(&mut stage, "gh:settings", json!({ "isPublic": false }));
    hear(&mut stage, "gh:lobby", lobby(vec![player("me", "Ada", true, false), player("bo", "Bo", false, false)]));
    assert!(stage.html.contains("Waiting on the table to be ready."));
    stage.press(&Msg::Kick("bo".into()));
    one(&mut stage, "gh:kick", json!({ "socketId": "bo" }));
    hear(&mut stage, "gh:error", json!({ "message": "too-early" }));
    assert!(stage.html.contains("until everyone has had a turn") && !stage.html.contains("class=\"gh-toast\""));
    hear(&mut stage, "gh:countdown", json!({ "seconds": 3 }));
    assert!(stage.html.contains("Dealing in 3…"));

    stage.press(&Msg::CopyCode);
    stage.press(&Msg::CopyLink);
    stage.wait(0.0);
    assert_eq!(stage.copied, ["AB12CD", "https://rmh.test/gabriels-horn?lobby=AB12CD"]);
    stage.wait(2_100.0);

    stage.press(&Msg::Leave);
    one(&mut stage, "gh:leave", json!({}));
    assert!(!stage.stored.contains_key(CODE) && stage.html.contains("Find a table"));
}

#[test]
fn a_guest_at_the_table_says_ready_and_may_be_removed() {
    let mut stage = member(&[]);
    stage.send(Msg::Code("ab12cd".into()));
    stage.press(&Msg::JoinCode);
    stage.hear(Live::Connected { again: false });
    one(&mut stage, "gh:join", json!({ "code": "AB12CD" }));
    hear(&mut stage, "gh:joined", json!({ "code": "AB12CD", "socketId": "bo" }));
    hear(&mut stage, "gh:lobby", lobby(vec![player("me", "Ada", true, false), player("bo", "Bo", false, false)]));
    assert!(!stage.html.contains("Deal") && !stage.html.contains("Change the rules"));
    stage.press(&Msg::Ready(true));
    one(&mut stage, "gh:ready", json!({ "ready": true }));
    hear(&mut stage, "gh:kicked", json!({}));
    assert!(stage.html.contains("The host removed you") && stage.html.contains("Find a table"));
}

#[test]
fn the_host_asks_for_a_rule_and_applies_it() {
    let mut stage = hosting();
    stage.send(Msg::Wish("too slow".into()));
    stage.press(&Msg::Ask);
    let asked = stage.asked.iter().find(|a| a.path == HOUSE_RULE).unwrap();
    assert_eq!(asked.method, "POST");
    let body = asked.sent();
    assert_eq!(body["prompt"], "too slow");
    assert_eq!(body["current"]["diceCount"], 3);
    assert_eq!(
        body["state"],
        json!({ "playerCount": 1, "round": 1, "turnsTaken": 0, "handCounts": [],
        "callsMade": 0, "callsCorrect": 0 })
    );
    let mut rules = body["current"].clone();
    rules["diceCount"] = json!(4);
    stage.answer(
        HOUSE_RULE,
        200,
        json!({ "rules": rules, "reasoning": "4 dice", "source": "fallback",
        "changes": [{ "key": "diceCount", "from": "3", "to": "4" }] }),
    );
    assert!(stage.html.contains("4 dice") && stage.html.contains("Balanced locally"));
    stage.press(&Msg::Apply);
    one(&mut stage, "gh:houseRules", json!({ "rules": rules }));
    stage.send(Msg::Wish("again".into()));
    stage.press(&Msg::Ask);
    stage.answer(HOUSE_RULE, 0, json!({}));
    assert!(stage.html.contains("Could not reach the server.") && !stage.html.contains("Apply to the table"));
}

#[test]
fn the_tables_are_listed() {
    let mut stage = member(&[]);
    stage.press(&Msg::Browse);
    stage.hear(Live::Connected { again: false });
    one(&mut stage, "gh:browse", json!({}));
    hear(&mut stage, "gh:browseResult", json!([]));
    assert!(stage.html.contains("Nobody is hosting"));
    stage.press(&Msg::Refresh);
    one(&mut stage, "gh:browse", json!({}));
    hear(
        &mut stage,
        "gh:browseResult",
        json!([
            { "code": "ZZ9", "hostName": "Bo", "playerCount": 3, "bots": 2, "maxPlayers": 6 }
        ]),
    );
    assert!(stage.html.contains("Hosted by Bo") && stage.html.contains("1 person, 2 bots"));
    stage.press(&Msg::Join("ZZ9".into()));
    one(&mut stage, "gh:join", json!({ "code": "ZZ9" }));
    stage.press(&Msg::Back);
    assert!(stage.html.contains("Find a table"));
}

#[test]
fn a_turn_is_played_and_nothing_hidden_is_drawn() {
    let mut stage = hosting();
    hear(&mut stage, "gh:state", view("action", "me"));
    assert!(stage.html.contains("Your turn.") && stage.html.contains("A die you cannot see"));
    assert!(!stage.html.contains("data-hidden=\"false\"") && stage.html.contains("&lt;Bo&gt;"));
    assert!(stage.html.contains("Dealt 4 cards each.") && stage.html.contains("40s"));
    stage.wait(1_000.0);
    assert!(stage.html.contains("39s"));
    stage.press(&Msg::Select("c0".into()));
    stage.press(&Msg::Play(None));
    one(&mut stage, "gh:play", json!({ "cardId": "c0" }));
    stage.press(&Msg::Select("c6".into()));
    stage.press(&Msg::Play(Some("bo".into())));
    one(&mut stage, "gh:play", json!({ "cardId": "c6", "targetSocketId": "bo" }));
    stage.press(&Msg::Roll);
    stage.press(&Msg::Horn);
    assert_eq!(sent(&mut stage), [("gh:roll".to_owned(), json!({})), ("gh:end".to_owned(), json!({}))]);

    // Another's turn: the dice are shown, and a total is said.
    let mut claim = view("claim", "bo");
    claim["dice"] = json!({ "faces": [2, 3, 6], "total": 11, "glimpsed": false });
    claim["claims"] = json!([{ "socketId": "me", "total": null, "lie": null }]);
    hear(&mut stage, "gh:state", claim);
    assert!(stage.html.contains("The dice: 2, 3, 6") && stage.html.contains("Total 11"));
    assert!(!stage.presses().contains(&kit::act(&Msg::Select("c0".into()))));
    stage.press(&Msg::Claim(18));
    one(&mut stage, "gh:claim", json!({ "total": 18 }));

    let mut call = view("call", "me");
    call["claims"] = json!([{ "socketId": "bo", "total": 9, "lie": null }]);
    hear(&mut stage, "gh:state", call);
    stage.press(&Msg::Call("bo".into(), true));
    one(&mut stage, "gh:call", json!({ "targetSocketId": "bo", "verdict": "lie" }));

    let mut reveal = view("reveal", "me");
    reveal["claims"] = json!([{ "socketId": "bo", "total": 9, "lie": true }]);
    reveal["outcome"] = json!({ "callerSocketId": "me", "targetSocketId": "bo", "verdict": "lie", "correct": true,
        "drewSocketId": "bo", "drawn": 3, "trueTotal": 12 });
    hear(&mut stage, "gh:state", reveal);
    assert!(stage.html.contains("&lt;Bo&gt; draws 3."));

    let mut last = view("final", "me");
    last["endCalledBy"] = json!("bo");
    last["scry"] = json!({ "socketId": "bo", "name": "Bo", "bot": null, "cards": [{ "id": "c1", "color": "crimson", "rank": 2 }] });
    hear(&mut stage, "gh:state", last);
    assert!(stage.html.contains("Bo’s hand") && !stage.html.contains("gh-orb"));
    stage.press(&Msg::Pass);
    one(&mut stage, "gh:pass", json!({}));

    stage.send(Msg::Typed("  nine  ".into()));
    stage.press(&Msg::Say);
    one(&mut stage, "gh:chat", json!({ "text": "nine" }));
    let message = json!({ "id": "m1", "socketId": "me", "name": "Ada", "text": "nine", "at": 0 });
    hear(&mut stage, "gh:chat", message.clone());
    hear(&mut stage, "gh:chat", message);
    assert_eq!(stage.html.matches(": nine").count(), 1);

    // A drop and a return: the seat is asked for by the table's code, and a turn pressed meanwhile is not sent late.
    hear(&mut stage, "gh:state", view("action", "me"));
    stage.hear(Live::Lost);
    assert!(stage.html.contains("Reconnecting"));
    stage.press(&Msg::Roll);
    stage.send(Msg::Typed("still here".into()));
    stage.press(&Msg::Say);
    assert!(sent(&mut stage).is_empty());
    stage.hear(Live::Connected { again: true });
    assert_eq!(
        sent(&mut stage),
        [("gh:join".to_owned(), json!({ "code": "AB12CD" })), ("gh:chat".to_owned(), json!({ "text": "still here" })),]
    );
}

fn results() -> Value {
    let row = |id: &str, place: i32, cards: i32, called: bool| {
        json!({ "socketId": id, "userId": id, "name": id, "bot": null, "avatarUrl": null, "handCount": cards,
            "place": place, "calledEnd": called, "endBackfired": called })
    };
    let read = |id: &str, lies: i32| {
        json!({ "socketId": id, "claims": 4, "lies": lies, "calls": 2, "callsCorrect": 1,
            "lieClaimMs": 3000 * lies, "truthClaimMs": 2000 * (4 - lies) })
    };
    json!({ "standings": [row("me", 1, 1, false), row("bo", 2, 3, true)], "endCalledBy": "bo", "rounds": 5,
        "abandoned": false, "practice": false, "tableRead": [read("me", 1), read("bo", 2)] })
}

#[test]
fn the_standings_and_the_table_read() {
    let mut stage = hosting();
    hear(&mut stage, "gh:state", view("over", "me"));
    hear(&mut stage, "gh:results", results());
    assert!(stage.html.contains("me wins") && stage.html.contains("Holding 1 card after 5 rounds."));
    assert!(stage.html.contains("drops them to last") && stage.html.contains("25%") && stage.html.contains("+1.0s"));
    // The lobby that follows does not take the standings away.
    hear(&mut stage, "gh:lobby", lobby(vec![player("me", "Ada", true, false)]));
    assert!(stage.html.contains("me wins"));
    stage.wait(1_500.0);
    assert!(stage.answer(
        TABLE_READ,
        200,
        json!({ "career": { "games": 3, "claims": 10, "lies": 5, "calls": 10,
        "callsCorrect": 9, "lieClaimMs": 100, "truthClaimMs": 100 } })
    ));
    assert!(stage.html.contains("Career") && stage.html.contains("90%"));
    stage.press(&Msg::Rematch);
    one(&mut stage, "gh:rematch", json!({}));
    assert!(stage.html.contains("Seats 1 / 6"));
}

/// Presses anything a page offers while the hub says anything: every screen draws, and every press is one the game
/// knows.
#[test]
fn anything_can_be_pressed_in_any_order() {
    let mut dice = 5;
    let mut seen = BTreeSet::new();
    let says = |n: usize| -> (&str, Value) {
        let mut claim = view("claim", "bo");
        claim["claims"] = json!([{ "socketId": "me", "total": null, "lie": null }]);
        let mut call = view("call", "me");
        call["claims"] = json!([{ "socketId": "bo", "total": 9, "lie": null }]);
        match n {
            0 => ("gh:lobby", lobby(vec![player("me", "Ada", true, false), bot("bot:1")])),
            1 => ("gh:state", view("action", "me")),
            2 => ("gh:state", claim),
            3 => ("gh:state", call),
            4 => ("gh:results", results()),
            5 => ("gh:error", json!({ "message": "rate-limited" })),
            6 => ("gh:browseResult", json!([])),
            7 => ("gh:kicked", json!({})),
            _ => ("gh:joined", json!({ "code": "AB12CD", "socketId": "me" })),
        }
    };
    for _ in 0..20 {
        let mut stage = hosting();
        for _ in 0..300 {
            if mulberry32(&mut dice) < 0.25 {
                let (name, data) = says((mulberry32(&mut dice) * 9.0) as usize);
                hear(&mut stage, name, data);
            } else {
                let presses = stage.presses();
                if !presses.is_empty() {
                    stage.press_text(&presses[(mulberry32(&mut dice) * presses.len() as f64) as usize]);
                }
            }
            stage.wait(mulberry32(&mut dice) * 400.0);
            for screen in ["menu", "browse", "lobby", "table", "results", "rules"] {
                if stage.html.contains(&format!("data-key=\"{screen}\"")) {
                    seen.insert(screen);
                }
            }
        }
    }
    assert_eq!(seen.len(), 6, "seen {seen:?}");
    assert_eq!(Horn::ID, "gabriels-horn");
}
