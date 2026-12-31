//! A party's page and the watch party in a room, drawn and pressed without a browser.

use kit::headless::Stage as Test;
use kit::{Cx, Game, Html, Live, Start, html, json};
use rmhtube::engine::types::Room;
use rmhtube::ui::party::{Msg as Games, Notice, Party, Tab};
use rmhtube::ui::{Msg, Stage};
use serde_json::{Value, json};

/// The room page as far as the watch party needs it.
struct Bench {
    party: Party,
    room: Room,
    said: Vec<Notice>,
}

impl Game for Bench {
    const ID: &'static str = "rmhtube";
    const NAME: &'static str = "RMH Tube";
    type Msg = Msg;

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        cx.join("/rmhtube-ws/", Msg::Live);
        let party = Party::new(start.read(rmhtube::ui::party::SHOW_KEY).as_deref());
        Self { party, room: Room::default(), said: Vec::new() }
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Live(Live::Event(name, data)) if name == "room" => {
                self.room = json::read(&data).unwrap();
                self.party.follow(cx, &self.room);
            }
            Msg::Live(Live::Event(_, data)) => self.said.extend(self.party.heard(&data)),
            Msg::Party(msg) => {
                // The room's clock is the test's: the video stands at `currentTime`.
                let now = self.room.video_state.updated_at;
                self.said.extend(self.party.update(msg, cx, &self.room, now));
            }
            _ => {}
        }
    }

    fn view(&self) -> Html {
        html! { div { (self.party.launcher()) (self.party.panel(&self.room)) div { (self.party.overlay()) } } }
    }
}

fn room(host: &str, at: f64) -> Value {
    json!({ "roomId": "ABCDEF", "hostUserId": host, "myUserId": "me",
        "currentItem": { "id": "i1", "url": "https://youtu.be/abc#t=1", "title": "A film", "mediaType": "youtube" },
        "videoState": { "mode": "vod", "playing": false, "currentTime": at, "playbackRate": 1, "updatedAt": 0 } })
}

fn bench(host: &str) -> Test<Bench> {
    let mut test: Test<Bench> = Test::new(Start::with(None, &[]));
    test.hear(Live::Event("room".into(), room(host, 10.0).to_string()));
    test
}

fn hears(test: &mut Test<Bench>, state: Value) {
    test.hear(Live::Event("rmhtube:party:state".into(), state.to_string()));
}

fn press(test: &mut Test<Bench>, msg: Games) {
    test.press(&Msg::Party(msg));
}

fn send(test: &mut Test<Bench>, msg: Games) {
    test.send(Msg::Party(msg));
}

fn last(test: &Test<Bench>) -> (String, String) {
    test.emitted.last().cloned().unwrap_or_default()
}

fn sent(event: &str, data: &str) -> (String, String) {
    (["rmhtube:party:", event].concat(), data.into())
}

#[test]
fn predictions_are_the_hosts_to_ask_and_resolve_and_everybodys_to_pick() {
    let mut test = bench("me");
    assert_eq!(last(&test), sent("sync", "{}"));
    press(&mut test, Games::Toggle);
    assert!(!test.html.contains("Waiting for the host") && test.html.contains("Yes/no question"));
    send(&mut test, Games::Question("  Does she?  ".into()));
    send(&mut test, Games::Ask);
    assert_eq!(last(&test), sent("predict_open", r#"{"question":"Does she?"}"#));
    // As text: `json!` would sort the names, and the hub's order is what breaks a tie.
    let open = r#"{"prediction":{"id":"p","question":"Does she?","status":"open","outcome":null,"picks":{}},
        "points":{"zed":{"name":"Zed","points":100},"me":{"name":"Me","points":100}},"bingo":null}"#;
    test.hear(Live::Event("rmhtube:party:state".into(), open.into()));
    assert!(test.html.contains("bg-app-accent\" aria-hidden"), "the launcher's dot");
    assert!(test.html.contains("1. Zed") && test.html.contains("2. Me"), "a tie keeps the hub's order");
    send(&mut test, Games::Stake("250".into()));
    assert!(!test.presses().contains(&kit::act(&Msg::Party(Games::Pick(true)))), "more than there is");
    send(&mut test, Games::Stake("".into()));
    press(&mut test, Games::Pick(false));
    assert_eq!(last(&test), sent("predict_pick", r#"{"choice":"no","points":1}"#));
    press(&mut test, Games::Resolve(None));
    assert_eq!(last(&test), sent("predict_resolve", r#"{"outcome":"cancel"}"#));
    hears(
        &mut test,
        json!({ "prediction": { "id": "p", "question": "Does she?", "status": "resolved", "outcome": "no",
        "picks": { "me": { "choice": "no", "points": 1 } } }, "points": {}, "bingo": null }),
    );
    assert!(test.html.contains("You picked No for 1 pt.") && test.html.contains("Result: No"));
    assert!(test.html.contains("Yes 0 pts · No 1 pts"));

    let mut test = bench("other");
    press(&mut test, Games::Toggle);
    assert!(test.html.contains("Waiting for the host to ask a question.") && !test.html.contains("Yes/no question"));
}

#[test]
fn bingo_is_started_called_claimed_and_won() {
    let pool: Vec<String> = (0..24).map(|i| format!("square {i}")).collect();
    let mut test = bench("me");
    press(&mut test, Games::Toggle);
    press(&mut test, Games::Tab(Tab::Bingo));
    assert!(!test.presses().contains(&kit::act(&Msg::Party(Games::Start))));
    send(&mut test, Games::Pool(pool.join("\n")));
    assert!(test.html.contains("24 squares"));
    send(&mut test, Games::Start);
    assert_eq!(last(&test).0, "rmhtube:party:bingo_start");
    hears(
        &mut test,
        json!({ "prediction": null, "points": {}, "bingo": { "pool": pool, "seed": "s", "called": [], "winner": null } }),
    );
    assert!(test.html.contains("FREE") && test.html.contains("role=\"gridcell\""));
    assert!(!test.presses().contains(&kit::act(&Msg::Party(Games::Claim))), "no line yet");
    hears(
        &mut test,
        json!({ "prediction": null, "points": {}, "bingo": { "pool": pool, "seed": "s", "called": pool, "winner": null } }),
    );
    press(&mut test, Games::Claim);
    press(&mut test, Games::Call("square 3".into()));
    assert_eq!(last(&test), sent("bingo_call", r#"{"square":"square 3"}"#));
    let won = json!({ "prediction": null, "points": {}, "bingo": { "pool": pool, "seed": "s", "called": pool,
        "winner": { "userId": "me", "name": "Me" } } });
    hears(&mut test, won.clone());
    hears(&mut test, won);
    assert_eq!(test.game.said, [("success", "Bingo! Me wins.".to_owned())]);
    press(&mut test, Games::End);
    assert_eq!(last(&test), sent("bingo_end", "{}"));
}

#[test]
fn saved_videos_timed_comments_and_commentary() {
    let mut test = bench("me");
    let notes = "/api/rmhtube/timed-comments?url=https%3A%2F%2Fyoutu.be%2Fabc";
    assert!(test.answer(
        notes,
        200,
        json!({ "comments": [
        { "id": "c1", "atSec": 8, "body": "Look", "author": "Ada", "mine": false },
        { "id": "c2", "atSec": 90, "body": "Later", "author": "Me", "mine": true }] })
    ));
    test.wait(500.0);
    assert!(test.html.contains("Ada: ") && !test.html.contains("Later"), "{}", test.html);

    press(&mut test, Games::Toggle);
    press(&mut test, Games::Tab(Tab::Notes));
    assert!(test.html.contains("1:30") && test.html.contains("Later"));
    send(&mut test, Games::Body("  Now  ".into()));
    send(&mut test, Games::Post);
    assert_eq!(test.asked.last().unwrap().sent(), json!({ "url": "https://youtu.be/abc", "atSec": 10, "body": "Now" }));
    assert!(test.answer(
        "/api/rmhtube/timed-comments",
        429,
        json!({ "error": "Comment limit reached for this video." })
    ));
    assert_eq!(test.game.said.pop().unwrap(), ("error", "Comment limit reached for this video.".to_owned()));
    send(&mut test, Games::Show("false".into()));
    assert_eq!(test.stored["rmhtube:timed-comments"], "off");
    assert!(!test.html.contains("Ada: "));

    press(&mut test, Games::Tab(Tab::Later));
    assert!(test.html.contains("aria-busy"));
    assert!(test.answer("/api/rmhtube/watch-later", 200, json!({ "items": [
        { "id": "w1", "url": "https://v.test/a", "title": "A" }, { "id": "w2", "url": "https://v.test/b", "title": "B" }] })));
    press(&mut test, Games::AddAll);
    test.wait(1_000.0);
    let added: Vec<&str> =
        test.emitted.iter().filter(|(name, _)| name == "rmhtube:queue:add").map(|(_, data)| data.as_str()).collect();
    assert_eq!(added, [r#"{"url":"https://v.test/a","title":"A"}"#, r#"{"url":"https://v.test/b","title":"B"}"#]);
    press(&mut test, Games::SaveCurrent);
    assert_eq!(test.asked.last().unwrap().sent(), json!({ "url": "https://youtu.be/abc#t=1", "title": "A film" }));
    press(&mut test, Games::Remove("w1".into()));
    assert_eq!(test.asked.last().unwrap().path, "/api/rmhtube/watch-later?id=w1");

    press(&mut test, Games::Tab(Tab::Track));
    let tracks = "/api/rmhtube/commentary?url=https%3A%2F%2Fyoutu.be%2Fabc";
    assert!(test.answer(tracks, 200, json!({ "tracks": [{ "id": "t1", "title": "Mine", "author": "Ada" }] })));
    press(&mut test, Games::Load("t1".into()));
    assert!(test.answer("/api/rmhtube/commentary?id=t1", 200,
        json!({ "track": { "id": "t1", "title": "Mine", "author": "Ada", "lines": [{ "t": 9.5, "text": "Here it is" }] } })));
    test.wait(500.0);
    assert!(test.html.contains("Here it is") && test.html.contains(">Stop<"));
    press(&mut test, Games::Record);
    send(&mut test, Games::Line("Mine now".into()));
    send(&mut test, Games::AddLine);
    send(&mut test, Games::Title("Second".into()));
    press(&mut test, Games::Save);
    assert_eq!(
        test.asked.last().unwrap().sent(),
        json!({ "url": "https://youtu.be/abc", "title": "Second", "lines": [{ "t": 10, "text": "Mine now" }] })
    );
    assert!(test.answer("/api/rmhtube/commentary", 201, json!({ "track": { "id": "t2", "title": "Second" } })));
    assert!(test.html.contains("Second") && test.html.contains("· You"));
    press(&mut test, Games::Close);
    assert!(!test.html.contains("rmhtube-party-panel\" role"));
}

fn party(extra: Value) -> Value {
    let mut party = json!({ "roomId": "ABCDEF", "name": "Film night", "description": "Bring snacks",
        "scheduledFor": "1800003600000", "isPublic": true, "maxMembers": 20, "host": { "id": "h1", "name": "Ada", "image": null },
        "goingCount": 2, "firstGoing": [{ "id": "g1", "name": "Bo", "image": "https://a.example/b.png" }],
        "viewerGoing": false, "viewerIsHost": false, "closed": false });
    for (key, value) in extra.as_object().unwrap() {
        party[key] = value.clone();
    }
    json!({ "party": party })
}

const API: &str = "/api/rmhtube/parties/ABCDEF";

fn visit() -> Test<Stage> {
    let user = kit::cx::User { id: "u1".into(), ..Default::default() };
    let test = Test::new(Start::with(Some(user), &[]).at("/rmhtube/party/ABCDEF"));
    assert_eq!(test.joined, None, "a party's page is on no hub");
    test
}

fn does(msg: &str) -> String {
    json!({ "PartyPage": msg }).to_string()
}

#[test]
fn a_guest_goes_copies_the_link_follows_the_host_and_reports() {
    let mut test = visit();
    assert!(test.html.contains("Loading party"));
    assert!(test.answer(API, 200, party(json!({}))));
    assert!(test.answer("/api/rmhtube/subscriptions", 200, json!({ "hosts": [] })));
    assert!(test.html.contains("Film night") && test.html.contains("Hosted by Ada") && test.html.contains("2 going"));
    assert!(test.html.contains("image-proxy?url=https%3A%2F%2Fa.example%2Fb.png&amp;w=48"));
    assert!(test.html.contains("Opens 15 minutes before the start") && !test.html.contains("Cancel party"));
    test.press_text(&json!({ "PartyPage": { "Going": true } }).to_string());
    assert_eq!(test.asked.last().map(|a| (a.method, a.path.clone())), Some(("PUT", [API, "/rsvp"].concat())));
    assert!(test.answer(&[API, "/rsvp"].concat(), 409, json!({ "reason": "CLOSED" })));
    assert!(test.html.contains("This party is closed."));
    test.press_text(&does("Copy"));
    test.wait(0.0);
    assert_eq!(test.copied.last().map(String::as_str), Some("https://example.test/rmhtube/party/ABCDEF"));
    assert!(test.html.contains("Link copied"));
    test.press(&Msg::Subscribe("h1".into(), true));
    assert!(test.answer("/api/rmhtube/subscribe/h1", 200, json!({ "ok": true })));
    assert!(test.html.contains("Subscribed"));
    test.press_text(&does("Report"));
    test.press_text(&json!({ "PartyPage": { "Reporting": { "Reason": 2 } } }).to_string());
    test.press_text(&json!({ "PartyPage": { "Reporting": "Send" } }).to_string());
    assert_eq!(
        test.asked.last().unwrap().sent(),
        json!({ "entityType": "tube-room", "entityId": "ABCDEF", "reason": "HATE" })
    );
    assert!(test.answer("/api/moderation/report", 200, json!({ "ok": true })));
    assert!(test.html.contains("our team will review this") && test.html.contains("href=\"/settings/security\""));
    assert!(!test.html.contains("aria-modal"));
}

#[test]
fn a_host_edits_and_cancels() {
    let mut test = visit();
    assert!(test.answer(API, 200, party(json!({ "viewerIsHost": true, "scheduledFor": "2027-01-15T09:00" }))));
    assert!(!test.html.contains("Report this room") && !test.html.contains("Subscribe"));
    test.press_text(&does("Edit"));
    assert!(test.html.contains("Edit party") && !test.html.contains("List it publicly"));
    test.send(Msg::Field(rmhtube::ui::Field::Name, "Late film".into()));
    test.send(Msg::SaveParty);
    let sent = test.asked.last().unwrap();
    assert_eq!((sent.method, sent.path.as_str()), ("PATCH", API));
    assert_eq!(sent.sent()["name"], "Late film");
    assert!(test.answer(API, 200, party(json!({ "viewerIsHost": true, "name": "Late film" }))));
    assert!(
        test.html.contains("Party updated") && test.html.contains("Late film") && !test.html.contains("aria-modal")
    );
    test.press_text(&does("AskCancel"));
    assert!(test.html.contains("Cancel this party?"));
    test.press_text(&does("Cancel"));
    assert!(test.answer(API, 200, json!({ "ok": true })));
    assert_eq!(test.gone.as_deref(), Some("/rmhtube"));
    assert_eq!(test.stored["rmhtube:flash"], "cancelled");
}

#[test]
fn a_party_that_opens_soon_is_joined_and_one_that_is_gone_says_why() {
    let mut test = visit();
    assert!(test.answer(API, 200, party(json!({ "scheduledFor": "1800000600000" }))));
    test.press_text(&does("Join"));
    assert_eq!(test.gone.as_deref(), Some("/rmhtube/ABCDEF"));
    assert_eq!(test.stored["rmhtube:went"], "ABCDEF");

    let mut test = visit();
    assert!(test.answer(API, 404, json!({ "error": "Not found" })));
    assert!(test.html.contains("Party not found"));
    let mut test = visit();
    assert!(test.answer(API, 410, json!({ "reason": "MODERATED" })));
    assert!(test.html.contains("This room was closed by a moderator"));
}
