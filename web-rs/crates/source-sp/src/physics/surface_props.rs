//! `physics/surface-props.ts`: scripts/surfaceproperties*.txt with `base` inheritance.

use source_formats::binary::latin1;
use source_formats::fs::AssetSource;
use source_formats::keyvalues::{KvNode, KvParseOptions, js_parse_float, js_parse_int, parse_key_values};
use source_sim::game::movement::SurfaceProps;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceData {
    pub name: Arc<str>,
    pub movement: SurfaceProps,
    pub elasticity: f64,
    /// kg/m³.
    pub density: f64,
    pub thickness: f64,
    pub dampening: f64,
    /// Sound script names, "" when there is none.
    pub step_left: String,
    pub step_right: String,
    pub impact_hard: String,
    pub impact_soft: String,
    pub scrape_rough: String,
    pub scrape_smooth: String,
    pub bullet_impact: String,
    pub break_sound: String,
    /// The gamematerial character ("M" metal, "C" concrete).
    pub game_material: String,
    pub climbable: bool,
}

type Raw = HashMap<String, String>;

const KEYS: [&str; 17] = [
    "friction",
    "elasticity",
    "density",
    "thickness",
    "dampening",
    "jumpfactor",
    "maxspeedfactor",
    "stepleft",
    "stepright",
    "impacthard",
    "impactsoft",
    "scraperough",
    "scrapesmooth",
    "bulletimpact",
    "break",
    "gamematerial",
    "climbable",
];

fn build(name: &str, raw: &Raw) -> SurfaceData {
    let n = |k: &str, d: f64| {
        let v = raw.get(k).map_or(f64::NAN, |v| js_parse_float(v));
        if v.is_finite() { v } else { d }
    };
    let s = |k: &str, d: &str| raw.get(k).map_or(d, String::as_str).to_owned();
    let climbable = raw.get("climbable").map_or(0.0, |v| js_parse_int(v));
    SurfaceData {
        name: name.into(),
        movement: SurfaceProps {
            friction: n("friction", 0.8),
            jump_factor: n("jumpfactor", 1.0),
            max_speed_factor: n("maxspeedfactor", 1.0),
        },
        elasticity: n("elasticity", 0.25),
        density: n("density", 2000.0),
        thickness: n("thickness", 0.0),
        dampening: n("dampening", 0.0),
        step_left: s("stepleft", ""),
        step_right: s("stepright", ""),
        impact_hard: s("impacthard", ""),
        impact_soft: s("impactsoft", ""),
        scrape_rough: s("scraperough", ""),
        scrape_smooth: s("scrapesmooth", ""),
        bullet_impact: s("bulletimpact", ""),
        break_sound: s("break", ""),
        game_material: s("gamematerial", "C"),
        climbable: climbable != 0.0 && !climbable.is_nan(),
    }
}

/// Surface name to its properties; unknown names give "default".
#[derive(Debug, Default)]
pub struct SurfacePropsTable {
    raw: HashMap<String, Raw>,
    resolved: RefCell<HashMap<String, Arc<SurfaceData>>>,
}

impl SurfacePropsTable {
    /// Every top-level block of one file; a later file overrides.
    pub fn add_file(&mut self, text: &str) {
        for node in &parse_key_values(text, &KvParseOptions::default()).root.children {
            if node.is_block() {
                self.add_block(node);
            }
        }
    }

    fn add_block(&mut self, node: &KvNode) {
        let raw = node.children.iter().filter_map(|c| Some((c.key.to_lowercase(), c.value.clone()?))).collect();
        self.raw.insert(node.key.to_lowercase(), raw);
        self.resolved.borrow_mut().clear();
    }

    pub fn has(&self, name: &str) -> bool {
        self.raw.contains_key(&name.to_lowercase())
    }

    pub fn get(&self, name: &str) -> Arc<SurfaceData> {
        let key = if name.is_empty() { "default".to_owned() } else { name.to_lowercase() };
        if let Some(hit) = self.resolved.borrow().get(&key) {
            return hit.clone();
        }
        let mut chain: Vec<&Raw> = Vec::new();
        let mut cur = Some(if self.raw.contains_key(&key) { key.clone() } else { "default".into() });
        let mut seen: Vec<String> = Vec::new();
        while let Some(name) = cur.filter(|c| !c.is_empty() && !seen.contains(c)) {
            let Some(r) = self.raw.get(&name) else { break };
            seen.push(name);
            chain.push(r);
            cur = r.get("base").map(|b| b.to_lowercase());
        }
        let mut merged = Raw::new();
        for r in self.raw.get("default").into_iter().chain(chain.into_iter().rev()) {
            for k in KEYS {
                if let Some(v) = r.get(k) {
                    merged.insert(k.into(), v.clone());
                }
            }
        }
        let out = Arc::new(build(&key, &merged));
        self.resolved.borrow_mut().insert(key, out.clone());
        out
    }
}

/// The files the manifest lists, in its order.
pub fn load_surface_props(fs: &dyn AssetSource) -> SurfacePropsTable {
    let read = |p: &str| fs.read(&source_formats::fs::normalize_game_path(p)).map(|b| latin1(&b));
    let mut table = SurfacePropsTable::default();
    let mut files = Vec::new();
    match read("scripts/surfaceproperties_manifest.txt").filter(|t| !t.is_empty()) {
        Some(manifest) => {
            let parsed = parse_key_values(&manifest, &KvParseOptions::default());
            if let Some(block) = parsed.root.children.iter().find(|c| c.is_block()) {
                files.extend(
                    block
                        .children
                        .iter()
                        .filter(|c| c.key.eq_ignore_ascii_case("file"))
                        .filter_map(|c| c.value.clone().filter(|v| !v.is_empty())),
                );
            }
        }
        None => files.push("scripts/surfaceproperties.txt".into()),
    }
    for f in files {
        if let Some(t) = read(&f) {
            table.add_file(&t);
        }
    }
    table
}
