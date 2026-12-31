//! The watch room, drawn and pressed without a browser: every screen is drawn at least once, and the headless stage
//! holds each to markup the page can walk.

use kit::headless::Stage as Test;
use kit::{Live, Start};
use rmhtube::ui::bridge::fake;
use rmhtube::ui::room::{Msg as Room, Panel, Tab, chat, members, queue};
use rmhtube::ui::{Msg, Stage};
use serde_json::{Value, json};

fn m(msg: Room) -> Msg {
    Msg::Room(Box::new(msg))
}

fn event(test: &mut Test<Stage>, name: &str, data: Value) {
    test.hear(Live::Event(name.into(), data.to_string()));
}

fn member(id: &str, name: &str, host: bool) -> Value {
    json!({ "userId": id, "userName": name, "avatarUrl": null, "isConnected": true, "isHost": host, "isLeader": host,
        "role": if host { "host" } else { "member" }, "status": "watching" })
}

fn room(me: &str) -> Value {
    json!({ "roomId": "ABCDEF", "name": null, "hostUserId": "u1", "leaderUserId": "u1",
        "settings": { "isPublic": true, "maxMembers": 20, "allowMemberQueue": false, "allowMemberSkip": true, "autoPlay": true,
            "password": null, "queueVoting": true, "autoSortByVotes": false, "loopQueue": false, "customReactions": null,
            "waitForSlowPeers": true },
        "members": [member("u1", "Ada", true), member("u2", "Bo", false)], "queue": [], "currentItem": null,
        "currentIndex": -1, "videoState": { "mode": "vod", "playing": false, "currentTime": 0, "playbackRate": 1,
            "updatedAt": 0, "stalled": false, "rev": 0 },
        "chat": [], "skipVotes": [], "myUserId": me, "seq": 0, "typingUsers": [], "pinnedMessage": null,
        "playedItems": [], "bannedUsers": [], "controlRequests": [] })
}

fn entered(me: &str) -> Test<Stage> {
    fake::answer("start", r#"{"wide":true,"pip":true,"origin":"https://example.test"}"#);
    let user = kit::cx::User { id: me.into(), ..Default::default() };
    let mut test = Test::new(Start::with(Some(user), &[]).at("/rmhtube/ABCDEF", ""));
    assert_eq!(test.joined.as_deref(), Some("/rmhtube-ws/"));
    assert!(test.html.contains("ABCDEF"));
    test.hear(Live::Connected { again: false });
    assert_eq!(test.emitted[0], ("rmhtube:room:join".into(), r#"{"roomId":"ABCDEF"}"#.into()));
    event(&mut test, "rmhtube:room:state_snapshot", room(me));
    test
}

fn sent(test: &Test<Stage>, name: &str) -> Option<String> {
    test.emitted.iter().rev().find(|(n, _)| n == name).map(|(_, data)| data.clone())
}

#[test]
fn a_viewer_sees_only_what_is_theirs() {
    let mut test = entered("u2");
    assert!(test.html.contains("Waiting for the host to play a video"));
    assert!(test.html.contains("Report this room"));
    for hosts in ["Ban List", "Create Invite", "Slow mode is off", "Shuffle queue", "title=\"Kick\""] {
        assert!(!test.html.contains(hosts), "{hosts}");
    }
    // Members may not add here.
    assert!(!test.html.contains(">Add<"));
    test.send(m(Room::Open(Panel::Settings)));
    assert!(test.html.contains("set by the host") && !test.html.contains("Room Settings"));
    event(&mut test, "rmhtube:room:kicked", json!({}));
    assert_eq!(test.gone.as_deref(), Some("/rmhtube"));
}

#[test]
fn a_host_runs_the_room() {
    let mut test = entered("u1");
    for hosts in
        ["Ban List", "Create Invite", "Slow mode is off", "Shuffle queue", "title=\"Kick\"", "Welcome to RMH Tube"]
    {
        assert!(test.html.contains(hosts), "{hosts}");
    }
    let item = json!({ "id": "i1", "url": "https://a.example/film.mp4", "mediaType": "direct", "title": "A film",
        "duration": 90, "thumbnailUrl": null, "addedBy": "u1", "addedByName": "Ada", "addedAt": 1, "position": 0,
        "votes": 0, "voters": [], "live": false });
    event(
        &mut test,
        "rmhtube:room:action",
        json!({ "type": "QUEUE_ITEM_ADDED", "seq": 1, "payload": { "item": item } }),
    );
    event(
        &mut test,
        "rmhtube:room:action",
        json!({ "type": "NOW_PLAYING", "seq": 2, "payload": { "item": item, "index": 0,
        "videoState": { "mode": "vod", "playing": false, "currentTime": 0, "playbackRate": 1, "updatedAt": 0, "stalled": false, "rev": 1 } } }),
    );
    assert!(test.html.contains(r#"data-kind="video""#) && test.html.contains("Now playing: A film"));
    test.send(m(Room::PlayPause));
    assert!(sent(&test, "rmhtube:sync:play").is_some());
    test.send(m(Room::Port("shortcut|ArrowRight".into())));
    assert!(sent(&test, "rmhtube:sync:seek").is_some());
    test.send(m(Room::Chat(chat::Act::Send)));
    assert!(sent(&test, "rmhtube:room:chat").is_none(), "nothing typed");
    test.send(m(Room::Field(rmhtube::ui::room::Field::Chat, "hi @Bo".into())));
    test.send(m(Room::Chat(chat::Act::Send)));
    assert_eq!(sent(&test, "rmhtube:room:chat").as_deref(), Some(r#"{"content":"hi @Bo","mentions":["u2"]}"#));
    for panel in [Panel::Shortcuts, Panel::BanList, Panel::Invite, Panel::Settings, Panel::Report] {
        test.send(m(Room::Open(panel)));
        assert!(test.html.contains("aria-modal"));
        test.send(m(Room::Close));
    }
    test.send(m(Room::Queue(queue::Act::OpenAdd)));
    test.send(m(Room::Field(rmhtube::ui::room::Field::AddUrl, "https://youtu.be/dQw4w9WgXcQ?t=90".into())));
    assert!(test.html.contains("Detected: youtube") && test.html.contains(r#"value="1:30""#));
    test.send(m(Room::Queue(queue::Act::Submit)));
    assert!(sent(&test, "rmhtube:queue:add").is_some_and(|d| d.contains("#t=90")));
    test.send(m(Room::Members(members::Act::AskBan("u2".into()))));
    test.send(m(Room::Members(members::Act::Ban)));
    assert_eq!(sent(&test, "rmhtube:room:ban").as_deref(), Some(r#"{"targetUserId":"u2"}"#));
    test.send(m(Room::Tab(Tab::Members)));
    test.send(m(Room::Port("wide|0".into())));
    assert!(test.html.contains("Members (2)"));
    test.send(m(Room::Leave));
    assert!(sent(&test, "rmhtube:room:leave").is_some());
    assert_eq!(test.gone.as_deref(), Some("/rmhtube"));
}
