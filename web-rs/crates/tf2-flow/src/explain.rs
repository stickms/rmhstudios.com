//! The help bubbles of a "?" (`CExplanationPopup`): popups of the screen's own file, one after the other, each with a tail
//! to what it is about. One whose file says `res_file_controls` has its contents from a file for all of them, and is as
//! high as its words. In the game each grows out of its tail; here it is simply open.

use std::collections::HashMap;

use tf2_hud::js::{Named, units};
use tf2_hud::layout::Dim;
use tf2_hud::scene::{ImageOp, Op, Panel, Point, Scene};

use crate::common::{Common, Fill, embed, keys, num, props, rect, yes};
use crate::scene::{Target, is};

const CONTENTS: &str = "resource/ui/explanationpopup.res";
/// Those over the dashboard's side panels.
pub const GLOBAL: &str = "resource/ui/globalexplanations.res";
pub const FILES: [&str; 2] = [CONTENTS, GLOBAL];

const TAIL: &str = "materials/vgui/callout_tail";
/// More than any "?" has. Each looks for the next in the whole file.
const MOST: usize = 64;

/// The popups that a "?" goes through.
pub fn chain(common: &Common, file: &str, first: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut next = first.to_owned();
    while !next.is_empty() && !out.contains(&next) && out.len() < MOST {
        let Some(own) = common.props(file, &next) else { break };
        out.push(next);
        next = own.get("next_explanation").unwrap_or_default().to_owned();
    }
    out
}

/// Opens one of the popups, from 0. Gives its name, or None when there is none.
pub(crate) fn fill(common: &Common, fill: &mut Fill, file: &str, first: &str, index: usize) -> Option<String> {
    let chain = chain(common, file, first);
    let name = chain.get(index)?;
    let own = common.props(file, name)?;
    let wide = own.num("end_wide", 250.0);
    let mut tall = own.num("end_tall", 140.0);
    if own.num("res_file_controls", 0.0) != 0.0 {
        let words = |key: &str| {
            let raw = own.get(key).unwrap_or_default();
            raw.strip_prefix('#').map_or_else(|| raw.to_owned(), |token| common.text(token, ""))
        };
        let body = words("explanation_body");
        let label = common.props(CONTENTS, "TextLabel").unwrap_or_default();
        let font = common.font(label.get("font").unwrap_or("HudFontSmall"));
        let px = common.units(font.map_or(24.0, |(_, px)| px));
        // No text is measured: a letter is about half as wide as it is high.
        let per_line = ((wide - 20.0) / (px * 0.5)).floor().max(8.0);
        let lines: f64 = body.split('\n').map(|line| (units(line) as f64 / per_line).ceil().max(1.0)).sum();
        tall = label.num("ypos", 45.0) + lines * px * 1.1 + 30.0;
        fill.var("title", words("explanation_title"));
        fill.var("body", body);
        let mut content = embed(CONTENTS);
        // `OnSizeChanged` keeps these in the corners.
        content.panels = [
            ("prevbutton", keys!["visible": yes(index > 0), "xpos": "0", "ypos": "rs1"]),
            ("nextbutton", keys!["visible": yes(index + 1 < chain.len()), "xpos": "rs1", "ypos": "rs1"]),
            ("positionlabel", keys!["visible": yes(chain.len() > 1), "ypos": "rs1"]),
            ("closebutton", keys!["xpos": "rs1", "ypos": "0"]),
        ]
        .into_iter()
        .map(|(name, keys)| (name.to_owned(), props(&keys)))
        .collect::<Named<_>>();
        fill.embed(file, name, vec![content]);
    }
    fill.var("explanationnumber", [&(index + 1).to_string(), "/", &chain.len().to_string()].concat());
    fill.set(
        file,
        name,
        &keys![
            "controlname": "EditablePanel", "visible": "1", "xpos": own.get("end_x").unwrap_or("0"),
            "ypos": own.get("end_y").unwrap_or("0"), "wide": num(wide), "tall": num(tall),
        ],
    );
    Some(name.clone())
}

fn is_popup(panel: &Panel, file: &str, name: &str) -> bool {
    panel.file == file && is(&panel.name, name)
}

/// Its tail, behind it (`CExplanationPopup::PositionCallout`).
pub(crate) fn tail(common: &Common, scene: &mut Scene, file: &str, name: &str) {
    let Some(at) = scene.nodes.iter().position(|panel| is_popup(panel, file, name)) else { return };
    let Some(own) = common.props(file, name) else { return };
    let popup = &scene.nodes[at];
    let parent = popup.parent_id.as_ref().and_then(|id| scene.nodes.iter().find(|panel| panel.id == *id));
    let screen = common.screen;
    let parent = parent.map_or(rect(0.0, 0.0, screen.w, screen.h), |parent| parent.rect);
    let boxed = popup.rect;
    let along = |key: &str, size: f64| Dim::read(own.get(key)).place(size, common.scale(), 0.0);
    let tip = Point {
        x: parent.x + along("callout_inparents_x", parent.w),
        y: parent.y + along("callout_inparents_y", parent.h),
    };
    let part = |n: f64| n * screen.w / 640.0;
    let start = |to: f64, from: f64, size: f64| {
        from + (to - from - part(10.0)).max(part(15.0)).min((size - part(35.0)).max(part(15.0)))
    };
    // It leaves the side that the tip is beyond, or else the top or the bottom.
    let (a, b) = if tip.x >= boxed.x && tip.x <= boxed.x + boxed.w {
        let y = if tip.y > boxed.y { boxed.y + boxed.h } else { boxed.y };
        let x = start(tip.x, boxed.x, boxed.w);
        (Point { x, y }, Point { x: x + part(20.0), y })
    } else {
        let x = if tip.x > boxed.x { boxed.x + boxed.w } else { boxed.x };
        let y = start(tip.y, boxed.y, boxed.h);
        (Point { x, y }, Point { x, y: y + part(20.0) })
    };
    let (left, top) = (tip.x.min(a.x).min(b.x), tip.y.min(a.y).min(b.y));
    let whole = rect(left, top, tip.x.max(a.x).max(b.x) - left, tip.y.max(a.y).max(b.y) - top);
    let image = ImageOp { rect: whole, path: TAIL.into(), tail: Some([tip, b, a]), ..ImageOp::default() };
    let tail = Panel {
        id: [&popup.id, "/tail"].concat(),
        name: "calloutarrow".into(),
        rect: whole,
        command: None,
        ops: vec![Op::Image(Box::new(image))],
        ..popup.clone()
    };
    scene.nodes.insert(at, tail);
    if !scene.images.iter().any(|image| image == TAIL) {
        scene.images.push(TAIL.into());
    }
}

/// Which panel each is in, to go up from one many times.
pub(crate) struct Tree<'s>(HashMap<&'s str, &'s Panel>);

impl<'s> Tree<'s> {
    pub fn of(scene: &'s Scene) -> Self {
        Self(scene.nodes.iter().map(|panel| (panel.id.as_str(), panel)).collect())
    }
    /// The panel, the one it is in, and so on.
    pub fn up(&self, id: &str) -> impl Iterator<Item = &'s Panel> {
        std::iter::successors(self.0.get(id).copied(), |panel| self.0.get(panel.parent_id.as_deref()?).copied())
    }
    /// Whether a button is one of the open popup's: no other takes a press meanwhile.
    pub fn is_in(&self, target: &Target, file: &str, name: &str) -> bool {
        self.up(&target.id).any(|panel| is_popup(panel, file, name))
    }
}

/// What a button of a popup does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    To(usize),
    Close,
}

/// None for a button that is not one of the popup's.
pub fn step(command: &str, index: usize) -> Option<Step> {
    match command {
        "nextexplanation" => Some(Step::To(index.saturating_add(1))),
        "prevexplanation" => Some(Step::To(index.saturating_sub(1))),
        "close" => Some(Step::Close),
        _ => None,
    }
}
