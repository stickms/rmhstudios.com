//! The screens, drawn and pressed without a browser.

use kit::cx::User;
use kit::headless::{self, Stage};
use kit::{Game, Start, diff};
use rmhcharacters::engine::types::*;
use rmhcharacters::ui::{App, Edit, ImportMsg, Msg, Route, Tab, dialog, editor, party, rolls};
use serde_json::{Value, json};

#[test]
fn cover() {
    headless::cover::<App>(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
}

fn member() -> Stage<App> {
    let user = User { id: "u1".into(), name: Some("Ada".into()), ..User::default() };
    Stage::new(Start::with(Some(user), &[]))
}

fn shown(stage: &Stage<App>) -> String {
    let html = stage.game.view().into_string();
    diff::check(&html).unwrap();
    html
}

#[track_caller]
fn has(stage: &Stage<App>, text: &str) {
    let html = shown(stage);
    assert!(html.contains(text), "no {text:?} in {html}");
}

/// A member whose roster has arrived, empty.
fn ready() -> Stage<App> {
    let mut stage = member();
    assert!(stage.answer("/api/rmhcharacters/characters", 200, json!({ "characters": [] })));
    stage
}

#[test]
fn a_visitor_is_asked_to_sign_in() {
    let mut stage = Stage::<App>::new(Start::with(None, &[]));
    has(&stage, "Sign in to build your characters");
    has(&stage, "/login?callbackURL=%2Frmhcharacters");
    assert!(!stage.answer("/api/rmhcharacters/characters", 200, json!({ "characters": [] })));
}

#[test]
fn the_roster_loads_or_says_it_could_not() {
    let mut stage = member();
    has(&stage, "data-slot=\"skeleton\"");
    stage.answer("/api/rmhcharacters/characters", 500, json!({}));
    has(&stage, "Your characters could not be loaded.");
    stage.send(Msg::Retry);
    stage.answer("/api/rmhcharacters/characters", 200, json!({ "characters": [] }));
    has(&stage, "No characters yet");
}

/// The body of the last save.
fn saved(stage: &mut Stage<App>) -> Value {
    stage.wait(2000.0);
    let save = stage.asked.iter().rev().find(|a| a.method == "PUT").expect("a save");
    save.sent()["character"].clone()
}

fn choose(stage: &mut Stage<App>, edits: Vec<Edit>) {
    for edit in edits {
        stage.send(Msg::Edit(edit));
        shown(stage);
    }
}

#[test]
fn a_fighter_is_built_played_and_saved() {
    let mut stage = ready();
    stage.send(Msg::Create(GameSystem::Dnd5e));
    has(&stage, "New character — start on the Build tab");
    let d = rmhcharacters::engine::data::dnd5e();
    choose(
        &mut stage,
        vec![
            Edit::Name("Brom".into()),
            Edit::Species(d.species[0].id.to_string()),
            Edit::Background5(d.backgrounds[0].id.to_string()),
            Edit::AddClass("fighter".into()),
            Edit::ClassLevel("fighter".into(), 4),
            Edit::AbilityMethod("pointbuy".into()),
            Edit::Skill("athletics".into()),
        ],
    );
    has(&stage, "Level up");
    for tab in Tab::ALL {
        stage.send(Msg::Tab(tab));
        shown(&stage);
    }
    stage.send(Msg::Tab(Tab::Sheet));
    choose(&mut stage, vec![Edit::Condition("Prone".into())]);
    stage.send(Msg::Draft("amount".into(), "5".into()));
    choose(&mut stage, vec![Edit::Hp(-1)]);
    stage.send(Msg::Draft("free".into(), "3d6+2".into()));
    stage.send(Msg::Roll(rolls::Msg::Free));
    has(&stage, "Roll log (1)");
    stage.send(Msg::Draft("free".into(), "nonsense".into()));
    stage.send(Msg::Roll(rolls::Msg::Free));
    has(&stage, "That is not dice notation.");

    stage.send(Msg::Editor(editor::Msg::Rest));
    has(&stage, "Short Rest");
    stage.send(Msg::Roll(rolls::Msg::RestCount(10, 2)));
    stage.send(Msg::Roll(rolls::Msg::RestRun));
    has(&stage, "You healed");
    stage.key("Escape");

    stage.send(Msg::Editor(editor::Msg::LevelUp));
    has(&stage, "Level up to 5");
    stage.send(Msg::Editor(editor::Msg::LevelApply));
    let c = saved(&mut stage);
    assert_eq!(c["name"], "Brom");
    assert_eq!(c["classes"][0]["level"], 5);
    assert_eq!(c["hitDiceUsed"], 2);
    has(&stage, "Saving");

    stage.send(Msg::Editor(editor::Msg::Export));
    has(&stage, "Export character");
    stage.send(Msg::Dialog(dialog::Msg::Close));
    stage.send(Msg::Go(Route::Roster));
    has(&stage, "Brom");
    let id = c["id"].as_str().unwrap().to_owned();
    stage.send(Msg::Duplicate(id.clone()));
    has(&stage, "Brom (copy)");
    stage.send(Msg::AskDelete(id.clone()));
    has(&stage, "Delete this character?");
    stage.send(Msg::Dialog(dialog::Msg::Ok));
    assert!(stage.asked.iter().any(|a| a.method == "DELETE" && a.path.ends_with(&id)));
}

#[test]
fn a_pathfinder_character_is_built() {
    let mut stage = ready();
    stage.send(Msg::Create(GameSystem::Pf2e));
    let d = rmhcharacters::engine::data::pf2e();
    let wizard = d.classes.iter().find(|k| &*k.id == "wizard").unwrap_or(&d.classes[0]);
    choose(
        &mut stage,
        vec![
            Edit::Ancestry(d.ancestries[0].id.to_string()),
            Edit::Heritage(d.ancestries[0].heritages[0].id.to_string()),
            Edit::BackgroundPf(d.backgrounds[0].id.to_string()),
            Edit::Class(wizard.id.to_string()),
            Edit::Level(5),
            Edit::LevelBoost(1, Ability::Int),
            Edit::Trained("arcana".into()),
        ],
    );
    for tab in Tab::ALL {
        stage.send(Msg::Tab(tab));
        shown(&stage);
    }
    stage.send(Msg::Draft("lore".into(), "Warfare".into()));
    choose(&mut stage, vec![Edit::AddLore]);
    stage.send(Msg::Editor(editor::Msg::LevelUp));
    has(&stage, "Level up to 6");
    stage.send(Msg::Editor(editor::Msg::LevelApply));
    let c = saved(&mut stage);
    assert_eq!(c["level"], 6);
    assert!(c["lores"].as_array().unwrap().iter().any(|l| l == "Warfare Lore"));
}

#[test]
fn a_file_is_imported_and_a_bad_one_refused() {
    let mut stage = ready();
    stage.send(Msg::Import(ImportMsg::Open));
    stage.send(Msg::Import(ImportMsg::File("{}".into())));
    has(&stage, "not a character file");
    let text = r#"{"format":"rmhcharacters","version":1,"character":{"system":"dnd5e","id":"a","name":"Imported"}}"#;
    stage.send(Msg::Import(ImportMsg::File(text.into())));
    has(&stage, "Imported");
}

#[test]
fn the_advisor_is_asked() {
    let mut stage = ready();
    stage.send(Msg::Create(GameSystem::Dnd5e));
    stage.send(Msg::Tab(Tab::Advisor));
    stage.send(Msg::Draft("advisor".into(), "What next?".into()));
    stage.send(Msg::Advice(rmhcharacters::ui::AdviceMsg::Send));
    has(&stage, "Reading your sheet");
    stage.answer("/api/rmhcharacters/advisor", 200, json!({ "answer": "**Take** a feat.", "recommendations": [{ "kind": "feat", "name": "Alert", "why": "Fast." }] }));
    has(&stage, "<strong>Take</strong>");
    has(&stage, "Recommended");
}

fn detail(role: &str) -> Value {
    json!({ "party": {
        "id": "p1", "name": "Tuesday", "system": "dnd5e", "role": role, "gm": "Grim", "inviteCode": "abcdefgh1234",
        "members": [{ "userId": "u2", "name": "Bo", "joinedAt": 1, "isGm": false, "sheetShared": true,
            "summary": { "system": "dnd5e", "name": "Vex", "level": 3, "ancestry": "Elf", "classes": [{ "name": "Rogue", "level": 3 }],
                "ac": 15, "hp": { "current": 20, "max": 24, "temp": 0 }, "conditions": [], "perception": 14, "speed": 30, "initiative": 3 } }],
        "order": [], "turnIndex": 0, "orderVersion": 1 } })
}

#[test]
fn the_game_master_runs_a_party() {
    let mut stage = ready();
    stage.send(Msg::Go(Route::Parties));
    stage.answer("/api/rmhcharacters/parties", 200, json!({ "parties": [] }));
    has(&stage, "No parties yet");
    stage.send(Msg::Go(Route::Party { id: "p1".into() }));
    stage.answer("/api/rmhcharacters/parties/p1", 200, detail("gm"));
    stage.answer(
        "/api/rmhcharacters/parties/p1/rolls",
        200,
        json!({ "rolls": [], "next": null, "mine": { "characterId": null } }),
    );
    has(&stage, "Vex");
    has(&stage, "No rolls yet.");
    stage.send(Msg::Party(party::Msg::AddParty));
    stage.send(Msg::Party(party::Msg::SaveOrder));
    let write = stage.asked.iter().rev().find(|a| a.path.ends_with("/order")).expect("a write");
    assert_eq!(write.sent()["op"], "set");
    assert_eq!(write.sent()["initiative"][0]["userId"], "u2");
    for msg in [party::Msg::AskRename, party::Msg::AskRotate, party::Msg::AskDelete, party::Msg::AskRemove("u2".into())]
    {
        stage.send(Msg::Party(msg));
        has(&stage, "aria-modal");
        stage.key("Escape");
    }
    stage.send(Msg::Party(party::Msg::OpenSheet("u2".into())));
    stage.answer("/api/rmhcharacters/parties/p1/sheet/u2", 404, json!({}));
    has(&stage, "This sheet is not available.");
}

#[test]
fn an_invitation_is_opened() {
    let mut stage = member();
    stage.send(Msg::Address(Route::read("?party=abcdefgh1234", "")));
    stage.answer("/api/rmhcharacters/characters", 200, json!({ "characters": [] }));
    stage.answer(
        "/api/rmhcharacters/party-join?code=abcdefgh1234",
        200,
        json!({ "party": { "name": "Tuesday", "system": "pf2e", "gm": "Grim", "players": 1, "max": 8 } }),
    );
    has(&stage, "Join Tuesday");
    has(&stage, "You have no character for this game yet.");
}

#[test]
fn the_address_names_the_screen() {
    assert_eq!(Route::read("", "#c=a-1&p=b_2"), Route::Character { id: "a-1".into(), party: Some("b_2".into()) });
    assert_eq!(Route::read("", "#parties"), Route::Parties);
    assert_eq!(Route::read("?party=short", "#p=x"), Route::Party { id: "x".into() });
    assert_eq!(Route::read("", "#c=<"), Route::Roster);
}
