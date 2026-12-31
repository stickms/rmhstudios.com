//! The builder and a shared loadout as a reader has them, without a browser.

use std::path::Path;

use kit::cx::User;
use kit::headless::{Stage, cover};
use kit::{Live, Start};
use serde_json::{Value, json};
use tf2_loadout::api::Visibility;
use tf2_loadout::catalog::TfClass;
use tf2_loadout::models::Team;
use tf2_loadouts::{Change, Msg, Previewer};
use tf2_stage::Show;

type Page = Stage<Previewer>;

const DRAFTS: &str = "rmh-tf2-loadout-drafts";
const LAST: &str = "rmh-tf2-loadout-class";
const LIST: &str = "/api/tf2-loadout/loadouts";
const ONE: &str = "/api/tf2-loadout/loadouts/l1";

fn catalog() -> Value {
    let hats = (0..70).map(|n| {
        json!({ "id": 500 + n, "n": format!("Hat {n}"), "t": if n == 3 { "Badge" } else { "Hat" }, "q": "unique", "s": "head", "c": 511, "r": ["hat"], "p": 1 })
    });
    let mut items = vec![
        json!({ "id": 13, "n": "Scattergun", "t": "Scattergun", "q": "normal", "s": "primary", "c": 1, "wk": "scattergun", "fz": 1 }),
        json!({ "id": 23, "n": "Pistol", "t": "Pistol", "q": "normal", "s": "secondary", "c": 33 }),
        json!({ "id": 0, "n": "Bat", "t": "Bat", "q": "normal", "s": "melee", "c": 1 }),
        json!({ "id": 45, "n": "Force-A-Nature", "t": "Scattergun", "q": "unique", "s": "primary", "c": 1, "rt": "rare" }),
        json!({ "id": 24, "n": "Revolver", "t": "Revolver", "q": "strange", "s": "primary", "c": 256 }),
        json!({ "id": 4, "n": "Knife", "t": "Knife", "q": "normal", "s": "melee", "c": 256 }),
        json!({ "id": 700, "n": "Ghastly Gibus", "t": "Cosmetic", "q": "vintage", "s": "misc", "c": 511, "r": ["face"], "hr": 1,
            "st": [{ "k": 0, "n": "Plain" }, { "k": 1, "n": "Ghastlier" }] }),
        json!({ "id": 800, "n": "Conga", "t": "Taunt", "q": "unique", "s": "taunt", "c": 511 }),
    ];
    items.extend(hats);
    json!({
        "v": 1, "source": { "label": "the test", "hash": "", "builtAt": "", "hasIcons": false }, "items": items,
        "paints": [{ "id": 5, "n": "Lime", "rgb": "#32cd32" }, { "id": 6, "n": "Pink", "rgb": "#ff69b4" }],
        "effects": [{ "id": 30, "n": "Burning Flames", "category": "cosmetic" }, { "id": 31, "n": "Showstopper", "category": "taunt" }],
        "kits": [{ "id": 90, "n": "Woodland", "w": { "scattergun": "wood" } }], "conflicts": { "face": ["hat"] }
    })
}

fn saved(slots: Value, own: bool) -> Value {
    json!({
        "id": "l1", "slug": "winter", "title": "Winter", "description": "Cold", "tfClass": "scout", "visibility": "PUBLIC", "removed": false,
        "slots": slots, "author": { "id": "a", "name": "Ada", "handle": null, "image": null }, "likeCount": 3, "forkCount": 0, "createdAt": "",
        "updatedAt": "", "forkOf": { "id": "o", "slug": "old", "title": "Old" }, "liked": false, "isOwner": own
    })
}

fn start(path: &str, member: bool, kept: &[(&str, &str)]) -> Page {
    let user = User { id: "u1".into(), name: Some("Ada".into()), ..User::default() };
    Stage::new(Start::with(member.then_some(user), kept).at(path))
}

/// The page with its catalog.
fn open(path: &str, member: bool, kept: &[(&str, &str)]) -> Page {
    let mut page = start(path, member, kept);
    assert!(page.answer("/api/tf2-loadout/catalog", 200, catalog()));
    page
}

fn heard(page: &mut Page, name: &str, data: &Value) {
    page.device(Live::Event(name.into(), data.to_string()));
}

/// What a class's draft in the browser is.
fn draft(page: &Page, class: &str) -> Value {
    let all: Value = serde_json::from_str(&page.stored[DRAFTS]).unwrap();
    all[class].clone()
}

fn slot(page: &mut Page, key: &str) {
    page.press(&Msg::Slot(key.into()));
}

fn last(page: &Page, command: &str) -> String {
    let found = page.commands.iter().rfind(|(name, _)| name == command);
    found.map(|(_, data)| data.clone()).unwrap_or_default()
}

#[test]
fn the_cover_is_the_empty_page() {
    cover::<Previewer>(&Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
}

#[test]
fn a_catalog_that_does_not_come_is_asked_for_again() {
    let mut page = start("/tf2/loadout", false, &[]);
    assert!(page.html.contains("Loading the item catalog…"));
    assert!(page.answer("/api/tf2-loadout/catalog", 500, Value::Null));
    page.press(&Msg::Again);
    assert!(page.answer("/api/tf2-loadout/catalog", 200, catalog()));
    assert!(page.html.contains("Weapons") && page.html.contains("Items from the test"));
}

#[test]
fn a_draft_is_reacts_draft() {
    // As the React version writes it, with something in it that no version knows.
    let kept = r##"{"spy":{"primary":{"item":24,"future":1},"cosmetic1":{"item":501,"paint":5,"effect":30,"fx":{"y":0.25}}},"medic":{},"heavy":{"weird":[1]}}"##;
    let mut page = open("/tf2/loadout", false, &[(DRAFTS, kept), (LAST, "spy")]);
    assert!(
        page.html.contains("Primary: Revolver") && page.html.contains("Hat 1") && page.html.contains("Burning Flames")
    );
    slot(&mut page, "melee");
    page.press(&Msg::Equip(4));
    assert_eq!(draft(&page, "spy")["melee"], json!({ "item": 4 }));
    assert_eq!(draft(&page, "spy")["cosmetic1"], json!({ "item": 501, "paint": 5, "effect": 30, "fx": { "y": 0.25 } }));
    // The others are as they were.
    assert_eq!((draft(&page, "medic"), draft(&page, "heavy")), (json!({}), json!({ "weird": [1] })));

    // A class that was emptied stays empty, and one never touched has its stock weapons.
    page.press(&Msg::Class(TfClass::Medic));
    assert!(page.html.contains("Secondary: empty") || page.html.contains("Cosmetic 1: empty"));
    assert_eq!(page.stored[LAST], "medic");
    page.press(&Msg::Class(TfClass::Scout));
    assert!(page.html.contains("Primary: Scattergun") && page.html.contains("Melee: Bat"));
    page.press(&Msg::Clear);
    assert_eq!(draft(&page, "scout"), json!({}));
    page.press(&Msg::Stock);
    assert!(page.html.contains("Back to the stock loadout.") && draft(&page, "scout")["primary"]["item"] == 13);
    // What is no JSON is no draft.
    assert!(open("/tf2/loadout?class=spy", false, &[(DRAFTS, "{")]).html.contains("Melee: Knife"));
}

#[test]
fn the_picker_shows_sixty_searches_and_warns() {
    let mut page = open("/tf2/loadout?class=scout", false, &[]);
    slot(&mut page, "cosmetic1");
    assert!(page.html.contains("Showing 60 of 71") && page.html.contains("Search 71 items"));
    heard(&mut page, "msg", &json!("More"));
    assert!(page.html.contains("Showing 71 of 71") && !page.html.contains("data-seen"));
    page.press(&Msg::Menu("kind".into()));
    page.press(&Msg::Kind("Badge".into()));
    assert!(
        page.html.contains("Showing 1 of 1")
            && page.html.contains(">Hat 3<")
            && !page.html.contains("role=\"listbox\"")
    );
    page.send(Msg::Kind(String::new()));
    page.send(Msg::Query(" hat 6 ".into()));
    assert!(page.html.contains("Showing 11 of 11"));
    page.send(Msg::Query("nothing such".into()));
    assert!(page.html.contains("No items match."));
    page.send(Msg::Query(String::new()));
    page.press(&Msg::Equip(501));
    assert!(page.html.contains("Hat 1 equipped in Cosmetic 1."));

    // In another slot what cannot be worn with it is yellow, and may be put on all the same.
    slot(&mut page, "cosmetic2");
    let yellow = "color-mix(in srgb, var(--app-warning) 32%";
    assert!(page.html.matches(yellow).count() > 50);
    page.press(&Msg::Equip(501));
    assert!(page.html.contains("Not possible in the game") && page.html.contains("Hat 1 is equipped more than once."));
    page.press(&Msg::Equip(502));
    assert!(page.html.contains("Hat 1 and Hat 2 cover the same part of the body."));
    page.press(&Msg::Empty);
    assert!(!page.html.contains("Not possible") && page.html.contains("Cosmetic 2 emptied."));

    // More slots than the game has.
    page.press(&Msg::AddSlot);
    assert!(page.html.contains("Cosmetic 4: empty"));
    page.press(&Msg::Equip(700));
    page.send(Msg::Slot("cosmetic2".into()));
    page.press(&Msg::Equip(503));
    page.send(Msg::Slot("cosmetic3".into()));
    page.press(&Msg::Equip(504));
    assert!(page.html.contains("4 cosmetics equipped; the game allows 3."));
    // An item of another slot, sent by nobody's press, goes nowhere.
    page.send(Msg::Equip(13));
    assert_eq!(draft(&page, "scout")["cosmetic3"]["item"], 504);
}

#[test]
fn an_item_is_looked_at_before_it_is_put_on() {
    let mut page = open("/tf2/loadout?class=scout", false, &[]);
    slot(&mut page, "primary");
    page.press(&Msg::Look(45));
    assert!(page.html.contains("id=\"look-title\"") && page.html.contains("Scattergun · "));
    assert_eq!(draft(&page, "scout")["primary"]["item"], 13);
    page.press(&Msg::LookEquip);
    assert!(!page.html.contains("aria-modal") && draft(&page, "scout")["primary"]["item"] == 45);
}

#[test]
fn a_phone_has_the_picker_as_a_sheet() {
    let mut page = open("/tf2/loadout?class=scout", false, &[]);
    heard(&mut page, "media", &json!(false));
    assert!(!page.html.contains("Pick a slot on the left"));
    slot(&mut page, "primary");
    assert!(page.html.contains("app-sheet") && page.html.contains("id=\"sheet-title\""));
    page.press(&Msg::Customize(true));
    assert!(page.html.contains("id=\"customize-title\""));
    page.press(&Msg::Customize(false));
    page.press(&Msg::Shut);
    assert!(!page.html.contains("aria-modal"));
}

#[test]
fn what_is_changed_goes_to_the_loadout() {
    let mut page = open("/tf2/loadout?class=scout", false, &[]);
    let change = |page: &mut Page, change| page.press(&Msg::Change(change));
    slot(&mut page, "cosmetic1");
    page.press(&Msg::Equip(501));
    page.press(&Msg::Customize(true));
    page.press(&Msg::Menu("paint".into()));
    page.send(Msg::Find("li".into()));
    assert!(page.html.contains(">Lime<") && !page.html.contains(">Pink<"));
    change(&mut page, Change::Paint(Some(5)));
    assert!(!page.html.contains("role=\"listbox\"") && page.html.contains("Paint: Lime"));
    page.press(&Msg::Menu("effect".into()));
    assert!(!page.html.contains("Showstopper"), "a taunt's");
    change(&mut page, Change::Effect(Some(30)));
    page.send(Msg::Change(Change::Move(1, "0.5".into())));
    page.send(Msg::Change(Change::Move(3, "9".into())));
    page.send(Msg::Change(Change::Move(0, "none".into())));
    assert_eq!(
        draft(&page, "scout")["cosmetic1"],
        json!({ "item": 501, "paint": 5, "effect": 30, "fx": { "y": 0.5, "s": 3 } })
    );
    assert!(page.html.contains("50%") && page.html.contains("3.0×"));
    page.press(&Msg::Menu("effect".into()));
    change(&mut page, Change::Effect(None));
    assert_eq!(draft(&page, "scout")["cosmetic1"], json!({ "item": 501, "paint": 5 }));

    slot(&mut page, "primary");
    page.press(&Msg::Customize(true));
    page.press(&Msg::Menu("kit".into()));
    change(&mut page, Change::Kit(Some(90)));
    page.press(&Msg::Menu("wear".into()));
    change(&mut page, Change::Wear(3));
    page.send(Msg::Change(Change::Seed("12.6".into())));
    page.press(&Msg::Menu("sheen".into()));
    change(&mut page, Change::Sheen(Some(2)));
    page.press(&Msg::Menu("streaker".into()));
    page.send(Msg::Change(Change::Streaker(Some(2002))));
    page.send(Msg::Change(Change::Festive));
    assert_eq!(
        draft(&page, "scout")["primary"],
        json!({ "item": 13, "kit": 90, "wear": 3, "seed": 13, "festive": true, "sheen": 2, "streaker": 2002 })
    );
    change(&mut page, Change::Shuffle);
    assert!(draft(&page, "scout")["primary"]["seed"].as_f64().unwrap() > 13.0);
    page.press(&Msg::Menu("kit".into()));
    change(&mut page, Change::Kit(None));
    page.send(Msg::Change(Change::Festive));
    page.press(&Msg::Menu("sheen".into()));
    change(&mut page, Change::Sheen(None));
    assert_eq!(draft(&page, "scout")["primary"], json!({ "item": 13 }));
}

#[test]
fn a_visitor_signs_in_and_comes_back_to_the_draft() {
    let mut page = open("/tf2/loadout", false, &[]);
    page.press(&Msg::Save);
    assert!(
        page.html.contains("Save loadouts to your account")
            && page.html.contains("callbackURL=%2Ftf2%2Floadout%3Fclass%3Dscout")
    );
    page.press(&Msg::Unsigned);
    page.press(&Msg::Assistant(true));
    page.press(&Msg::Say("Suggest a cosmetic set".into()));
    assert!(page.html.contains("Use the loadout assistant") && page.asked.iter().all(|asked| asked.method == "GET"));
}

#[test]
fn a_loadout_is_saved_and_what_came_after_is_not() {
    let mut page = open("/tf2/loadout?class=scout", true, &[]);
    page.press(&Msg::Save);
    assert!(page.html.contains("value=\"Scout loadout\""));
    page.send(Msg::Title("  ".into()));
    assert!(!page.presses().contains(&"\"Saves\"".to_owned()));
    page.send(Msg::Title(" Winter ".into()));
    page.press(&Msg::Menu("visibility".into()));
    page.press(&Msg::Seen(Visibility::Public));
    page.press(&Msg::Saves);
    // Once, however often it is pressed.
    page.send(Msg::Saves);
    let posts = page.asked.iter().filter(|asked| asked.method == "POST").count();
    assert_eq!(posts, 1);
    let sent = page.asked.last().unwrap().sent();
    assert_eq!(
        (&sent["title"], &sent["tfClass"], &sent["visibility"]),
        (&json!("Winter"), &json!("scout"), &json!("PUBLIC"))
    );
    assert_eq!(sent["slots"]["primary"], json!({ "item": 13 }));

    // While it is on its way the class cannot change, and an item can.
    page.press(&Msg::SaveShut);
    page.send(Msg::Class(TfClass::Spy));
    page.send(Msg::New);
    slot(&mut page, "primary");
    page.press(&Msg::Equip(45));
    assert!(page.answer(LIST, 201, saved(sent["slots"].clone(), true)));
    assert!(page.html.contains("Loadout saved.") && page.html.contains("Primary: Force-A-Nature"));
    assert_eq!(last(&page, "address"), "\"/tf2/loadout?id=l1&class=scout\"");
    // The change is not in what was saved: it can still be.
    page.press(&Msg::Save);
    page.press(&Msg::Saves);
    let again = page.asked.last().unwrap();
    assert_eq!(
        (again.method, again.path.as_str(), &again.sent()["slots"]["primary"]["item"]),
        ("PUT", ONE, &json!(45))
    );
    assert!(page.answer(ONE, 200, saved(json!({}), true)));
    assert!(!page.presses().contains(&"\"Save\"".to_owned()), "all of it is saved");
    page.press(&Msg::Share);
    assert_eq!(last(&page, "share"), "\"/tf2/loadout/l/winter\"");
}

#[test]
fn a_save_that_fails_never_looks_saved() {
    let mut page = open("/tf2/loadout?class=scout", true, &[]);
    page.press(&Msg::Save);
    for (status, answer, said) in [
        (400, json!({ "error": "You can save up to 100 loadouts." }), "You can save up to 100 loadouts."),
        (0, Value::Null, "Could not save the loadout."),
        (200, json!("no loadout"), "Could not save the loadout."),
    ] {
        page.press(&Msg::Saves);
        assert!(page.answer(LIST, status, answer));
        assert!(
            page.html.contains(said) && !page.html.contains("Loadout saved.") && page.html.contains("dialog-title")
        );
        page.wait(7_000.0);
    }
    page.press(&Msg::Saves);
    assert!(page.answer(LIST, 401, Value::Null));
    assert!(page.html.contains("Save loadouts to your account") && !page.html.contains("Loadout saved."));
    assert!(page.html.contains("Save loadout") && draft(&page, "scout")["primary"]["item"] == 13);
}

#[test]
fn a_saved_loadout_is_opened_and_only_by_its_owner() {
    let draft_before = r#"{"scout":{"primary":{"item":45}}}"#;
    // The catalog and the loadout come in any order.
    let mut page = start("/tf2/loadout?id=l1", true, &[(DRAFTS, draft_before)]);
    assert!(page.answer(
        ONE,
        200,
        saved(json!({ "primary": { "item": 13 }, "cosmetic1": { "item": 501, "style": 9 } }), true)
    ));
    assert!(page.answer("/api/tf2-loadout/catalog", 200, catalog()));
    assert!(
        page.html.contains("Winter") && page.html.contains("Primary: Scattergun") && page.html.contains("Save changes")
    );
    assert!(
        !page.presses().contains(&"\"Save\"".to_owned())
            && !page.presses().contains(&kit::act(&Msg::Class(TfClass::Spy)))
    );
    // It is the account's: the draft of the class is left alone.
    slot(&mut page, "melee");
    page.press(&Msg::Equip(0));
    assert_eq!(draft(&page, "scout"), json!({ "primary": { "item": 45 } }));
    page.press(&Msg::Save);
    assert!(page.html.contains("value=\"Winter\"") && page.html.contains(">Cold</textarea>"));
    page.press(&Msg::Saves);
    assert!(page.answer(ONE, 500, Value::Null));
    page.press(&Msg::SaveShut);
    assert!(page.presses().contains(&"\"Save\"".to_owned()), "still to be saved");
    page.press(&Msg::New);
    assert_eq!(last(&page, "address"), "\"/tf2/loadout?class=scout\"");
    assert_eq!(draft(&page, "scout")["melee"]["item"], 0);

    // Until it is here nothing can be changed or written.
    let mut page = open("/tf2/loadout?id=l1", true, &[(DRAFTS, draft_before)]);
    for msg in [
        Msg::Slot("primary".into()),
        Msg::Stock,
        Msg::Clear,
        Msg::AddSlot,
        Msg::Class(TfClass::Spy),
        Msg::Save,
        Msg::Saves,
    ] {
        page.send(msg);
    }
    assert!(page.asked.iter().all(|asked| asked.method == "GET") && page.stored[DRAFTS] == draft_before);
    // Somebody else's is only looked at.
    assert!(page.answer(ONE, 200, saved(json!({ "primary": { "item": 13 } }), false)));
    assert_eq!(page.gone.as_deref(), Some("/tf2/loadout/l/winter"));
    assert!(!page.html.contains("Primary: Scattergun") && page.stored[DRAFTS] == draft_before);

    let mut page = open("/tf2/loadout?id=l1", true, &[(DRAFTS, draft_before)]);
    assert!(page.answer(ONE, 404, Value::Null));
    assert!(page.html.contains("That loadout could not be opened.") && page.html.contains("Primary: Force-A-Nature"));
    assert!(page.html.contains("Save loadout"), "it would be a new one");
}

#[test]
fn the_assistant_suggests_and_is_undone() {
    let mut page = open("/tf2/loadout?class=scout", true, &[]);
    page.press(&Msg::Assistant(true));
    page.send(Msg::Typed(" a hat ".into()));
    page.press(&Msg::Send);
    page.send(Msg::Say("more".into()));
    let sent = page.asked.last().unwrap().sent();
    assert_eq!(
        (&sent["message"], &sent["history"], &sent["slots"]["melee"]["item"]),
        (&json!("a hat"), &json!([]), &json!(0))
    );
    let path = "/api/tf2-loadout/ai";
    let actions = json!([{ "slot": "cosmetic1", "item": 501, "paint": 5 }, { "slot": "cosmetic5", "item": 700 }, { "slot": "melee", "item": 99 }]);
    assert!(page.answer(path, 200, json!({ "reply": "Here.", "actions": actions, "dropped": 0 })));
    assert!(page.html.contains("Here.") && page.html.contains("cosmetic 1 · Lime"));
    page.press(&Msg::Apply(2, Some(0)));
    assert!(
        page.html.contains("Equipped Hat 1.")
            && draft(&page, "scout")["cosmetic1"] == json!({ "item": 501, "paint": 5 })
    );
    page.press(&Msg::Apply(2, None));
    assert!(draft(&page, "scout")["cosmetic5"]["item"] == 700 && page.html.contains("Cosmetic 5: Ghastly Gibus"));
    page.press(&Msg::Undo);
    assert!(draft(&page, "scout")["cosmetic5"].is_null() && draft(&page, "scout")["cosmetic1"]["item"] == 501);
    assert!(!page.presses().contains(&"\"Undo\"".to_owned()));

    page.press(&Msg::Assistant(false));
    page.press(&Msg::Assistant(true));
    page.send(Msg::Say("ghastly".into()));
    assert_eq!(page.asked.last().unwrap().sent()["history"][1], json!({ "role": "assistant", "content": "Here." }));
    assert!(page.answer(path, 200, json!({ "unavailable": true, "reason": "off" })));
    assert!(page.html.contains("names match your words") && page.html.contains("Ghastly Gibus"));
    for (status, said) in [(402, "AI allowance"), (429, "Too many requests"), (500, "Something went wrong asking")] {
        page.send(Msg::Say("again".into()));
        assert!(page.answer(path, status, Value::Null));
        assert!(page.html.contains(said));
    }

    // What was made for one class is not put on another, and neither is what that one had.
    page.press(&Msg::Apply(4, None));
    page.press(&Msg::Assistant(false));
    page.press(&Msg::Class(TfClass::Spy));
    let before = draft(&page, "spy");
    page.press(&Msg::Assistant(true));
    page.send(Msg::Apply(2, None));
    page.send(Msg::Undo);
    assert_eq!(draft(&page, "spy"), before);
}

#[test]
fn the_player_does_what_was_chosen_last() {
    let mut page = open("/tf2/loadout?class=scout", false, &[]);
    assert!(page.game.stage("player").is_none(), "nobody has said that it can be drawn");
    let models = json!({ "ids": ["class_scout", "13", "23", "0", "501", "501_s1", "800"] });
    assert!(page.answer("/api/tf2-loadout/models", 200, models));
    let clips = page.asked.iter().find(|asked| asked.path.contains("anims")).unwrap().path.clone();
    let lists = json!({ "idle": "idle", "clips": { "scout": ["taunt_conga", "stand_secondary", "stand_melee", "run"] }, "taunts": { "800": { "scout": "taunt_conga" } } });
    assert!(page.answer(&clips, 200, lists));
    heard(&mut page, "draws", &json!(true));
    let player = |page: &Page| match &page.game.stage("player").unwrap().show {
        Show::Player(player) => player.clone(),
        Show::Item(_) => panic!("no player"),
    };
    let parts = |page: &Page| player(page).parts.into_iter().map(|part| part.key).collect::<Vec<_>>();
    assert_eq!((parts(&page), player(&page).clip), (vec!["primary:13".to_owned()], None));
    assert!(page.html.contains("id=\"stage-player\"") && page.html.contains("Loading 3D model…"));
    heard(&mut page, "stage", &json!(["player", "ready"]));
    assert!(!page.html.contains("Loading 3D model…"));
    page.press(&Msg::Turned("player".into()));
    assert_eq!(last(&page, "stage-reset"), "\"player\"");

    slot(&mut page, "melee");
    assert_eq!(parts(&page), ["melee:0"]);
    assert!(player(&page).clip.unwrap().contains("stand_melee"));
    slot(&mut page, "taunt1");
    page.press(&Msg::Equip(800));
    assert!(parts(&page).is_empty() && player(&page).clip.unwrap().contains("taunt_conga"), "the weapon is put away");
    page.press(&Msg::Menu("clip".into()));
    page.press(&Msg::Clip(Some(1)));
    assert!(player(&page).clip.unwrap().contains("anim_scout_run") && parts(&page) == ["melee:0"]);
    page.press(&Msg::Team(Team::Blu));
    assert_eq!(page.game.stage("player").unwrap().team, Team::Blu);
    slot(&mut page, "cosmetic1");
    page.press(&Msg::Equip(501));
    assert!(parts(&page).contains(&"cosmetic1:501".to_owned()) && page.game.stage("slot").is_some());

    page.press(&Msg::Customize(true));
    page.press(&Msg::Menu("effect".into()));
    page.press(&Msg::Change(Change::Effect(Some(30))));
    heard(&mut page, "effect", &json!(["customize", true]));
    assert!(page.html.contains("Loading the game’s particle effect…"));
    heard(&mut page, "effect", &json!(["customize", false]));
    assert!(!page.html.contains("Loading the game’s particle effect…"));
    page.press(&Msg::Customize(false));

    // The file of what the pointer rests on is fetched, and of what it only passes is not.
    heard(&mut page, "msg", &json!({ "Hover": "502" }));
    heard(&mut page, "msg", &json!({ "Hover": "501" }));
    page.wait(300.0);
    let fetched: Vec<_> = page.commands.iter().filter(|(name, _)| name == "fetch").collect();
    assert!(fetched.len() == 1 && fetched[0].1.contains("/501.glb"));

    heard(&mut page, "stage", &json!(["player", "failed"]));
    assert!(page.html.contains("This model could not be loaded."));
    heard(&mut page, "draws", &json!(false));
    assert!(page.html.contains("Your browser cannot show 3D models.") && page.game.stage("player").is_none());
}

#[test]
fn a_shared_loadout_is_shown_liked_copied_and_reported() {
    let path = "/api/tf2-loadout/loadouts/winter";
    let slots = json!({ "primary": { "item": 13, "kit": 90, "wear": 2, "festive": true }, "cosmetic1": { "item": 700, "style": 1 }, "cosmetic2": { "item": 501 }, "taunt1": { "item": 12345 } });
    let mut page = start("/tf2/loadout/l/winter", false, &[]);
    assert!(page.answer(path, 200, saved(slots.clone(), false)));
    assert!(
        page.html.contains("Winter")
            && page.html.contains("by Ada")
            && page.html.contains("href=\"/tf2/loadout/l/old\"")
    );
    assert!(page.answer("/api/tf2-loadout/catalog", 200, catalog()));
    for part in [
        "Ghastlier",
        "Woodland · Minimal Wear · Festivized",
        "#12345",
        "Item no longer in the game",
        "cover the same part of the body",
    ] {
        assert!(page.html.contains(part), "{part}");
    }
    assert!(!page.html.contains("Report this loadout"));
    page.press(&Msg::Like);
    assert!(page.html.contains("Like loadouts") && page.html.contains("callbackURL=%2Ftf2%2Floadout%2Fl%2Fwinter"));
    page.press(&Msg::Unsigned);
    page.press(&Msg::Copy);
    assert!(page.html.contains("Copy loadouts to your account"));

    let mut page = open("/tf2/loadout/l/winter", true, &[]);
    assert!(page.answer(path, 200, saved(slots.clone(), false)));
    page.press(&Msg::Like);
    page.send(Msg::Like);
    assert!(page.answer(&format!("{ONE}/like"), 200, json!({ "liked": true, "likeCount": 4 })));
    assert!(page.html.contains("Liked · 4") && !page.answer(&format!("{ONE}/like"), 200, Value::Null));
    page.press(&Msg::Like);
    assert!(page.answer(&format!("{ONE}/like"), 500, Value::Null));
    assert!(page.html.contains("Could not update your like.") && page.html.contains("Liked · 4"));

    let fork = format!("{ONE}/fork");
    page.press(&Msg::Copy);
    assert!(page.answer(&fork, 400, json!({ "error": "Full." })));
    assert!(page.html.contains("Full.") && page.gone.is_none());
    page.press(&Msg::Copy);
    assert!(page.answer(&fork, 200, json!({ "id": "l 2" })));
    assert_eq!(page.gone.as_deref(), Some("/tf2/loadout?id=l%202"));
    assert!(!page.presses().contains(&"\"Copy\"".to_owned()));

    page.press(&Msg::Reporting(true));
    page.send(Msg::Report(tf2_ui::report::Msg::Reason(0)));
    page.send(Msg::Report(tf2_ui::report::Msg::Details(" ads ".into())));
    page.press(&Msg::Report(tf2_ui::report::Msg::Send));
    let sent = page.asked.last().unwrap().sent();
    assert_eq!(sent, json!({ "entityType": "tf2-loadout", "entityId": "l1", "reason": "SPAM", "details": "ads" }));
    assert!(page.answer("/api/moderation/report", 200, json!({ "success": true })));
    assert!(page.html.contains("our team will review this"));

    // One's own is edited, and one that is not there says so.
    let mut page = open("/tf2/loadout/l/winter", true, &[]);
    assert!(page.answer(path, 200, saved(slots, true)));
    assert!(
        page.html.contains("href=\"/tf2/loadout?id=l1\"")
            && !page.html.contains("Edit a copy")
            && !page.html.contains("Report this")
    );
    let mut page = open("/tf2/loadout/l/winter", false, &[]);
    assert!(page.answer(path, 404, Value::Null));
    assert!(page.html.contains("does not exist or is private"));
}
