//! The app as a reader has it: each address, what it asks for, what it shows of the answers, and what it sends.

use std::collections::BTreeSet;
use std::path::Path;

use doctrine::host;
use doctrine::ui::{Doctrine, GREETED, Msg, Phase, Route};
use kit::cx::User;
use kit::headless::{Stage, cover};
use kit::js::mulberry32;
use kit::{Start, act};
use serde_json::{Value, json};

const SAHUR: &str = "/api/doctrine/sahur/status";
const REPUTATION: &str = "/api/doctrine/reputation";
const TODAY: &str = "/api/doctrine/puzzles/today";
const SUBMIT: &str = "/api/doctrine/puzzles/submit";
const REPLAY: &str = "/api/doctrine/puzzles/replay";
const LEDGER: &str = "/api/doctrine/reputation/ledger";

fn member() -> Option<User> {
    Some(User { id: "u1".into(), name: Some("Ada".into()), ..User::default() })
}

fn at(path: &str) -> Stage<Doctrine> {
    Stage::new(Start::with(member(), &[]).at(path))
}

fn reputation(xp: i64) -> Value {
    json!({ "totalXp": xp, "currentStreak": 14, "longestStreak": 20, "coalitionScore": 1.45, "sahurCount": 2,
            "lastActiveAt": "2027-01-15T00:00:00.000Z" })
}

fn puzzle(mode: &str, data: Value) -> Value {
    json!({ "id": format!("day-{mode}"), "mode": mode, "difficulty": 3, "resetsAt": "2027-01-16T00:00:00.000Z",
            "date": "2027-01-15", "isSahur": false, "data": data })
}

fn today() -> Value {
    json!([
        puzzle(
            "ALIBI",
            json!({ "suspects": [{ "name": "Vex", "claim": "I slept" }, { "name": "Orin", "claim": "I ran" }], "evidence": "Mud" })
        ),
        puzzle("SPECTRUM", json!({ "low": "cold", "high": "hot", "items": ["sun", "ice", "tea"] })),
        puzzle("OUTCAST", json!({ "words": ["oak", "elm", "cod"] })),
        puzzle("CHAINLINK", json!({ "start": "sun", "end": "cake", "scrambled": ["cup", "flower"] })),
        puzzle("IMPOSTOR", json!({ "pairs": [{ "word": "axe", "definition": "a fish" }] })),
    ])
}

fn solve(mode: &str) -> Stage<Doctrine> {
    let mut stage = at(&format!("/strategies/puzzles/{mode}"));
    assert!(stage.html.contains("Loading puzzle..."));
    assert!(stage.answer(TODAY, 200, today()));
    stage
}

#[test]
fn the_cover_is_what_every_page_begins_with() {
    cover::<Doctrine>(&Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
    assert!(at("/strategies").html.starts_with("<div class=\"doctrine-layout flex flex-col\">"));
}

#[test]
fn each_address_asks_for_what_it_shows() {
    let asks = |path: &str| {
        let stage = at(path);
        let all: Vec<String> = stage.asked.iter().map(|asked| asked.path.clone()).collect();
        assert_eq!(all[0], SAHUR, "{path}");
        all[1..].to_vec()
    };
    assert_eq!(asks("/strategies"), [REPUTATION, "/api/doctrine/incidents?limit=3", TODAY]);
    assert_eq!(asks("/strategies/puzzles"), [REPUTATION, TODAY]);
    assert_eq!(asks("/strategies/puzzles/alibi"), [TODAY]);
    assert_eq!(
        asks("/strategies/puzzles/leaderboard"),
        ["/api/doctrine/puzzles/leaderboard?mode=ALIBI&date=2027-01-15&limit=50"]
    );
    assert_eq!(asks("/strategies/safehouse"), ["/api/doctrine/safehouse/content"]);
    assert_eq!(asks("/strategies/safehouse/drops"), ["/api/doctrine/safehouse/disclosures"]);
    assert_eq!(asks("/strategies/incidents"), ["/api/doctrine/incidents?limit=20"]);
    assert_eq!(asks("/strategies/profile"), [REPUTATION, "/api/doctrine/reputation/activity?tz=UTC"]);
    assert_eq!(asks("/strategies/profile/reputation"), ["/api/doctrine/reputation/leaderboard?limit=50"]);
    assert_eq!(asks("/strategies/profile/xp"), [LEDGER]);
    for path in [
        "/strategies/sahur",
        "/strategies/safehouse/recruit",
        "/strategies/profile/settings",
        "/strategies/puzzles/archive",
    ] {
        assert_eq!(asks(path), Vec::<String>::new(), "{path}");
    }
    assert_eq!(Route::of("/strategies/puzzles/alibi"), Route::Play("alibi".into()));
}

#[test]
fn the_dashboard_shows_what_it_was_given() {
    let mut stage = at("/strategies");
    stage.answer(REPUTATION, 200, reputation(600));
    stage.answer("/api/doctrine/incidents?limit=3", 200, json!([
        { "id": "i1", "codename": "Iron Storm", "severity": "CRITICAL", "title": "Feed is down", "status": "ACTIVE", "reactions": [], "_count": { "reports": 2 } },
        { "id": "i2", "codename": "Old One", "severity": "COSMETIC", "title": "Over", "status": "RESOLVED" },
    ]));
    stage.answer(TODAY, 200, today());
    stage.answer(
        SAHUR,
        200,
        json!({ "status": { "active": false, "minutesRemaining": 605, "nextSahurAt": null }, "config": null }),
    );
    for said in [
        "Field Agent",
        "600 / 1,500 XP",
        "900 XP to 📁 Case Officer",
        "best: 20",
        "Coalition Multiplier: 1.4x",
        "Iron Storm",
        "5 today",
        "1 active",
        "10h 5m",
    ] {
        assert!(stage.html.contains(said), "{said}");
    }
    assert!(!stage.html.contains("Old One") && stage.html.contains("href=\"/games\""));
    // Asked again after its while.
    stage.wait(120_000.0);
    assert!(
        stage.asked.iter().any(|asked| asked.path == REPUTATION) && stage.asked.iter().any(|asked| asked.path == SAHUR)
    );
}

#[test]
fn a_visitor_who_is_refused_sees_no_members_things() {
    let stage = Stage::<Doctrine>::new(Start::default().at("/strategies"));
    assert!(!stage.asked.iter().any(|asked| asked.path == REPUTATION));
    assert!(!stage.html.contains("XP to") && stage.html.contains("Coalition Dashboard"));
    for path in ["/strategies/safehouse", "/strategies/safehouse/drops"] {
        let mut stage = Stage::<Doctrine>::new(Start::default().at(path));
        let api = stage.asked.last().unwrap().path.clone();
        stage.answer(&api, 401, json!({ "error": "Unauthorized" }));
        assert!(!stage.html.contains("<article") && !stage.html.contains("aria-busy"), "{path}");
    }
}

#[test]
fn a_puzzle_is_answered_and_the_server_judges() {
    let mut stage = solve("alibi");
    assert!(!stage.html.contains(">SUBMIT<"));
    stage.press(&Msg::Select("Orin".into()));
    stage.wait(2_000.0);
    stage.press(&Msg::Submit);
    let sent = stage.asked.iter().find(|asked| asked.path == SUBMIT).unwrap().sent();
    assert_eq!(sent, json!({ "puzzleId": "day-ALIBI", "answer": "Orin", "timeMs": 2000, "attempts": 1 }));
    assert!(stage.html.contains("Submitting..."));
    stage.answer(
        SUBMIT,
        200,
        json!({ "success": true, "submission": { "correct": false, "score": 0 }, "xpMultiplier": 1 }),
    );
    assert_eq!(stage.game.player.phase, Phase::Playing);
    stage.press(&Msg::Submit);
    assert_eq!(stage.asked.iter().find(|asked| asked.path == SUBMIT).unwrap().sent()["attempts"], 2);
    stage.sounds.clear();
    stage.answer(SUBMIT, 200, json!({ "submission": { "correct": true, "score": 740 } }));
    assert!(stage.html.contains("740") && stage.html.contains("Puzzle Complete"));
    assert_eq!(stage.sounds.len(), 1, "no bat outside Sahur");
    stage.press(&Msg::Share);
    let done = host::done();
    assert!(done[0].contains("Score: 740 | Time: 0.0s | Difficulty: ★★★\n2027-01-15"), "{done:?}");

    // Again: a puzzle of its own, answered at the other address.
    stage.press(&Msg::PlayAgain);
    assert!(stage.asked.iter().any(|asked| asked.path == "/api/doctrine/puzzles/replay?mode=alibi"));
    stage.answer(
        "/api/doctrine/puzzles/replay?mode=alibi",
        200,
        json!({ "id": "again", "mode": "ALIBI", "difficulty": 1,
        "resetsAt": "2027-01-16T00:00:00.000Z", "data": { "suspects": [{ "name": "Nu", "claim": "No" }] } }),
    );
    assert!(stage.html.contains("Nu") && stage.html.contains("REPLAY"));
    stage.press(&Msg::Select("Nu".into()));
    stage.press(&Msg::Submit);
    assert_eq!(stage.asked.iter().find(|asked| asked.path == REPLAY).unwrap().sent()["puzzleId"], "again");
}

#[test]
fn each_mode_sends_its_own_answer() {
    let sent = |stage: &mut Stage<Doctrine>| {
        stage.press(&Msg::Submit);
        stage.asked.iter().find(|asked| asked.path == SUBMIT).unwrap().sent()["answer"].clone()
    };
    let mut spectrum = solve("spectrum");
    assert!(!spectrum.html.contains(">SUBMIT<"), "nothing was moved");
    spectrum.press(&Msg::Move(0, false));
    // Dragged: the third to the top.
    spectrum.send(Msg::Grab(2));
    spectrum.send(Msg::Over(0));
    spectrum.send(Msg::Drop);
    spectrum.send(Msg::Over(2));
    assert_eq!(sent(&mut spectrum), json!(["tea", "ice", "sun"]));
    let mut chain = solve("chainlink");
    assert_eq!(sent(&mut chain), json!(["sun", "cup", "flower", "cake"]));
    let mut chain = solve("chainlink");
    chain.press(&Msg::Move(1, true));
    assert_eq!(sent(&mut chain), json!(["sun", "flower", "cup", "cake"]));
    let mut outcast = solve("outcast");
    outcast.press(&Msg::Select("cod".into()));
    assert_eq!(sent(&mut outcast), json!("cod"));
    let mut impostor = solve("impostor");
    impostor.press(&Msg::Select("axe".into()));
    assert_eq!(sent(&mut impostor), json!("axe"));
}

#[test]
fn what_the_server_refuses_is_said() {
    let refused = |status: u16, body: Value| {
        let mut stage = solve("outcast");
        stage.press(&Msg::Select("oak".into()));
        stage.press(&Msg::Submit);
        stage.answer(SUBMIT, status, body);
        stage
    };
    let stage = refused(410, json!({ "error": "Puzzle has expired." }));
    assert!(
        stage.html.contains("Time's Up") && stage.html.contains("Puzzle has expired.") && !stage.html.contains(">oak<")
    );
    let stage = refused(409, json!({ "error": "Already submitted." }));
    assert!(stage.html.contains("Already completed today.") && !stage.html.contains("Share Result"));
    let stage = refused(401, json!({ "error": "Unauthorized" }));
    assert!(stage.html.contains("Unauthorized") && !stage.html.contains(">SUBMIT<"));
    let stage = refused(0, Value::Null);
    assert!(stage.html.contains("Submission failed"));
}

#[test]
fn sahur_greets_once_a_day_and_brings_the_bat() {
    let open = json!({ "status": { "active": true, "minutesRemaining": 42, "nextSahurAt": null } });
    let mut stage = solve("alibi");
    stage.answer(SAHUR, 200, open.clone());
    assert!(
        stage.html.contains("Tap to enter")
            && stage.html.contains("42 minutes remaining — 3x XP")
            && stage.html.contains("3x XP")
    );
    assert_eq!(stage.stored[GREETED], "2027-01-15");
    stage.wait(3_000.0);
    assert!(!stage.html.contains("Tap to enter"));
    stage.press(&Msg::Select("Vex".into()));
    stage.press(&Msg::Submit);
    assert_eq!(stage.sounds.len(), 1, "the bat");

    let mut page = Stage::<Doctrine>::new(Start::with(member(), &[(GREETED, "2027-01-15")]).at("/strategies/sahur"));
    assert!(page.html.contains("Not Active"));
    page.answer(SAHUR, 200, open);
    assert!(
        page.html.contains("data-theme=\"sahur\"")
            && page.html.contains("42 min remaining")
            && !page.html.contains("Tap to enter")
    );
}

#[test]
fn reactions_and_recruiting_are_sent_as_react_sends_them() {
    let mut stage = at("/strategies/safehouse");
    stage.answer(
        "/api/doctrine/safehouse/content",
        200,
        json!({ "items": [{ "id": "c1", "type": "DEV_LOG", "title": "Log", "body": "B",
        "minTier": "INSIDER", "publishedAt": "2027-01-02T10:00:00.000Z",
        "reactions": { "fire": 6, "based": 0, "mid": 0, "cringe": 6, "trash": 0, "tung": 0 } }], "nextCursor": null }),
    );
    for said in ["Dev Log", "Asset", "70", "1/2/2027", "data-theme=\"safehouse\""] {
        assert!(stage.html.contains(said), "{said}");
    }
    stage.press(&Msg::React(0, "c1".into(), 5));
    let sent = stage.asked.iter().find(|asked| asked.path == "/api/doctrine/reactions").unwrap().sent();
    assert_eq!(sent, json!({ "reaction": "TUNG", "safehouseId": "c1" }));
    assert!(!stage.presses().contains(&act(&Msg::React(0, "c1".into(), 0))), "one at a time");
    stage.answer("/api/doctrine/reactions", 200, json!({ "success": true }));
    stage.press(&Msg::React(0, "c1".into(), 0));

    let mut stage = at("/strategies/safehouse/recruit");
    assert!(!stage.presses().contains(&act(&Msg::Generate)));
    stage.send(Msg::Message("Join us".into()));
    stage.send(Msg::Skills("frontend, , music ".into()));
    stage.press(&Msg::Generate);
    let create = "/api/doctrine/recruitment/create";
    assert_eq!(
        stage.asked.iter().find(|a| a.path == create).unwrap().sent(),
        json!({ "personalMessage": "Join us", "targetSkills": ["frontend", "music"], "maxUses": 5 })
    );
    stage.answer(create, 403, json!({ "error": "Operator tier required for recruitment" }));
    assert!(stage.html.contains("Generate Recruitment Code"));
    stage.press(&Msg::Generate);
    stage.answer(create, 200, json!({ "success": true, "code": "abc123" }));
    stage.press(&Msg::Copy);
    stage.wait(0.0);
    assert_eq!(stage.copied, ["https://rmh.test/strategies?recruit=abc123"]);
    assert!(stage.html.contains("Link copied"));
    stage.wait(2_000.0);
    assert!(stage.html.contains("Copy link"));
    stage.press(&Msg::Another);
    assert!(stage.html.contains("Recruit an Asset") && !stage.html.contains("Join us"));
}

#[test]
fn the_disclosures_and_incidents_show_what_they_may() {
    let mut stage = at("/strategies/safehouse/drops");
    stage.answer("/api/doctrine/safehouse/disclosures", 200, json!([
        { "id": "d1", "codename": "Nine", "publicTitle": "[REDACTED]", "content": null, "narrative": null, "status": "CLASSIFIED", "reactions": {} },
        { "id": "d2", "codename": "Ten", "publicTitle": "Out", "content": "c", "narrative": "Now", "status": "DISCLOSED", "reactions": {} },
    ]));
    assert!(stage.html.contains("blur-sm") && stage.html.contains("Now"));
    assert!(stage.presses().contains(&act(&Msg::React(1, "d2".into(), 0))));
    assert!(!stage.presses().contains(&act(&Msg::React(1, "d1".into(), 0))));

    let mut stage = at("/strategies/incidents");
    stage.answer("/api/doctrine/incidents?limit=20", 200, json!([]));
    assert!(stage.html.contains("All systems nominal."));
}

#[test]
fn the_profile_the_ledger_and_the_boards() {
    let mut stage = at("/strategies/profile");
    stage.answer(REPUTATION, 200, reputation(1234));
    stage.answer(
        "/api/doctrine/reputation/activity?tz=UTC",
        200,
        json!({ "days": { "2027-01-15": 3, "2027-01-01": 1 } }),
    );
    for said in ["1,234", "1.4x", "Active on 2 of the last 112 days", "2027-01-15: 3 actions"] {
        assert!(stage.html.contains(said), "{said}");
    }

    let mut stage = at("/strategies/profile/xp");
    stage.answer(LEDGER, 500, json!({}));
    stage.press(&Msg::Retry);
    stage.answer(LEDGER, 200, json!({ "rows": [{ "id": "r1", "action": "PUZZLE_SOLVE", "xpDelta": 10, "at": "2027-01-15T08:00:00.000Z" }],
        "nextCursor": "a b=", "summary": { "gained": 10, "lost": 4, "byAction": [{ "action": "WEEKLY_DECAY", "xp": -4 }] } }));
    for said in ["+10", "-4", "Puzzle solved", "Weekly inactivity decay", "Jan 15, 2027"] {
        assert!(stage.html.contains(said), "{said}");
    }
    stage.press(&Msg::More);
    stage.answer("/api/doctrine/reputation/ledger?cursor=a%20b%3D", 200, json!({ "rows": [{ "id": "r2", "action": "GONE", "xpDelta": -4, "at": "2027-01-01T00:00:00.000Z" }], "nextCursor": null, "summary": null }));
    assert!(stage.html.contains("Other") && stage.html.contains("Last 30 days") && !stage.html.contains("Show more"));

    let mut stage = at("/strategies/puzzles/leaderboard");
    stage.press(&Msg::Tab(2));
    let outcast = "/api/doctrine/puzzles/leaderboard?mode=OUTCAST&date=2027-01-15&limit=50";
    stage.answer(outcast, 200, json!([{ "rank": 1, "userId": "u", "user": { "name": null, "handle": "ada" }, "score": 900, "timeMs": 1250, "attempts": 1 }]));
    assert!(stage.html.contains("ada") && stage.html.contains("1.3s"));

    let mut stage = at("/strategies/profile/reputation");
    stage.answer("/api/doctrine/reputation/leaderboard?limit=50", 200, json!([{ "rank": 1, "user": null, "totalXp": 5000, "currentStreak": 3, "level": { "name": "Station Chief", "badge": "🏛️", "minXp": 5000 } }]));
    assert!(stage.html.contains("Anonymous") && stage.html.contains("Station Chief") && stage.html.contains("3d"));
}

#[test]
fn the_settings_choose_a_language() {
    let mut stage = at("/strategies/profile/settings");
    assert!(stage.html.contains("<option value=\"UTC\" selected>"));
    stage.send(Msg::Zone("Europe/Paris".into()));
    stage.send(Msg::Language("ar".into()));
    assert_eq!(host::done(), ["speak ar"]);
}

/// Presses anything on every page, answers anything, and names each page it must have seen.
#[test]
fn nothing_breaks_whatever_is_pressed() {
    let paths = [
        "",
        "/puzzles",
        "/puzzles/alibi",
        "/puzzles/spectrum",
        "/puzzles/nothing",
        "/puzzles/leaderboard",
        "/puzzles/archive",
        "/safehouse",
        "/safehouse/drops",
        "/safehouse/recruit",
        "/incidents",
        "/sahur",
        "/profile",
        "/profile/reputation",
        "/profile/xp",
        "/profile/settings",
    ];
    let answers = [
        today(),
        reputation(70),
        json!([]),
        json!(null),
        json!({ "submission": { "correct": true, "score": 1 } }),
        json!({ "status": { "active": true, "minutesRemaining": 1 } }),
        json!({ "items": [] }),
        json!({ "code": "x" }),
        json!("text"),
    ];
    let mut dice = 11;
    let mut seen = BTreeSet::new();
    for round in 0..640 {
        let path = ["/strategies", paths[round % paths.len()]].concat();
        let mut stage = at(&path);
        seen.insert(path);
        for _ in 0..60 {
            let mut upto = |n: usize| (mulberry32(&mut dice) * n as f64) as usize;
            let presses = stage.presses();
            match upto(4) {
                0 if !presses.is_empty() => stage.press_text(&presses[upto(presses.len())]),
                1 if !stage.asked.is_empty() => {
                    let path = stage.asked[upto(stage.asked.len())].path.clone();
                    let status = [200, 200, 200, 401, 409, 410, 500][upto(7)];
                    stage.answer(&path, status, answers[upto(answers.len())].clone());
                }
                2 => stage.wait([0.0, 1_000.0, 30_000.0][upto(3)]),
                _ => stage.send(Msg::Over(upto(4))),
            }
        }
    }
    assert_eq!(seen.len(), paths.len());
}
