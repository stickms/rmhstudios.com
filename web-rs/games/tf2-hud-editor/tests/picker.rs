//! The colour picker, and the lists of fonts and faces.

mod common;

use common::{HEALTH, commands, device, editor};
use kit::headless::Stage;
use serde_json::json;
use tf2_hud::view::Tab;
use tf2_hud_editor::picker::{self, For};
use tf2_hud_editor::{Editor, Msg, inspector, scheme};

const SCHEME: &str = "resource/clientscheme.res";
const VALUE: &str = "resource/ui/hudplayerhealth.res#PlayerStatusHealthValue";

/// The inspector, with the big number of the health picked.
fn stage() -> Stage<Editor> {
    let mut stage = editor(None, "/tf2/hud-editor/editor");
    stage.game.core.pick(Some(VALUE));
    stage.send(Msg::Tab(Tab::Inspector));
    assert!(stage.html.contains("PlayerStatusHealthValue"));
    stage
}

fn color() -> For {
    For::Key(VALUE.into(), "fgcolor".into())
}

fn send(stage: &mut Stage<Editor>, msg: picker::Msg) {
    stage.send(Msg::Picker(msg));
}

fn open(stage: &mut Stage<Editor>) {
    stage.press(&Msg::Picker(picker::Msg::Open(color(), "set-fgcolor".into())));
}

fn steps(stage: &Stage<Editor>) -> usize {
    stage.game.core.project.past.len()
}

fn now(stage: &Stage<Editor>) -> String {
    color().value(&stage.game.core).unwrap()
}

#[test]
fn a_drag_in_the_square_is_one_step_however_slow() {
    let mut stage = stage();
    assert!(!stage.html.contains("data-square"));
    open(&mut stage);
    assert!(stage.html.contains("data-square") && stage.html.contains("data-float=\"set-fgcolor\""));
    let before = now(&stage);
    device(&mut stage, "picker:down", json!([1.0, 0.0]));
    let first = now(&stage);
    stage.wait(5000.0);
    device(&mut stage, "picker:at", json!([0.0, 0.0]));
    assert_eq!(now(&stage), "255 255 255 255");
    stage.wait(5000.0);
    // Out of the square, and it stops at the edge.
    device(&mut stage, "picker:at", json!([1.7, -0.4]));
    assert_eq!(now(&stage), first, "the hue is kept through white");
    device(&mut stage, "picker:up", json!(null));
    assert_eq!(steps(&stage), 1);
    assert_eq!(stage.game.core.prefs.recent_colors, std::slice::from_ref(&first));
    // The next one is another step, even at once.
    device(&mut stage, "picker:down", json!([0.5, 0.5]));
    device(&mut stage, "picker:up", json!(null));
    assert_eq!(steps(&stage), 2);
    stage.send(Msg::Undo);
    stage.send(Msg::Undo);
    assert_eq!(now(&stage), before);
    // What comes late of a drag that is over does nothing.
    device(&mut stage, "picker:at", json!([0.5, 0.5]));
    assert_eq!(now(&stage), before);
}

#[test]
fn a_bar_that_is_held_is_one_step_too() {
    let mut stage = stage();
    open(&mut stage);
    stage.send(Msg::Picker(picker::Msg::Hold));
    assert!(stage.html.contains("data-up="));
    for value in ["200", "100", "0"] {
        send(&mut stage, picker::Msg::Alpha(value.into()));
        stage.wait(3000.0);
    }
    send(&mut stage, picker::Msg::LetGo);
    assert!(!stage.html.contains("data-up="));
    assert!(now(&stage).ends_with(" 0"));
    assert_eq!(steps(&stage), 1);
}

#[test]
fn keys_and_typing_do_what_the_pointer_does() {
    let mut stage = stage();
    open(&mut stage);
    send(&mut stage, picker::Msg::Typed("rgb(0, 0, 255)".into()));
    assert_eq!(now(&stage), "0 0 255 255");
    device(&mut stage, "picker:key", json!(["ArrowDown", true]));
    assert_eq!(now(&stage), "0 0 230 255");
    device(&mut stage, "picker:key", json!(["ArrowLeft", true]));
    assert_eq!(now(&stage), "23 23 230 255");
    send(&mut stage, picker::Msg::Hue("0".into()));
    assert_eq!(now(&stage), "230 23 23 255");
    let had = now(&stage);
    for not_a_color in ["", "blue", "#12"] {
        send(&mut stage, picker::Msg::Typed(not_a_color.into()));
        assert_eq!(now(&stage), had);
    }
}

#[test]
fn a_colour_of_the_scheme_is_written_by_its_name() {
    let mut stage = stage();
    open(&mut stage);
    send(&mut stage, picker::Msg::Search("tandark".into()));
    stage.press(&Msg::Picker(picker::Msg::Set("TanDark".into())));
    assert_eq!(now(&stage), "TanDark");
    assert!(stage.html.contains("aria-pressed=\"true\""));
    // A new one is made of what is shown, and written here, in one step.
    let count = steps(&stage);
    send(&mut stage, picker::Msg::Name("My \"tan\"".into()));
    stage.press(&Msg::Picker(picker::Msg::Keep));
    assert_eq!(now(&stage), "Mytan");
    assert_eq!(stage.game.core.scheme().colors.get("mytan").map(String::as_str), Some("117 107 94 255"));
    assert_eq!(steps(&stage), count + 1);
    stage.send(Msg::Undo);
    assert!(!stage.game.core.text(SCHEME).unwrap().contains("Mytan"));
}

#[test]
fn one_picker_is_open_at_a_time() {
    let mut stage = stage();
    open(&mut stage);
    stage.press(&Msg::Picker(picker::Msg::Open(For::Key(VALUE.into(), "font".into()), "set-font".into())));
    assert_eq!(stage.html.matches("data-float=").count(), 1);
    assert!(stage.html.contains("data-float=\"set-font\""));
    send(&mut stage, picker::Msg::Search("HudFontBig".into()));
    let font = For::Key(VALUE.into(), "font".into());
    stage.press(&Msg::Picker(picker::Msg::Set("HudFontBig".into())));
    assert_eq!(font.value(&stage.game.core).as_deref(), Some("HudFontBig"));
    assert!(!stage.html.contains("data-float="), "a font is picked once");
    // The keyboard goes back to the button.
    assert_eq!(commands(&mut stage, "picker:back"), [json!("set-font")]);
    // The button that opened it closes it, and it goes with its panel.
    open(&mut stage);
    open(&mut stage);
    assert!(!stage.html.contains("data-float="));
    open(&mut stage);
    stage.game.core.pick(None);
    stage.send(Msg::Close);
    assert!(!stage.html.contains("data-float="));
}

#[test]
fn a_colour_cannot_name_itself() {
    let mut stage = stage();
    stage.send(Msg::Tab(Tab::Scheme));
    let tan = || For::Color("TanDark".into());
    stage.send(Msg::Scheme(scheme::Msg::Search("tandark".into())));
    let before = tan().value(&stage.game.core).unwrap();
    stage.press(&Msg::Picker(picker::Msg::Open(tan(), "scheme-color-tandark".into())));
    send(&mut stage, picker::Msg::Set("TanDark".into()));
    assert_eq!(tan().value(&stage.game.core).unwrap(), before);
    assert!(stage.html.contains("TanDark cannot point at itself"));
    send(&mut stage, picker::Msg::Set("White".into()));
    assert_eq!(tan().value(&stage.game.core).unwrap(), "White");
    // Everything that names it follows, and the picker shows what it comes to.
    assert!(stage.html.contains("value=\"#ebebeb\""));
}

#[test]
fn a_panel_in_a_block_has_the_scope_that_was_chosen() {
    use tf2_hud::view::BlockScope;
    use tf2_hud_editor::blocks;
    let mut stage = stage();
    stage.send(Msg::Tab(Tab::Blocks));
    stage.press(&Msg::Blocks(blocks::Msg::Make));
    stage.send(Msg::Tab(Tab::Inspector));
    let count = steps(&stage);
    open(&mut stage);
    // This panel alone: from the first move on it has its own value, and the drag is still one step.
    stage.send(Msg::Inspector(inspector::Msg::Scope(BlockScope::Panel)));
    device(&mut stage, "picker:down", json!([0.2, 0.2]));
    device(&mut stage, "picker:at", json!([0.4, 0.4]));
    device(&mut stage, "picker:up", json!(null));
    assert_eq!(steps(&stage), count + 1);
    let blocks = stage.game.core.blocks();
    assert_eq!(blocks[0].members[0].pinned, ["fgcolor"]);
    assert_ne!(blocks[0].shared.get("fgcolor"), Some(&now(&stage)));
    assert!(stage.game.core.text(HEALTH).unwrap().contains(&now(&stage)));
}
