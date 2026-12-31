//! What a panel looks like with no animation on it, as its files say: where animations begin.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use crate::anim::{Channel, Side, Value};
use crate::kv::Node;
use crate::layout::{Align, Dim};
use crate::props::{Props, Reading};
use crate::scene::{HUD_LAYOUT_FILE, Read, read_cached};
use crate::scheme::Scheme;

/// By name in small letters.
pub type Panels = BTreeMap<String, Props>;

/// Every panel with a name in `files`, and what the layout says of each. Of two with one name the first counts.
pub fn panels(files: &[impl AsRef<str>], read: Read, reading: Reading) -> Panels {
    fn walk(block: Node, reading: Reading, layout: &Panels, out: &mut Panels) {
        for node in block.live(reading.env).filter(Node::is_block) {
            if let Entry::Vacant(place) = out.entry(node.key().to_lowercase()) {
                let own = Props::of(node, reading);
                let props = match layout.get(place.key()) {
                    Some(over) => over.clone().over(own),
                    None => own,
                };
                place.insert(props);
            }
            walk(node, reading, layout, out);
        }
    }
    let read = |file: &str| read(file).map(read_cached);
    let mut layout = Panels::new();
    if let Some(doc) = read(HUD_LAYOUT_FILE) {
        let blocks = doc.block().into_iter().flat_map(|top| top.live(reading.env)).filter(Node::is_block);
        layout.extend(blocks.map(|node| (node.key().to_lowercase(), Props::of(node, reading))));
    }
    let mut out = Panels::new();
    for doc in files.iter().filter_map(|file| read(file.as_ref())) {
        if let Some(top) = doc.block() {
            walk(top, reading, &layout, &mut out);
        }
    }
    for (name, props) in layout {
        out.entry(name).or_insert(props);
    }
    out
}

/// The HUD at rest.
#[derive(Clone, Copy)]
pub struct Rest<'a> {
    pub panels: &'a Panels,
    pub scheme: &'a Scheme,
}

impl Rest<'_> {
    /// `panel` in small letters. None when no file has it, or it does not say.
    pub fn value(&self, panel: &str, channel: Channel) -> Option<Value> {
        let props = self.panels.get(panel)?;
        let color = |keys: &[&str]| {
            let raw = keys.iter().find_map(|key| props.get(key)).filter(|raw| !raw.is_empty());
            self.scheme.color(raw).map(Value::Color)
        };
        let place = |key| {
            let dim = Dim::read(props.get(key));
            let prefix = match dim.align {
                Align::Start => "",
                Align::Center => "c",
                Align::End => "r",
            };
            Some(Value::Side(Side { prefix, value: dim.value }))
        };
        let size = |key| {
            let dim = Dim::read(props.get(key));
            Some(Value::Side(Side { prefix: if dim.fill { "f" } else { "" }, value: dim.value }))
        };
        match channel {
            Channel::Alpha => Some(Value::Number(props.num("alpha", 255.0))),
            Channel::Fg => color(&["fgcolor_override", "fgcolor", "defaultfgcolor_override"]),
            Channel::Bg => color(&["bgcolor_override", "defaultbgcolor_override"]),
            Channel::X => place("xpos"),
            Channel::Y => place("ypos"),
            Channel::W => size("wide"),
            Channel::H => size("tall"),
            Channel::Shown => Some(Value::Shown(props.bool("visible", true))),
        }
    }
}
