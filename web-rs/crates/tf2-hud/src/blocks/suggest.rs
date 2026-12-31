//! Panels of a page that are worth making a block of: of one kind, alike in colour, font and border, and near each
//! other. It proposes, and writes nothing.

use std::collections::BTreeMap;

use super::apply::{Texts, common};
use super::{Block, Member, Named, Read, SHARABLE};
use crate::js::{round, show, trim};
use crate::layout::Rect;
use crate::props::Reading;
use crate::scene::{Control, Panel, Scene, control_of};

#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub id: String,
    pub name: String,
    pub members: Vec<Member>,
    /// The panels in the scene.
    pub panels: Vec<String>,
    pub shared: Named<String>,
    pub mixed: Vec<String>,
}

/// What makes two panels look the same.
const LOOK: [&str; 8] = [
    "font",
    "fgcolor",
    "fgcolor_override",
    "bgcolor_override",
    "defaultfgcolor_override",
    "border",
    "PaintBackgroundType",
    "drawcolor",
];
/// Fewer are no group, and more are alike by chance.
const SIZES: std::ops::RangeInclusive<usize> = 3..=12;
/// Sizes that round to the same number of these units are the same.
const STEP: f64 = 16.0;

/// What a group of such panels is called. Only these kinds are looked at.
fn label(control: &str) -> Option<&'static str> {
    Some(match control_of(control) {
        Control::Label => "Labels",
        Control::Image => "Images",
        Control::Progress => "Progress bars",
        Control::Button => "Buttons",
        _ => return None,
    })
}

fn gap(a: &Rect, b: &Rect) -> f64 {
    let along = |a: f64, a_end: f64, b: f64, b_end: f64| (a.max(b) - a_end.min(b_end)).max(0.0);
    let dx = along(a.x, a.x + a.w, b.x, b.x + b.w);
    let dy = along(a.y, a.y + a.h, b.y, b.y + b.h);
    (dx * dx + dy * dy).sqrt()
}

/// Which of the panels are near each other, or near one that is.
fn near<'a>(panels: &[&'a Panel], scale: f64) -> Vec<Vec<&'a Panel>> {
    fn root(of: &[usize], mut at: usize) -> usize {
        while of[at] != at {
            at = of[at];
        }
        at
    }
    let mut parent: Vec<_> = (0..panels.len()).collect();
    for i in 0..panels.len() {
        for j in i + 1..panels.len() {
            let (a, b) = (&panels[i].rect, &panels[j].rect);
            if gap(a, b) <= (0.75 * a.h.min(b.h)).max(16.0 * scale) {
                let (from, to) = (root(&parent, i), root(&parent, j));
                parent[from] = to;
                // Straight to the end, so that no way there grows long.
                (parent[i], parent[j]) = (to, to);
            }
        }
    }
    let mut out: Vec<Vec<&Panel>> = Vec::new();
    let mut places = BTreeMap::new();
    for (at, panel) in panels.iter().enumerate() {
        let place = *places.entry(root(&parent, at)).or_insert(out.len());
        if place == out.len() {
            out.push(Vec::new());
        }
        out[place].push(panel);
    }
    out
}

pub fn suggest(scene: &Scene, read: Read, reading: Reading, blocks: &[Block]) -> Vec<Suggestion> {
    let taken: std::collections::BTreeSet<_> =
        blocks.iter().flat_map(|block| &block.members).map(Member::key).collect();
    let scale = scene.screen.scale();
    let mut texts = Texts::new(read);
    let mut alike: Vec<(&str, Vec<&Panel>)> = Vec::new();
    let mut places: BTreeMap<Vec<String>, usize> = BTreeMap::new();
    for panel in scene.nodes.iter().filter(|panel| panel.shown && !panel.is_frame) {
        let Some(label) = label(&panel.control) else { continue };
        if taken.contains(&Member::new(&panel.file, &panel.key_path).key()) {
            continue;
        }
        let Some(props) = texts.props(&panel.file, &panel.key_path, reading) else { continue };
        let size = |side: f64| show(round(side / (STEP * scale)));
        let mut look = vec![panel.control.to_lowercase(), size(panel.rect.w), size(panel.rect.h)];
        // One text, as a sign between them could be in a value too, and then two that differ would be one.
        look.push(LOOK.map(|key| props.get(key).map(trim).unwrap_or_default()).join("|"));
        let place = *places.entry(look).or_insert(alike.len());
        if place == alike.len() {
            alike.push((label, Vec::new()));
        }
        alike[place].1.push(panel);
    }
    let mut out = Vec::new();
    for (label, panels) in alike.iter().filter(|(_, panels)| panels.len() >= *SIZES.start()) {
        for group in near(panels, scale).into_iter().filter(|group| SIZES.contains(&group.len())) {
            let members: Vec<_> = group.iter().map(|panel| Member::new(&panel.file, &panel.key_path)).collect();
            let (shared, mixed) = common(&members, read, reading, &SHARABLE);
            out.push(Suggestion {
                id: ["similar:", &group[0].id].concat(),
                name: format!("{label} ({})", group.len()),
                members,
                panels: group.iter().map(|panel| panel.id.clone()).collect(),
                shared,
                mixed,
            });
        }
    }
    out.sort_by_key(|suggestion| std::cmp::Reverse(suggestion.members.len()));
    out
}
