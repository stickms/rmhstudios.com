//! `ent_fire`'s completion: names and classnames, and the inputs a target takes. The TypeScript reads a class's
//! inputs out of its code; here the page hands them over in [`Index::class_inputs`], if it has them.

use std::collections::{BTreeMap, BTreeSet};

use source_formats::keyvalues::BspEntity;

#[derive(Clone, Debug, Default)]
pub struct Index {
    /// (targetname, classname), in the order of the map.
    pub names: Vec<(String, String)>,
    pub classnames: Vec<String>,
    /// Inputs the map's outputs send, spelt as its authors did, by lower-case target.
    pub map_inputs: BTreeMap<String, Vec<String>>,
    pub class_inputs: BTreeMap<String, Vec<String>>,
}

/// From a map's entities; `registered` are the classes the simulation knows.
pub fn from_map(entities: &[BspEntity], registered: &[&str]) -> Index {
    let mut names: Vec<(String, String)> = Vec::new();
    let mut classnames: BTreeSet<String> = registered.iter().map(|c| (*c).to_owned()).collect();
    let mut inputs: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for kv in entities {
        let get = |key: &str| kv.props.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v.as_str());
        let class = get("classname").unwrap_or_default().to_lowercase();
        if !class.is_empty() {
            classnames.insert(class.clone());
        }
        if let Some(name) = get("targetname").filter(|n| !n.is_empty() && !names.iter().any(|(had, _)| had == n)) {
            names.push((name.to_owned(), class));
        }
        for (k, v) in &kv.props {
            // Outputs are "target,input,param,delay,times", or separated by ESC in newer maps.
            let sep = if v.contains('\u{1b}') { '\u{1b}' } else { ',' };
            if !k.to_lowercase().starts_with("on") || !v.contains(sep) {
                continue;
            }
            let mut parts = v.split(sep).map(str::trim);
            let (target, input) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
            let word = (1..=64).contains(&input.len()) && input.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
            if !target.is_empty() && word {
                inputs.entry(target.to_lowercase()).or_default().insert(input.to_owned());
            }
        }
    }
    Index {
        names,
        classnames: classnames.into_iter().collect(),
        map_inputs: inputs.into_iter().map(|(k, v)| (k, v.into_iter().collect())).collect(),
        class_inputs: BTreeMap::new(),
    }
}

pub fn targets(index: Option<&Index>) -> Vec<String> {
    let mut out: Vec<String> =
        ["!picker", "!self", "!player", "!activator", "!caller"].map(str::to_owned).into_iter().collect();
    if let Some(index) = index {
        out.extend(index.names.iter().map(|(n, _)| n.clone()));
        out.extend(index.classnames.iter().cloned());
    }
    out
}

/// What a target takes, the map's spelling first.
pub fn inputs(index: Option<&Index>, target: &str) -> Vec<String> {
    let fallback = ["Use", "Open", "Close", "Toggle", "Enable", "Disable", "Kill", "Trigger", "FireUser1"];
    let fallback = || fallback.map(str::to_owned).to_vec();
    let Some(index) = index else { return fallback() };
    let lower = target.to_lowercase();
    let mut out = index.map_inputs.get(&lower).cloned().unwrap_or_default();
    let named = index.names.iter().find(|(n, _)| n.eq_ignore_ascii_case(target)).map(|(_, class)| class);
    let class = named.or_else(|| index.classnames.iter().find(|c| **c == lower));
    for input in class.and_then(|c| index.class_inputs.get(c)).into_iter().flatten() {
        if !out.iter().any(|had| had.eq_ignore_ascii_case(input)) {
            out.push(input.clone());
        }
    }
    if out.is_empty() { fallback() } else { out }
}
