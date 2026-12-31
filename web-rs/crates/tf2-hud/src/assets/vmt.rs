//! The game's material files (VMT): of all a material says, what decides how a picture of a HUD is drawn.

use serde::Serialize;

use crate::js::{number, round, trim};
use crate::kv::{Doc, Node};

/// `$parameters`, their names in small letters. Of two of one name the later counts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Params(pub Vec<(String, String)>);

impl Params {
    pub fn get(&self, name: &str) -> Option<&str> {
        self.0.iter().rfind(|(had, _)| had == name).map(|(_, value)| value.as_str())
    }
    fn take(&mut self, block: Node) {
        let own = block.children().filter_map(|child| Some((child.key().to_lowercase(), child.value()?.to_owned())));
        self.0.extend(own);
    }
    /// Its number, None without it or when it is none.
    fn number(&self, name: &str) -> Option<f64> {
        number(self.get(name)?).filter(|n| n.is_finite())
    }
    /// `1`, `true` or `yes`.
    fn truth(&self, name: &str) -> bool {
        let value = trim(self.get(name).unwrap_or_default());
        ["1", "true", "yes"].iter().any(|yes| value.eq_ignore_ascii_case(yes))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Material {
    /// In small letters.
    pub shader: String,
    pub params: Params,
    /// A `patch` has no shader of its own: it is another material, at this path, with some things changed.
    pub include: Option<String>,
}

impl Material {
    pub fn read(text: &str) -> Option<Self> {
        let doc = Doc::read(text);
        let root = doc.block()?;
        let shader = root.key().to_lowercase();
        let mut params = Params::default();
        params.take(root);
        if shader != "patch" {
            return Some(Self { shader, params, include: None });
        }
        let include = params.get("include").filter(|path| !path.is_empty()).map(material_path);
        // To add and to replace come to the same here.
        let mut changes = Params::default();
        for child in root.children().filter(Node::is_block) {
            if matches!(child.key().to_lowercase().as_str(), "insert" | "replace") {
                changes.take(child);
            }
        }
        Some(Self { shader, params: changes, include })
    }
}

fn without_start<'a>(text: &'a str, start: &str) -> &'a str {
    match text.split_at_checked(start.len()) {
        Some((had, rest)) if had.eq_ignore_ascii_case(start) => rest,
        _ => text,
    }
}

/// `Materials\\hud/foo.vmt` as `hud/foo`: from the folder of materials on, and without an ending.
pub fn material_path(raw: &str) -> String {
    let mut path = String::with_capacity(raw.len());
    for c in trim(raw).chars() {
        let c = if c == '\\' { '/' } else { c };
        // One that begins with slashes is meant from the same folder.
        if c != '/' || !(path.is_empty() || path.ends_with('/')) {
            path.push(c);
        }
    }
    let short = without_start(&path, "materials/");
    let ending = short.len().checked_sub(4).and_then(|at| short.split_at_checked(at));
    match ending {
        Some((name, end)) if end.eq_ignore_ascii_case(".vmt") || end.eq_ignore_ascii_case(".vtf") => name.to_owned(),
        _ => short.to_owned(),
    }
}

/// `materials/hud/foo` as `hud/foo`.
pub(super) fn below_materials(path: &str) -> String {
    material_path(without_start(path, "materials/"))
}

/// Every number in a text, whatever stands between them.
pub(super) fn numbers(text: &str) -> Vec<f64> {
    let bytes = text.as_bytes();
    let digits = |from: usize| bytes[from..].iter().take_while(|b| b.is_ascii_digit()).count();
    let mut out = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let first = at + usize::from(bytes[at] == b'-');
        let mut end = first + digits(first);
        if bytes.get(end) == Some(&b'.') {
            let after = digits(end + 1);
            end += if after > 0 { 1 + after } else { 0 };
        }
        if end == first {
            at += 1;
            continue;
        }
        out.extend(text[at..end].parse::<f64>());
        at = end;
    }
    out
}

/// `[r g b]` is of 0 to 1 and `{r g b}` of 0 to 255. Without brackets it is of 0 to 1 unless a number is larger.
pub fn color(raw: Option<&str>) -> Option<[f64; 3]> {
    let raw = raw?;
    let all = numbers(raw);
    let &[r, g, b, ..] = all.as_slice() else { return None };
    if all.iter().any(|n| !n.is_finite()) {
        return None;
    }
    let bytes = raw.contains('{') || r.max(g).max(b) > 1.0;
    Some([r, g, b].map(|n| round(if bytes { n } else { n * 255.0 }).clamp(0.0, 255.0)))
}

/// How a material draws its picture.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Look {
    /// The path of its VTF, as [`material_path`] writes one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_texture: Option<String>,
    /// What the picture's colours are multiplied with, of 255. None is white.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<[f64; 3]>,
    pub alpha: f64,
    pub additive: bool,
    /// The picture's own alpha counts. Otherwise it is drawn without holes.
    pub uses_alpha: bool,
    pub alphatest: bool,
    /// Below this a tested pixel is not drawn, to 1.
    pub alpha_ref: f64,
    pub frame: u32,
}

impl Look {
    pub fn of(params: &Params) -> Self {
        let alphatest = params.truth("$alphatest");
        Self {
            base_texture: params.get("$basetexture").filter(|path| !path.is_empty()).map(material_path),
            color: color(params.get("$color")),
            alpha: params.number("$alpha").map_or(1.0, |alpha| alpha.clamp(0.0, 1.0)),
            additive: params.truth("$additive"),
            uses_alpha: params.truth("$translucent") || params.truth("$vertexalpha") || alphatest,
            alphatest,
            alpha_ref: params.number("$alphatestreference").unwrap_or(0.7),
            frame: params.number("$frame").map_or(0, |frame| frame as u32),
        }
    }

    /// Puts colour and alpha into the pixels, so that drawing them is all that is left.
    pub fn bake(&self, data: &mut [u8]) {
        let tint = self.color.filter(|color| *color != [255.0; 3]);
        let least = self.alpha_ref * 255.0;
        for [r, g, b, a] in data.as_chunks_mut::<4>().0 {
            if let Some(tint) = tint {
                for (channel, by) in [r, g, b].into_iter().zip(tint) {
                    *channel = super::byte(f64::from(*channel) * by / 255.0);
                }
            }
            if self.alphatest {
                *a = if f64::from(*a) >= least { 255 } else { 0 };
            } else if !self.uses_alpha {
                *a = 255;
            }
        }
    }
}
