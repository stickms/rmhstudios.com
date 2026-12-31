//! The settings of a panel.

mod common;

use common::{HEALTH, bring, editor};
use kit::headless::Stage;
use tf2_hud::kv::Doc;
use tf2_hud::view::Tab;
use tf2_hud_editor::core::Side;
use tf2_hud_editor::inspector::Msg as Own;
use tf2_hud_editor::picker::{self, For};
use tf2_hud_editor::{Editor, Msg};

const VALUE: &str = "resource/ui/hudplayerhealth.res#PlayerStatusHealthValue";

fn stage(panel: &str) -> Stage<Editor> {
    let mut stage = editor(None, "/tf2/hud-editor/editor");
    stage.game.core.pick(Some(panel));
    stage.send(Msg::Tab(Tab::Inspector));
    bring(&mut stage);
    stage
}

fn said(stage: &Stage<Editor>, panel: &str, key: &str) -> Option<String> {
    let doc = Doc::read(&*stage.game.core.text(HEALTH).unwrap());
    let top = doc.block()?.key().to_owned();
    Some(doc.at(&[top.as_str(), panel, key])?.value()?.to_owned())
}

#[test]
fn nothing_is_picked() {
    let mut stage = editor(None, "/tf2/hud-editor/editor");
    stage.send(Msg::Tab(Tab::Inspector));
    assert!(stage.html.contains("Click a panel in the preview"));
}

#[test]
fn a_number_is_written_and_explained() {
    let mut stage = stage(VALUE);
    let xpos = For::Key(VALUE.into(), "xpos".into());
    assert!(stage.html.contains(&*maud_escaped(&picker::put(&xpos))));
    stage.send(Msg::Picker(picker::Msg::Put(xpos.clone(), "c-20".into())));
    stage.send(Msg::Picker(picker::Msg::Put(xpos, "c-200".into())));
    assert_eq!(said(&stage, "PlayerStatusHealthValue", "xpos").as_deref(), Some("c-200"));
    assert_eq!(stage.game.core.project.past.len(), 1, "typing is one step");
    assert!(stage.html.contains("-200 units from the centre"));
    stage.send(Msg::Inspector(Own::Looks(Side::X)));
    assert_eq!(stage.game.core.measured, Some((VALUE.into(), Side::X)));
    stage.send(Msg::Inspector(Own::Unlooks));
    assert_eq!(stage.game.core.measured, None);
}

fn maud_escaped(text: &str) -> String {
    kit::html! { (text) }.into_string()
}

#[test]
fn a_property_is_added_changed_and_removed() {
    let mut stage = stage(VALUE);
    // The list is long, and drawn when it is open.
    let offer = Msg::Inspector(Own::Adding("dulltext_not".into()));
    assert!(!stage.presses().contains(&kit::act(&offer)));
    stage.press(&Msg::Menu("add-key".into()));
    stage.press(&Msg::Inspector(Own::Adding("wrap".into())));
    assert!(stage.game.core.menu.is_none());
    stage.press(&Msg::Inspector(Own::Add));
    assert_eq!(said(&stage, "PlayerStatusHealthValue", "wrap").as_deref(), Some("1"));
    stage.send(Msg::Picker(picker::Msg::Tick(For::Key(VALUE.into(), "wrap".into()), "false".into())));
    assert_eq!(said(&stage, "PlayerStatusHealthValue", "wrap").as_deref(), Some("0"));

    stage.send(Msg::Inspector(Own::Other("tabPosition".into(), "3".into())));
    assert_eq!(said(&stage, "PlayerStatusHealthValue", "tabPosition").as_deref(), Some("3"));
    stage.press(&Msg::Inspector(Own::Remove("tabPosition".into())));
    assert_eq!(said(&stage, "PlayerStatusHealthValue", "tabPosition"), None);
}

#[test]
fn a_select_writes_its_choice_and_closes() {
    let mut stage = stage(VALUE);
    stage.press(&Msg::Menu("set-textAlignment".into()));
    let what = For::Key(VALUE.into(), "textAlignment".into());
    stage.press(&Msg::Picker(picker::Msg::Choose(what, "east".into())));
    assert_eq!(said(&stage, "PlayerStatusHealthValue", "textAlignment").as_deref(), Some("east"));
    assert!(!stage.html.contains("data-float="));
}

#[test]
fn a_panel_is_hidden_and_shown_in_its_file() {
    let mut stage = stage(VALUE);
    let shown = stage.game.core.picked().unwrap().shown;
    stage.press(&Msg::Inspector(Own::Force(!shown)));
    assert_eq!(stage.game.core.picked().unwrap().shown, !shown);
    let at = stage.game.core.picked().unwrap().source.start;
    stage.press(&Msg::Inspector(Own::Code));
    assert_eq!(stage.game.core.active.as_deref(), Some(HEALTH));
    assert_eq!(stage.game.core.jump.as_ref().map(|jump| jump.1), Some(at));
    assert_eq!(stage.game.core.prefs.right_tab, Tab::Code);
}

#[test]
fn a_picture_is_shown_or_said_to_be_missing() {
    let image = "resource/ui/hudplayerhealth.res#PlayerStatusHealthImageBG";
    let mut stage = stage(image);
    assert!(stage.html.contains("materials/hud/health_bg"), "its path");
    assert!(stage.html.contains("src=\"data:"), "its picture");
    let what = For::Key(image.into(), "image".into());
    stage.send(Msg::Picker(picker::Msg::Put(what, "../hud/no_such_thing".into())));
    assert!(stage.html.contains("materials/hud/no_such_thing") && stage.html.contains("missing texture"));
}
