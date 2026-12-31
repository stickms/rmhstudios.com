//! VMT materials (formats/vmt.ts): a KeyValues block named for the shader, of `$params` and `%compile` flags,
//! with an optional `Proxies` block. A `patch` material includes another and applies `insert` and `replace` on top.

use std::collections::BTreeMap;

use crate::fs::normalize_game_path;
use crate::keyvalues::{KvNode, is_js_space, js_number, js_parse_float, js_trim, parse_key_values};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct VmtProxy {
    pub name: String,
    pub params: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Vmt {
    /// Lower case ("lightmappedgeneric").
    pub shader: String,
    /// By lower-cased name ("$basetexture"), values as written.
    pub params: BTreeMap<String, String>,
    pub proxies: Vec<VmtProxy>,
    pub blocks: BTreeMap<String, BTreeMap<String, String>>,
    /// Materials a `patch` included, outermost first.
    pub includes: Vec<String>,
}

/// The text of the material at a path ("materials/foo/bar.vmt").
pub type VmtResolver<'a> = &'a dyn Fn(&str) -> Option<String>;

fn game_file(name: &str, ext: &str) -> String {
    let mut p = normalize_game_path(name);
    if !p.starts_with("materials/") {
        p.insert_str(0, "materials/");
    }
    if !p.ends_with(ext) {
        p.push_str(ext);
    }
    p
}

/// "Foo\Bar" is "materials/foo/bar.vmt".
pub fn material_path(name: &str) -> String {
    game_file(name, ".vmt")
}

/// "foo/bar" is "materials/foo/bar.vtf".
pub fn texture_path(name: &str) -> String {
    game_file(name, ".vtf")
}

fn collect(
    node: &KvNode,
    into: &mut BTreeMap<String, String>,
    mut blocks: Option<&mut BTreeMap<String, BTreeMap<String, String>>>,
) {
    for c in &node.children {
        let k = c.key.to_lowercase();
        match &c.value {
            None => {
                if k != "proxies"
                    && let Some(blocks) = blocks.as_deref_mut()
                {
                    collect(c, blocks.entry(k).or_default(), None);
                }
            }
            Some(v) => {
                into.insert(k, v.clone());
            }
        }
    }
}

fn collect_proxies(node: &KvNode) -> Vec<VmtProxy> {
    let proxies = node.get("proxies").map_or(&[][..], |p| &p.children);
    proxies
        .iter()
        .filter(|p| p.is_block())
        .map(|p| VmtProxy {
            name: p.key.to_lowercase(),
            params: p.children.iter().filter_map(|c| Some((c.key.to_lowercase(), c.value.clone()?))).collect(),
        })
        .collect()
}

/// Parses VMT text. `resolve` loads what a `patch` includes; without it, or when that is missing, the patch's own
/// params come back with shader "patch".
pub fn parse_vmt(text: &str, resolve: Option<VmtResolver>) -> Vmt {
    parse_at(text, resolve, 0)
}

fn parse_at(text: &str, resolve: Option<VmtResolver>, depth: u32) -> Vmt {
    let root = parse_key_values(text, &Default::default()).root;
    let Some(top) = root.children.iter().find(|c| c.is_block()) else { return Vmt::default() };
    let shader = top.key.to_lowercase();

    if shader == "patch" {
        let include = top.get_string("include", "");
        if !include.is_empty()
            && depth < 8
            && let Some(base) = resolve.and_then(|r| r(&material_path(include)))
        {
            let mut vmt = parse_at(&base, resolve, depth + 1);
            // "insert" adds keys, "replace" overwrites only existing ones.
            let insert = top.get("insert");
            if let Some(insert) = insert {
                collect(insert, &mut vmt.params, Some(&mut vmt.blocks));
            }
            let replace = top.get("replace");
            if let Some(replace) = replace {
                let mut repl = BTreeMap::new();
                collect(replace, &mut repl, None);
                for (k, v) in repl {
                    if let Some(p) = vmt.params.get_mut(&k) {
                        *p = v;
                    }
                }
            }
            for node in [insert, replace].into_iter().flatten() {
                vmt.proxies.extend(collect_proxies(node));
            }
            vmt.includes.insert(0, normalize_game_path(&material_path(include)));
            return vmt;
        }
    }

    let mut params = BTreeMap::new();
    let mut blocks = BTreeMap::new();
    collect(top, &mut params, Some(&mut blocks));
    Vmt { shader, params, proxies: collect_proxies(top), blocks, includes: Vec::new() }
}

impl Vmt {
    pub fn param(&self, name: &str) -> Option<&str> {
        self.params.get(&name.to_lowercase()).map(String::as_str)
    }

    /// An integer or boolean param ($translucent "1").
    pub fn flag(&self, name: &str) -> bool {
        self.param(name).is_some_and(|v| {
            let n = js_parse_float(v);
            if n.is_finite() { n != 0.0 } else { !js_trim(v).is_empty() }
        })
    }

    /// The first number of the value, or `fallback`.
    pub fn number(&self, name: &str, fallback: f64) -> f64 {
        let n = self
            .param(name)
            .map(|v| js_parse_float(v.trim_start_matches(|c| matches!(c, '[' | '{' | '"') || is_js_space(c))));
        n.filter(|n| n.is_finite()).unwrap_or(fallback)
    }

    /// "[1 0.5 0]", or "{255 128 0}" whose braces mean 0 to 255.
    pub fn vector(&self, name: &str) -> Option<Vec<f64>> {
        let t = js_trim(self.param(name)?);
        let brace = t.starts_with('{');
        let blank = |c| matches!(c, '[' | ']' | '{' | '}') || is_js_space(c);
        // Nothing but brackets is one empty word, which `Number` reads as 0.
        let t = t.trim_matches(blank);
        let words = t.split(blank).filter(|s| !s.is_empty() || t.is_empty());
        let nums = words.map(js_number).filter(|n| n.is_finite());
        Some(if brace { nums.map(|n| n / 255.0).collect() } else { nums.collect() })
    }
}

/// The rendering and collision flags of a material in one place.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VmtSummary {
    pub shader: String,
    pub base_texture: Option<String>,
    pub base_texture2: Option<String>,
    pub bump_map: Option<String>,
    pub env_map: Option<String>,
    pub detail: Option<String>,
    pub translucent: bool,
    pub alpha_test: bool,
    pub alpha_test_reference: f64,
    pub additive: bool,
    pub no_cull: bool,
    pub self_illum: bool,
    pub vertex_color: bool,
    pub vertex_alpha: bool,
    pub compile_no_draw: bool,
    pub compile_sky: bool,
    pub compile_clip: bool,
    pub compile_player_clip: bool,
    pub compile_water: bool,
    pub compile_trigger: bool,
    pub compile_non_solid: bool,
    pub compile_ladder: bool,
    pub compile_grate: bool,
    /// $surfaceprop, lower case.
    pub surface_prop: Option<String>,
}

pub fn summarize_vmt(m: &Vmt) -> VmtSummary {
    let p = |k: &str| m.params.get(k).cloned();
    VmtSummary {
        shader: m.shader.clone(),
        base_texture: p("$basetexture"),
        base_texture2: p("$basetexture2"),
        bump_map: p("$bumpmap").or_else(|| p("$normalmap")),
        env_map: p("$envmap"),
        detail: p("$detail"),
        translucent: m.flag("$translucent"),
        alpha_test: m.flag("$alphatest"),
        alpha_test_reference: m.number("$alphatestreference", 0.5),
        additive: m.flag("$additive"),
        no_cull: m.flag("$nocull"),
        self_illum: m.flag("$selfillum"),
        vertex_color: m.flag("$vertexcolor"),
        vertex_alpha: m.flag("$vertexalpha"),
        compile_no_draw: m.flag("%compilenodraw"),
        compile_sky: m.flag("%compilesky") || m.flag("%compile2dsky"),
        compile_clip: m.flag("%compileclip"),
        compile_player_clip: m.flag("%compileplayerclip"),
        compile_water: m.flag("%compilewater"),
        compile_trigger: m.flag("%compiletrigger"),
        compile_non_solid: m.flag("%compilenonsolid"),
        compile_ladder: m.flag("%compileladder"),
        compile_grate: m.flag("%compilegrate"),
        surface_prop: p("$surfaceprop").map(|s| s.to_lowercase()),
    }
}
