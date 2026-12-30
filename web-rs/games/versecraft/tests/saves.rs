//! Saves are members' data: an old one opens, and what it came with is written back.

use versecraft::engine::persistence::{parse, save_file, saved_state};
use versecraft::engine::store::{Act, Store, Turn};
use versecraft::engine::types::Screen;

fn load(stored: &str) -> Store {
    let turn = Turn { now: 1.0, dice: 1, act: Act::Load { local: Some(stored.to_owned()) } };
    Store::new().after(&turn).expect("the save opens")
}

fn written(store: &Store) -> serde_json::Value {
    let text = save_file(&store.state, 1, 2.0).0;
    serde_json::from_str::<serde_json::Value>(&text).expect("JSON")["state"].clone()
}

#[test]
fn a_save_from_before_the_generated_story_opens_in_the_written_one() {
    let store = load(
        r#"{"version":"0.1.0","state":{"currentChapter":"ch01","currentSceneIndex":1,"currentDialogueIndex":2,
        "settings":{"playerName":"Noor","playerPronouns":"she/her","characterPresentations":{},"spritePack":"hoshiko",
        "textSpeed":"fast","musicVolume":1,"sfxVolume":0},"gameStarted":true}}"#,
    );
    assert_eq!((store.state.mode.as_str(), store.state.screen), ("legacy", Screen::Dialogue));
    assert!(store.story_node().is_some());
    let back = written(&store);
    assert_eq!(back["settings"]["playerName"], "Noor");
    assert!(back["settings"].get("attraction").is_none(), "nothing is made up");
}

#[test]
fn what_is_not_known_or_not_readable_is_written_back() {
    let stored = r#"{"state":{"mode":"generated","world":null,"kept":{"a":[1,null]},"playtime":null,
        "poemHistory":"not a list","affinity":{"luna":{"affinity":7,"gifts":2}},"settings":{"font":"serif"}}}"#;
    let store = load(stored);
    let back = written(&store);
    assert_eq!(back["kept"], serde_json::json!({ "a": [1, null] }));
    assert_eq!(back["poemHistory"], "not a list");
    assert_eq!(back["affinity"]["luna"]["gifts"], 2);
    assert_eq!(back["settings"]["font"], "serif");
    assert_eq!(back["playtime"], 0, "a null number is none");
    // Every field the save had is in what is written.
    let had = saved_state(&parse(stored).expect("an object"));
    assert!(had.iter().all(|(key, _)| back.get(key).is_some()));
}

#[test]
fn what_is_no_save_is_passed_over() {
    let turn = |text: &str| Turn { now: 1.0, dice: 1, act: Act::Load { local: Some(text.to_owned()) } };
    for text in ["", "null", "{", "[1]", "7"] {
        assert!(Store::new().after(&turn(text)).is_none(), "{text}");
    }
}
