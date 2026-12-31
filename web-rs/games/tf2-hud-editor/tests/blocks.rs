//! Panels that are edited together.

mod common;

use common::{bring, commands, device, editor};
use kit::headless::Stage;
use tf2_hud::blocks::{Block, FILE};
use tf2_hud::view::Tab;
use tf2_hud_editor::blocks::{How, Job, Msg as Own};
use tf2_hud_editor::picker::{self, For};
use tf2_hud_editor::{Editor, Msg};

const OF: &str = "resource/ui/hudplayerhealth.res#";
const PANELS: [&str; 2] = ["PlayerStatusHealthValue", "PlayerStatusMaxHealthValue"];

fn stage() -> Stage<Editor> {
    let mut stage = editor(None, "/tf2/hud-editor/editor");
    stage.send(Msg::Tab(Tab::Blocks));
    stage
}

fn blocks(stage: &Stage<Editor>) -> Vec<Block> {
    stage.game.core.blocks()
}

/// A block of the two numbers of the health.
fn made() -> (Stage<Editor>, String) {
    let mut stage = stage();
    stage.game.core.pick_all(PANELS.map(|panel| [OF, panel].concat()));
    stage.send(Msg::Blocks(Own::Name("Health".into())));
    stage.press(&Msg::Blocks(Own::Make));
    let id = blocks(&stage)[0].id.clone();
    (stage, id)
}

fn value(stage: &Stage<Editor>, panel: &str, key: &str) -> String {
    For::Key([OF, panel].concat(), key.into()).value(&stage.game.core).unwrap()
}

#[test]
fn a_block_is_made_of_what_is_picked() {
    let (stage, id) = made();
    let block = &blocks(&stage)[0];
    assert_eq!((block.name.as_str(), block.members.len()), ("Health", 2));
    assert_eq!(stage.game.core.block.as_deref(), Some(id.as_str()), "it is open");
    assert!(stage.html.contains("Shared values") && stage.html.contains("2 panels"));
}

#[test]
fn a_value_of_the_block_goes_to_all_of_it() {
    let (mut stage, id) = made();
    stage.press(&Msg::Menu("share-key".into()));
    stage.press(&Msg::Blocks(Own::Adding("zpos".into())));
    stage.press(&Msg::Blocks(Own::Share(id.clone())));
    let steps = stage.game.core.project.past.len();
    stage.send(Msg::Picker(picker::Msg::Put(For::Shared(id.clone(), "zpos".into()), "42".into())));
    assert_eq!(PANELS.map(|panel| value(&stage, panel, "zpos")), ["42", "42"]);
    assert_eq!(stage.game.core.project.past.len(), steps + 1);

    // One is changed by hand.
    let path = "resource/ui/hudplayerhealth.res";
    let text = stage.game.core.text(path).unwrap().replacen("\"42\"", "\"7\"", 1);
    let text = if text.contains("\"7\"") { text } else { text.replacen("42", "7", 1) };
    let mut cx = kit::Cx::new(stage.now, 0.0, 1);
    stage.game.core.write(&mut cx, path, &text, None);
    stage.send(Msg::Close);
    assert!(stage.html.contains("1 panel has a different value") && stage.html.contains("Differs from the block"));
    let odd = PANELS.iter().position(|panel| value(&stage, panel, "zpos") == "7").unwrap();
    let member = blocks(&stage)[0].members.iter().find(|one| one.path.last().unwrap() == PANELS[odd]).unwrap().id();
    stage.press(&Msg::Blocks(Own::Settle(id.clone(), member.clone(), "zpos".into(), How::Keep)));
    assert!(!stage.html.contains("Differs from the block"));
    stage.press(&Msg::Blocks(Own::Follow(id.clone(), member.clone(), "zpos".into())));
    assert_eq!(value(&stage, PANELS[odd], "zpos"), "42");

    stage.press(&Msg::Blocks(Own::Unshare(id.clone(), "zpos".into())));
    assert_eq!(value(&stage, PANELS[0], "zpos"), "42", "it keeps what it has");
    stage.press(&Msg::Blocks(Own::Leave(id.clone(), member)));
    assert_eq!(blocks(&stage)[0].members.len(), 1);
    stage.press(&Msg::Blocks(Own::Delete(id)));
    assert!(blocks(&stage).is_empty() && stage.game.core.block.is_none());
}

#[test]
fn a_panel_is_in_one_block_at_most() {
    let (mut stage, _) = made();
    stage.press(&Msg::Blocks(Own::Make));
    assert_eq!(blocks(&stage).len(), 1);
    assert!(stage.html.contains("Nothing to group"));
}

#[test]
fn panels_are_brought_into_line() {
    let (mut stage, _) = made();
    stage.press(&Msg::Blocks(Own::Arrange(0)));
    let left = PANELS.map(|panel| stage.game.core.panel(&[OF, panel].concat()).unwrap().rect.x);
    assert!((left[0] - left[1]).abs() <= 3.0, "{left:?}");
    // One panel has nothing to stand in line with.
    stage.game.core.block = None;
    stage.game.core.pick(Some(&[OF, PANELS[0]].concat()));
    stage.send(Msg::Close);
    assert!(!stage.presses().contains(&kit::act(&Msg::Blocks(Own::Arrange(0)))));
}

#[test]
fn a_preset_waits_for_its_files() {
    let mut stage = stage();
    stage.press(&Msg::Blocks(Own::Start(Job::Preset("meter-bars".into()))));
    assert!(blocks(&stage).is_empty() && stage.html.contains("Finding…"));
    bring(&mut stage);
    stage.wait(1.0);
    let block = &blocks(&stage)[0];
    assert_eq!(block.preset.as_deref(), Some("meter-bars"));
    assert!(block.members.len() > 3 && !stage.html.contains("Finding…"));
    let id = block.id.clone();
    stage.press(&Msg::Blocks(Own::Start(Job::Find(id))));
    stage.wait(1.0);
    assert!(stage.html.contains("No new panels found."));
    assert!(commands(&mut stage, "base").is_empty());
}

#[test]
fn files_that_cannot_be_had_are_gone_without() {
    let mut stage = stage();
    stage.press(&Msg::Blocks(Own::Start(Job::Preset("meter-bars".into()))));
    for wanted in commands(&mut stage, "base") {
        device(&mut stage, "base", wanted[0].clone());
    }
    stage.wait(1.0);
    assert!(!stage.html.contains("Finding…") && stage.html.contains("Nothing to group"));
}

#[test]
fn the_name_of_a_block_is_typed_in_one_step() {
    let (mut stage, id) = made();
    let steps = stage.game.core.project.past.len();
    for name in ["Hea", "He", "  "] {
        stage.send(Msg::Blocks(Own::Rename(id.clone(), name.into())));
    }
    assert_eq!(blocks(&stage)[0].name, "He", "a block has a name");
    assert_eq!(stage.game.core.project.past.len(), steps + 1);
    assert!(stage.game.core.text(FILE).is_some());
}

#[test]
fn the_inspector_says_what_block_a_panel_is_in() {
    let (mut stage, id) = made();
    stage.game.core.block = None;
    stage.send(Msg::Tab(Tab::Inspector));
    assert!(stage.html.contains("Edits change the whole block") && stage.html.contains("Follows the block"));
    stage.press(&Msg::Blocks(Own::Show(id.clone())));
    assert_eq!((stage.game.core.block.as_deref(), stage.game.core.prefs.right_tab), (Some(id.as_str()), Tab::Blocks));
}
