//! The scheme's colours, fonts and borders.

mod common;

use common::editor;
use kit::headless::Stage;
use tf2_hud::view::Tab;
use tf2_hud_editor::picker::{self, For};
use tf2_hud_editor::scheme::{Measure, Msg as Own, Tab as Part};
use tf2_hud_editor::{Editor, Msg};

const SCHEME: &str = "resource/clientscheme.res";

fn stage(part: Part) -> Stage<Editor> {
    let mut stage = editor(None, "/tf2/hud-editor/editor");
    stage.send(Msg::Tab(Tab::Scheme));
    stage.press(&Msg::Scheme(Own::Tab(part)));
    stage
}

#[test]
fn a_colour_is_found_changed_and_added() {
    let mut stage = stage(Part::Colors);
    stage.send(Msg::Scheme(Own::Search("orange".into())));
    let first = stage.html.split("id=\"scheme-color-").nth(1).unwrap().split('"').next().unwrap().to_owned();
    assert!(first.contains("orange"));
    stage.send(Msg::Scheme(Own::Search("no such colour".into())));
    assert!(stage.html.contains("No colours match."));
    stage.send(Msg::Scheme(Own::Search(String::new())));
    stage.send(Msg::Scheme(Own::Name("New one!".into())));
    stage.press(&Msg::Scheme(Own::Add));
    assert_eq!(For::Color("Newone".into()).value(&stage.game.core).as_deref(), Some("255 255 255 255"));
}

#[test]
fn a_long_list_is_drawn_in_parts() {
    let mut stage = stage(Part::Fonts);
    let count = |stage: &Stage<Editor>| stage.html.matches("aria-label=\"Edit font “").count();
    let all = stage.game.core.scheme().font_names.len();
    let first = count(&stage);
    assert!(first < all && stage.html.contains("data-seen="));
    for _ in 0..all {
        if !stage.html.contains("data-seen=") {
            break;
        }
        stage.send(Msg::Scheme(Own::More));
    }
    assert_eq!(count(&stage), all);
}

#[test]
fn what_the_picked_panel_uses_is_marked() {
    let mut stage = stage(Part::Fonts);
    assert!(!stage.html.contains("used by"));
    stage.game.core.pick(Some("resource/ui/hudplayerhealth.res#PlayerStatusHealthValue"));
    stage.send(Msg::Scheme(Own::Search("HudClassHealth".into())));
    assert!(stage.html.contains("used by font"));
}

#[test]
fn a_font_is_edited_face_by_face() {
    let mut stage = stage(Part::Fonts);
    stage.send(Msg::Scheme(Own::Name("Mine".into())));
    stage.press(&Msg::Scheme(Own::Add));
    assert!(stage.html.contains("Edit font “Mine”") && stage.html.contains("aria-modal"));
    let faces = |stage: &Stage<Editor>| stage.game.core.scheme().fonts.get("mine").cloned().unwrap();
    let set = |stage: &mut Stage<Editor>, msg| stage.send(Msg::Scheme(msg));
    set(&mut stage, Own::Number(0, Measure::Tall, "900".into()));
    set(&mut stage, Own::Number(0, Measure::Weight, "700".into()));
    set(&mut stage, Own::Number(0, Measure::Weight, "".into()));
    set(&mut stage, Own::Flag(0, "outline".into(), "true".into()));
    set(&mut stage, Own::Flag(0, "antialias".into(), "false".into()));
    set(&mut stage, Own::Number(0, Measure::From, "700".into()));
    let one = &faces(&stage)[0];
    assert_eq!((one.tall, one.weight, one.outline, one.antialias), (400.0, 700.0, true, false));
    assert_eq!(one.yres, Some([700.0, 10_000.0]));
    stage.press(&Msg::Scheme(Own::Scales(0)));
    stage.press(&Msg::Scheme(Own::AddFace));
    let all = faces(&stage);
    assert_eq!((all.len(), all[0].yres, all[1].tall), (2, None, 400.0));

    // A face is typed, or picked from those there are. Without a name it would be gone.
    let face = For::Face("Mine".into(), 1);
    stage.send(Msg::Picker(picker::Msg::Put(face.clone(), "".into())));
    assert_eq!(faces(&stage).len(), 2);
    stage.press(&Msg::Picker(picker::Msg::Open(face, "face-1".into())));
    stage.press(&Msg::Picker(picker::Msg::Set("TF2 Build".into())));
    assert_eq!(faces(&stage)[1].name, "TF2 Build");
    stage.press(&Msg::Scheme(Own::Done));
    assert!(!stage.html.contains("aria-modal"));
}

#[test]
fn borders_are_drawn() {
    let mut stage = stage(Part::Borders);
    let scheme = stage.game.core.scheme().clone();
    let seen = |color: &str| scheme.color(Some(color)).is_some_and(|color| color.a > 0.0);
    let lines = scheme.borders.iter().find(|(_, border)| border.left.iter().any(|layer| seen(&layer.color)));
    stage.send(Msg::Scheme(Own::Search(lines.unwrap().0.to_owned())));
    assert!(stage.html.contains("viewBox=\"0 0 96 48\"") && stage.html.contains("<rect "));
}

#[test]
fn a_look_is_asked_of_the_assistant() {
    let mut stage = stage(Part::Colors);
    stage.send(Msg::Scheme(Own::Look("  dark teal ".into())));
    stage.press(&Msg::Scheme(Own::Recolour));
    // The assistant has it, and no file has changed.
    assert!(stage.game.core.project.overlay.is_empty());
    assert_eq!(stage.game.core.text(SCHEME), stage.game.core.base.text(SCHEME).cloned());
}
