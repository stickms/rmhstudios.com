//! The landing page, drawn and pressed without a browser.

use kit::headless::Stage as Test;
use kit::{Live, Start};
use rmhtube::ui::{Msg, Stage};
use serde_json::json;

const SETTINGS: &str = r#"{"state":{"settings":{"masterVolume":0.4,"muted":true,"theme":"dark","showChat":true,"roomHistory":[{"roomId":"ABCDEF","roomName":null,"hostName":"Ada","lastVisited":1799999000000,"videoCount":2}],"favoriteRooms":["ABCDEF"]}},"version":0}"#;

fn member() -> Test<Stage> {
    let user = kit::cx::User { id: "u1".into(), ..Default::default() };
    Test::new(Start::with(Some(user), &[("rmhtube-settings", SETTINGS)]))
}

fn event(test: &mut Test<Stage>, name: &str, data: serde_json::Value) {
    test.hear(Live::Event(name.into(), data.to_string()));
}

#[test]
fn connects_browses_and_goes_to_a_room() {
    let mut test = member();
    assert_eq!(test.joined.as_deref(), Some("/rmhtube-ws/"));
    assert!(test.html.contains("app-theme app-wash rmhtube-theme "), "{}", test.html);
    assert!(test.html.contains(r#"data-app-theme="dark""#));
    test.hear(Live::Connected { again: false });
    let sent: Vec<&str> = test.emitted.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(sent, ["rmhtube:room:browse", "rmhtube:room:check_history"]);
    assert_eq!(test.emitted[1].1, r#"{"roomIds":["ABCDEF"]}"#);
    event(
        &mut test,
        "rmhtube:room:browse_result",
        json!({ "rooms": [
        { "roomId": "QRSTUV", "name": null, "hostName": "Bo", "memberCount": 2, "maxMembers": 20,
          "currentVideo": "A film", "hasPassword": true, "scheduledFor": null }] }),
    );
    assert!(test.html.contains("QRSTUV") && test.html.contains("Host: Bo") && test.html.contains("2/20"));
    assert!(!test.html.contains("Recent Rooms"));
    event(
        &mut test,
        "rmhtube:room:history_status",
        json!({ "rooms": [
        { "roomId": "ABCDEF", "isOpen": true, "memberCount": 1, "maxMembers": 8, "hostName": "Ada", "currentVideo": null }] }),
    );
    assert!(test.html.contains("Recent Rooms") && test.html.contains("16m"), "{}", test.html);
    test.press(&Msg::Pick("QRSTUV".into()));
    assert_eq!(test.emitted.last().unwrap(), &("rmhtube:room:join".into(), r#"{"roomId":"QRSTUV"}"#.into()));
    event(&mut test, "rmhtube:room:state_snapshot", json!({ "roomId": "QRSTUV", "members": [] }));
    assert_eq!(test.gone.as_deref(), Some("/rmhtube/QRSTUV"));
}

#[test]
fn a_code_an_error_and_what_is_kept() {
    let mut test = member();
    test.hear(Live::Connected { again: false });
    test.send(Msg::Code("abc".into()));
    test.send(Msg::SubmitJoin);
    assert!(test.html.contains("Room code must be 6 characters"));
    test.wait(4_200.0);
    assert!(!test.html.contains("Room code must be 6 characters"));
    test.press(&Msg::Favorite("ABCDEF".into()));
    let kept = &test.stored["rmhtube-settings"];
    assert!(kept.contains(r#""favoriteRooms":[]"#) && kept.contains(r#""masterVolume":0.4"#), "{kept}");
    assert!(!kept.contains("showChat"));
    event(
        &mut test,
        "rmhtube:error",
        json!({ "code": "ROOM_NOT_FOUND", "message": "Room not found.", "roomId": "ABCDEF" }),
    );
    assert!(test.html.contains("Room not found.") && test.stored["rmhtube-settings"].contains(r#""roomHistory":[]"#));
    test.press(&Msg::Create);
    assert_eq!(test.emitted.last().unwrap().0, "rmhtube:room:create");
    event(&mut test, "rmhtube:room:created", json!({ "roomId": "NEWONE" }));
    // The snapshot that comes after it, before the browser has left, is not a way back.
    let sent = test.emitted.len();
    event(&mut test, "rmhtube:room:state_snapshot", json!({ "roomId": "NEWONE" }));
    assert_eq!((test.gone.as_deref(), test.emitted.len()), (Some("/rmhtube/NEWONE"), sent));
    test.hear(Live::Lost);
    assert!(test.html.contains("Reconnecting…"));
}

#[test]
fn parties_hosts_and_watching() {
    let mut test = member();
    let party = json!({ "roomId": "PARTY1", "name": "Film night", "scheduledFor": "1800007200000", "host": { "id": "h1", "name": "Cy" },
        "goingCount": 3, "viewerGoing": false, "viewerIsHost": false });
    assert!(test.answer("/api/rmhtube/parties", 200, json!({ "parties": [party] })));
    assert!(test.html.contains("Film night") && test.html.contains("2 hour") && !test.html.contains("Subscribe</"));
    assert!(test.answer("/api/rmhtube/subscriptions", 200, json!({ "hosts": [] })));
    test.press(&Msg::Subscribe("h1".into(), true));
    assert_eq!(
        (test.asked.last().unwrap().method, test.asked.last().unwrap().path.as_str()),
        ("PUT", "/api/rmhtube/subscribe/h1")
    );
    assert!(test.answer("/api/rmhtube/subscribe/h1", 200, json!({ "subscribed": true })));
    assert!(test.html.contains("Unsubscribe") && test.html.contains("Subscribed"));
    let stats = json!({ "counters": { "totalWatchTimeMinutes": 75, "videosWatched": 2, "roomsCreated": 1, "roomsJoined": 4,
        "messagesSent": 9, "reactionsUsed": 0 }, "paused": false, "days": [{ "day": "2027-01-01", "minutes": 75 }] });
    assert!(test.answer("/api/rmhtube/stats", 200, stats.clone()));
    assert!(test.html.contains("1h 15m") && test.html.contains("75 minutes watched"));
    test.press(&Msg::Pause(true));
    assert_eq!(test.asked.last().unwrap().sent(), json!({ "paused": true }));
    assert!(test.answer("/api/rmhtube/stats/pause", 200, json!({ "paused": true })));
    assert!(test.html.contains("Recording paused."));
    assert!(test.answer("/api/rmhtube/stats", 200, stats));
    test.press(&Msg::AskClear);
    assert!(test.html.contains("Clear your statistics?"));
    test.key("Escape");
    assert!(!test.html.contains("aria-modal"));
    test.press(&Msg::AskClear);
    test.press(&Msg::Clear);
    assert_eq!(test.asked.last().unwrap().method, "DELETE");
}

#[test]
fn a_party_is_scheduled_or_refused() {
    let mut test = member();
    test.press(&Msg::OpenSchedule);
    test.send(Msg::Field(rmhtube::ui::Field::Name, " Film night ".into()));
    test.send(Msg::Field(rmhtube::ui::Field::When, "2027-02-01T20:00".into()));
    test.press(&Msg::TogglePublic);
    test.send(Msg::SaveParty);
    assert_eq!(
        test.asked.last().unwrap().sent(),
        json!({ "name": "Film night", "startsAt": "2027-02-01T20:00:00.000Z", "isPublic": false, "maxMembers": 20 })
    );
    assert!(test.answer("/api/rmhtube/parties", 200, json!({ "parties": [] })));
    assert!(test.answer("/api/rmhtube/parties", 400, json!({ "error": "no", "reason": "TOO_SOON" })));
    assert!(test.html.contains("at least 15 minutes"));
    test.send(Msg::SaveParty);
    assert!(test.answer("/api/rmhtube/parties", 201, json!({ "party": { "roomId": "PARTY9" } })));
    assert_eq!(test.gone.as_deref(), Some("/rmhtube/party/PARTY9"));
}

#[test]
fn coming_back_from_a_room_leaves_it() {
    let user = kit::cx::User { id: "u1".into(), ..Default::default() };
    let mut test: Test<Stage> = Test::new(Start::with(Some(user), &[("rmhtube:went", "ABCDEF")]));
    test.hear(Live::Connected { again: false });
    event(&mut test, "rmhtube:room:state_snapshot", json!({ "roomId": "ABCDEF" }));
    assert_eq!((test.gone.as_deref(), test.emitted.last().unwrap().0.as_str()), (None, "rmhtube:room:leave"));
    // Asked for again, it is where to go (the hub was dialled anew since).
    test.send(Msg::Join("ABCDEF".into()));
    event(&mut test, "rmhtube:room:state_snapshot", json!({ "roomId": "ABCDEF" }));
    assert_eq!(test.gone.as_deref(), Some("/rmhtube/ABCDEF"));
}
