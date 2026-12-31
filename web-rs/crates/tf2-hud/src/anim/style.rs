//! What runs, put into the settings the panels are drawn from.

use crate::anim::{Channel, Looks, Value};
use crate::js::{round, show};
use crate::props::Props;
use crate::scene::ALPHA_KEY;
use crate::scheme::Rgba;

fn num(n: f64) -> String {
    show(round(n * 1000.0) / 1000.0)
}

/// `props` of the panel called `name`, with what moves on it now.
pub fn dress(looks: &Looks, name: &str, props: Props) -> Props {
    let Some(look) = looks.get(&name.to_lowercase()) else { return props };
    let mut over: Vec<(&str, String)> = Vec::new();
    if let Some(Value::Number(alpha)) = look.get(Channel::Alpha) {
        over.push((ALPHA_KEY, num(alpha)));
    }
    for (channel, keys) in [
        (Channel::Fg, &["fgcolor", "fgcolor_override", "defaultfgcolor_override"][..]),
        (Channel::Bg, &["bgcolor_override", "defaultbgcolor_override"]),
    ] {
        if let Some(Value::Color(Rgba { r, g, b, a })) = look.get(channel) {
            let color = [r, g, b, a].map(show).join(" ");
            over.extend(keys.iter().map(|key| (*key, color.clone())));
        }
    }
    for (channel, key) in [(Channel::X, "xpos"), (Channel::Y, "ypos"), (Channel::W, "wide"), (Channel::H, "tall")] {
        if let Some(Value::Side(side)) = look.get(channel) {
            over.push((key, [side.prefix, &num(side.value)].concat()));
        }
    }
    if let Some(Value::Shown(on)) = look.get(Channel::Shown) {
        over.push(("visible", if on { "1" } else { "0" }.to_owned()));
    }
    if over.is_empty() {
        props
    } else {
        Props::from_pairs(over.iter().map(|(key, to)| (*key, to.as_str()))).over(props)
    }
}

/// [`dress`] as the scene asks for it: a panel's file, its name and its settings. None when nothing has moved.
pub fn style(looks: &Looks) -> Option<impl Fn(&str, &str, Props) -> Props + '_> {
    (!looks.is_empty()).then_some(|_: &str, name: &str, props| dress(looks, name, props))
}
