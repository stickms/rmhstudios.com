//! The planner, the calendar, Sync Center, Messenger, Media Player, Getting Started and Properties, pressed without a
//! browser.

use dunesday::apps::AppMsg;
use dunesday::apps::calendar::Msg as Calendar;
use dunesday::apps::messenger::Msg as Messenger;
use dunesday::apps::planner::{Msg as Planner, Reset};
use dunesday::apps::player::Msg as Player;
use dunesday::apps::properties::Msg as Properties;
use dunesday::apps::sync::Msg as Sync;
use dunesday::apps::welcome::Msg as Welcome;
use dunesday::engine::apps::AppId;
use dunesday::engine::ics;
use dunesday::engine::os::{Params, params};
use dunesday::engine::state::{Preset, STORAGE_KEY, State};
use dunesday::engine::value::Object;
use dunesday::ui::Dunesday;
use dunesday::ui::msg::Msg;
use kit::Start;
use kit::headless::Stage;
use serde_json::json;

const SLOT: (&str, &str) = ("dunesday:sync", r#"{"feedId":"abcdefgh12","token":"0123456789abcdef0123"}"#);

fn desk(kept: &[(&str, &str)]) -> Stage<Dunesday> {
    let mut all = vec![("session:dunesday:session", "in")];
    all.extend_from_slice(kept);
    let mut stage: Stage<Dunesday> = Stage::new(Start::with(None, &all));
    stage.game.desk.os.windows.clear();
    stage
}

fn open(stage: &mut Stage<Dunesday>, app: AppId, with: Params) -> u32 {
    stage.send(Msg::Open(app, with, None));
    stage.game.desk.os.active.unwrap()
}

fn planner(stage: &mut Stage<Dunesday>, id: u32, msg: Planner) {
    stage.send(Msg::App(id, AppMsg::Planner(msg)));
}

/// What the TypeScript's `buildIcs` and `encodeShare` give for the same input.
const ICS: &str = r##""BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//RMH Studios//Dunesday Marathon//EN\r\nCALSCALE:GREGORIAN\r\nX-WR-CALNAME:Dunesday Marathon\r\nBEGIN:VEVENT\r\nUID:dunesday-20261005@rmhstudios.com\r\nDTSTAMP:20270115T080000Z\r\nDTSTART:20261005T193000\r\nDURATION:PT126M\r\nSUMMARY:Dunesday: Iron Man + WandaVision · Ep 1–3\\, and\\; a \\\\ back — 𝔘𝔫\r\n 𝔦𝔠𝔬𝔡𝔢 𝔘𝔫𝔦𝔠𝔬𝔡𝔢 𝔘𝔫𝔦𝔠𝔬𝔡𝔢 𝔘𝔫𝔦𝔠𝔬𝔡𝔢 𝔘𝔫𝔦𝔠𝔬𝔡𝔢\r\nDESCRIPTION:Iron Man (2h 06m)\\nLine\\, two\\; three\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:dunesday-20261217@rmhstudios.com\r\nDTSTAMP:20270115T080000Z\r\nDTSTART:20261217T193000\r\nDURATION:PT1M\r\nSUMMARY:x\r\nDESCRIPTION:\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n""##;
const CODE: &str = "eyJzZXR0aW5ncyI6eyJkZWFkbGluZSI6IjIwMjYtMTItMTciLCJtb2RlIjoicGFjZSIsIm1pbnV0ZXNQZXJEYXkiOjkwLCJ3ZWVrZGF5V2VpZ2h0cyI6WzEsMSwxLDEsMSwxLDFdLCJza2lwRGF0ZXMiOltdLCJvdmVycnVuUGN0IjoyNSwic3BsaXRGaWxtcyI6ZmFsc2V9LCJvcmRlciI6InN0b3J5IiwiZHVuZVBsYWNlbWVudCI6ImVuZCIsImluY2x1ZGVkIjp7Imlyb24tbWFuIjpmYWxzZSwiZHVuZS0xOTg0Ijp0cnVlfSwicnVudGltZU92ZXJyaWRlcyI6e30sImN1c3RvbVRpdGxlcyI6W3siaWQiOiJjdXN0b20tYSIsInRpdGxlIjoiWm_DqyIsIm1pbnV0ZXMiOjMwfV19";

#[test]
fn the_calendar_file_and_the_share_code_are_the_typescripts() {
    let day = |date: &str, minutes, summary: &str, lines: &[&str]| ics::Day {
        date: date.into(),
        minutes,
        summary: summary.into(),
        lines: lines.iter().map(|l| (*l).into()).collect(),
    };
    let long = "Dunesday: Iron Man + WandaVision · Ep 1–3, and; a \\ back — 𝔘𝔫𝔦𝔠𝔬𝔡𝔢 𝔘𝔫𝔦𝔠𝔬𝔡𝔢 𝔘𝔫𝔦𝔠𝔬𝔡𝔢 𝔘𝔫𝔦𝔠𝔬𝔡𝔢 𝔘𝔫𝔦𝔠𝔬𝔡𝔢";
    let days =
        [day("2026-10-05", 126.4, long, &["Iron Man (2h 06m)", "Line, two; three"]), day("2026-12-17", 0.2, "x", &[])];
    let theirs: String = serde_json::from_str(ICS).unwrap();
    assert_eq!(ics::build(&days, "19:30", 1_800_000_000_123.0), theirs);

    let raw = json!({ "order": "story", "included": { "dune-1984": true, "iron-man": false },
        "settings": { "mode": "pace", "minutesPerDay": 90 },
        "customTitles": [{ "id": "custom-a", "title": "Zoë", "minutes": 30 }] });
    let mine = State::hydrate(&Object::read(&raw.to_string()), "2026-10-01");
    let read = |code: &str| -> serde_json::Value { serde_json::from_slice(&base64(code)).unwrap() };
    assert_eq!(read(&mine.share_code()), read(CODE));
}

fn base64(code: &str) -> Vec<u8> {
    let (mut bits, mut have, mut out) = (0_u32, 0, Vec::new());
    for c in code.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'-' => 62,
            _ => 63,
        };
        bits = (bits << 6) | u32::from(v);
        have += 6;
        if have >= 8 {
            have -= 8;
            out.push((bits >> have) as u8);
        }
    }
    out
}

#[test]
fn the_planner_sets_the_plan_and_asks_twice_before_a_reset() {
    let mut stage = desk(&[]);
    let id = open(&mut stage, AppId::Planner, Params::new());
    assert!(stage.html.contains("Plan settings") && stage.html.contains("Marathon status"));
    assert!(stage.html.contains("Where the hours go"));
    planner(&mut stage, id, Planner::Mode("pace".into()));
    planner(&mut stage, id, Planner::Hours("3".into()));
    planner(&mut stage, id, Planner::Minutes("15".into()));
    assert_eq!(stage.game.desk.book.state.settings.minutes_per_day, 195.0);
    planner(&mut stage, id, Planner::Hours(String::new()));
    planner(&mut stage, id, Planner::Minutes(String::new()));
    assert_eq!(stage.game.desk.book.state.settings.minutes_per_day, 5.0);
    planner(&mut stage, id, Planner::Rhythm(3));
    planner(&mut stage, id, Planner::Weight(0, false));
    assert!(stage.html.contains("Custom"));
    // The last day with any weight keeps it.
    for _ in 0..2 {
        planner(&mut stage, id, Planner::Weight(0, false));
        planner(&mut stage, id, Planner::Weight(6, false));
    }
    assert!(stage.game.desk.book.state.settings.weekday_weights.iter().sum::<f64>() > 0.0);
    planner(&mut stage, id, Planner::SkipDraft("2027-01-02".into()));
    planner(&mut stage, id, Planner::SkipAdd);
    planner(&mut stage, id, Planner::Split);
    assert!(stage.stored[STORAGE_KEY].contains(r#""skipDates":["2027-01-02"]"#));
    planner(&mut stage, id, Planner::Reset(Reset::All));
    assert!(stage.html.contains("Click again to reset everything"));
    stage.wait(7000.0);
    planner(&mut stage, id, Planner::Reset(Reset::All));
    assert!(stage.game.desk.book.state.settings.split_films, "one press resets nothing");
    planner(&mut stage, id, Planner::Reset(Reset::All));
    assert!(!stage.game.desk.book.state.settings.split_films);
}

#[test]
fn the_calendar_shows_nights_and_months_and_ticks_tonight_off() {
    // A slow pace, so that there are more nights than the list begins with (a test's today is after Dunesday).
    let mut stage = desk(&[("dunesday:v1", r#"{"settings":{"mode":"pace","minutesPerDay":60}}"#)]);
    let id = open(&mut stage, AppId::Calendar, Params::new());
    let send = |stage: &mut Stage<Dunesday>, msg| stage.send(Msg::App(id, AppMsg::Calendar(msg)));
    assert!(stage.html.contains("ds-tonight") && stage.html.contains("Show all"));
    send(&mut stage, Calendar::View(true));
    assert!(stage.html.contains("ds-month-grid") && stage.html.contains("ds-cell--today"));
    send(&mut stage, Calendar::View(false));
    let first = stage.game.desk.book.plan.days[0].entries[0].clone();
    send(&mut stage, Calendar::Done(first.clone()));
    send(&mut stage, Calendar::Done(first.clone()));
    assert!(stage.game.desk.book.state.watched.contains_key(&first.title_id));
    send(&mut stage, Calendar::Share);
    send(&mut stage, Calendar::CopyText);
    stage.wait(1.0);
    assert!(stage.copied[0].starts_with("https://rmh.test/dunesday#plan="));
    assert!(stage.copied[1].starts_with("My Dunesday marathon plan\n"));
    send(&mut stage, Calendar::Export);
    assert!(stage.html.contains("Calendar file downloaded"));
    stage.send(Msg::Preset(Preset::None));
    assert!(stage.html.contains("Nothing to schedule"));
}

#[test]
fn a_question_is_sent_once_with_the_plan_and_a_refusal_is_said() {
    let mut stage = desk(&[]);
    let id = open(&mut stage, AppId::Messenger, params(&[("ask", "Why Dune?")]));
    let send = |stage: &mut Stage<Dunesday>, msg| stage.send(Msg::App(id, AppMsg::Messenger(msg)));
    send(&mut stage, Messenger::Draft("Again".into()));
    send(&mut stage, Messenger::Send);
    let asked: Vec<_> = stage.asked.iter().filter(|a| a.path == "/api/dunesday/ask").collect();
    assert_eq!(asked.len(), 1);
    let sent = asked[0].sent();
    assert_eq!((sent["question"].as_str(), sent["spoilerShield"].as_bool()), (Some("Why Dune?"), Some(true)));
    assert!(sent["plan"]["included"].as_array().unwrap().len() > 10);
    assert!(sent["plan"]["upcoming"][0]["items"][0].is_string());
    assert!(sent["plan"]["finishDate"].is_string() && sent["history"].as_array().unwrap().is_empty());
    stage.answer("/api/dunesday/ask", 200, json!({ "answer": "Because **spice**." }));
    assert!(stage.html.contains("<strong>spice</strong>"));
    send(&mut stage, Messenger::Send);
    assert_eq!(
        stage.asked.iter().find(|a| a.path == "/api/dunesday/ask").unwrap().sent()["history"][1]["role"],
        "assistant"
    );
    stage.answer("/api/dunesday/ask", 503, json!({ "error": "The assistant is not configured right now." }));
    assert!(stage.html.contains("not configured right now"));
    send(&mut stage, Messenger::Ask("x".into()));
    stage.answer("/api/dunesday/ask", 429, json!({ "error": "Too many requests" }));
    assert!(stage.html.contains("lots of questions"));
}

#[test]
fn sync_is_turned_on_once_discord_is_saved_and_sync_goes_in_two_presses() {
    let mut stage = desk(&[]);
    let id = open(&mut stage, AppId::Sync, Params::new());
    let send = |stage: &mut Stage<Dunesday>, msg| stage.send(Msg::App(id, AppMsg::Sync(msg)));
    send(&mut stage, Sync::Enable);
    send(&mut stage, Sync::Enable);
    assert_eq!(stage.asked.iter().filter(|a| a.path == "/api/dunesday/sync").count(), 1);
    stage.answer("/api/dunesday/sync", 201, json!({ "feedId": "abcdefgh12", "token": "0123456789abcdef0123" }));
    assert!(stage.html.contains("webcal://rmh.test/api/dunesday/feeds/abcdefgh12/calendar.ics"));
    send(&mut stage, Sync::Url(" https://discord.com/api/webhooks/1/x ".into()));
    send(&mut stage, Sync::Save);
    send(&mut stage, Sync::Save);
    let path = "/api/dunesday/sync/abcdefgh12/discord";
    assert_eq!(stage.asked.iter().filter(|a| a.path == path).count(), 1);
    let sent = stage.asked.iter().find(|a| a.path == path).unwrap().sent();
    assert_eq!(
        sent,
        json!({ "webhookUrl": "https://discord.com/api/webhooks/1/x", "daily": true, "progress": true, "name": null })
    );
    stage.answer(
        path,
        200,
        json!({ "discord": { "webhook": "…/1/x", "daily": true, "progress": true, "name": null } }),
    );
    assert!(stage.html.contains("Connected"));
    send(&mut stage, Sync::Daily);
    send(&mut stage, Sync::Save);
    let sent = stage.asked.iter().find(|a| a.path == path).unwrap().sent();
    assert_eq!(sent, json!({ "daily": false, "progress": true, "name": null }));
    stage.answer(path, 400, json!({ "error": "That is not a Discord webhook." }));
    assert!(stage.html.contains("That is not a Discord webhook."));
    send(&mut stage, Sync::Remove);
    assert_eq!(stage.asked.iter().find(|a| a.path == path).unwrap().sent()["webhookUrl"], json!(null));
    send(&mut stage, Sync::Disable);
    assert!(stage.stored.contains_key("dunesday:sync"));
    send(&mut stage, Sync::Disable);
    assert!(!stage.stored.contains_key("dunesday:sync") && stage.html.contains("Turn on sync"));
}

#[test]
fn a_stored_slot_shows_its_links() {
    let mut stage = desk(&[SLOT]);
    open(&mut stage, AppId::Sync, Params::new());
    assert!(stage.html.contains("/api/dunesday/feeds/abcdefgh12/rss.xml") && stage.html.contains("outlook.live.com"));
}

#[test]
fn the_player_times_and_ticks_off_tonight_once() {
    let mut stage = desk(&[]);
    let id = open(&mut stage, AppId::Player, Params::new());
    let send = |stage: &mut Stage<Dunesday>, msg| stage.send(Msg::App(id, AppMsg::Player(msg)));
    send(&mut stage, Player::Play);
    stage.wait(3000.0);
    assert!(stage.html.contains("0:03"));
    send(&mut stage, Player::Play);
    stage.wait(3000.0);
    assert!(stage.html.contains("0:03") && !stage.html.contains("0:04"));
    let mark = stage.presses().into_iter().find(|p| p.contains("Done")).unwrap();
    stage.press_text(&mark);
    let watched = stage.game.desk.book.state.watched.len();
    stage.press_text(&mark);
    assert_eq!((watched, stage.game.desk.book.state.watched.len()), (1, 1));
}

#[test]
fn getting_started_opens_and_properties_change_the_plan() {
    let mut stage = desk(&[]);
    let id = open(&mut stage, AppId::Welcome, Params::new());
    assert!(stage.html.contains("Welcome, Guest") && stage.html.contains("Take a break"));
    stage.send(Msg::App(id, AppMsg::Welcome(Welcome::Open(AppId::Explorer))));
    let win = stage.game.desk.os.win(stage.game.desk.os.active.unwrap()).unwrap();
    assert_eq!(win.params.get("path").map(String::as_str), Some("videos"));

    let id = open(&mut stage, AppId::Properties, params(&[("title", "iron-man")]));
    let send = |stage: &mut Stage<Dunesday>, msg| stage.send(Msg::App(id, AppMsg::Properties(msg)));
    assert!(stage.html.contains("Properties") && stage.html.contains("Length in minutes"));
    send(&mut stage, Properties::Runtime("200".into()));
    send(&mut stage, Properties::Runtime("0".into()));
    assert_eq!(stage.game.desk.book.state.runtime_overrides["iron-man"], 200.0);
    send(&mut stage, Properties::Included);
    assert!(!stage.game.desk.book.state.included["iron-man"]);
    send(&mut stage, Properties::Watched);
    assert!(stage.game.desk.book.state.watched.contains_key("iron-man"));
    send(&mut stage, Properties::Ask);
    assert!(stage.asked.iter().any(|a| a.path == "/api/dunesday/ask"));

    let note = stage.game.desk.os.vfs.values().find(|n| n.name == "Read Me.txt").unwrap().id.clone();
    open(&mut stage, AppId::Properties, params(&[("node", &note)]));
    assert!(stage.html.contains("Text Document") && stage.html.contains(" KB"));
}
