//! Where the glyphs of a face come from. A scheme names faces as the game does ("TF2 Build", "Verdana"). A font file of
//! the HUD goes before all, then come the game's own faces, which the page brings, and then those of the system.

use serde::Serialize;

use super::ttf::{self, Cell};
use crate::js::{Named, round, trim};
use crate::project::Sha1;
use crate::scheme::Scheme;

/// A face everyone is taken to have: one of the game's, or a common one of the system with what stands in for it.
struct Known {
    name: &'static str,
    stack: Option<&'static str>,
    /// As the file, or for the system's faces their maker, says.
    cell: Option<(f64, f64)>,
}

const fn ours(name: &'static str, ascent: f64, descent: f64) -> Known {
    Known { name, stack: None, cell: Some((ascent, descent)) }
}
const fn system(name: &'static str, stack: &'static str, cell: Option<(f64, f64)>) -> Known {
    Known { name, stack: Some(stack), cell }
}

/// In the order a picker shows them.
static KNOWN: [Known; 16] = [
    ours("TF2", 0.739, 0.104),
    ours("TF2 Build", 0.874, 0.1797),
    ours("TF2 Secondary", 0.881, 0.238),
    ours("TF2 Professor", 0.6904, 0.0771),
    ours("tfd", 0.985, 0.144),
    ours("Team Fortress Logo", 0.682, 0.174),
    system("Verdana", r#"Verdana, "DejaVu Sans", sans-serif"#, Some((1.0054, 0.21))),
    system("Arial", r#"Arial, "Liberation Sans", Helvetica, sans-serif"#, Some((0.9053, 0.2119))),
    system("Tahoma", r#"Tahoma, "DejaVu Sans", sans-serif"#, Some((1.0005, 0.2065))),
    system("Trebuchet MS", r#""Trebuchet MS", "DejaVu Sans", sans-serif"#, Some((0.939, 0.2222))),
    system("Segoe UI", r#""Segoe UI", "DejaVu Sans", sans-serif"#, None),
    system("Georgia", r#"Georgia, "DejaVu Serif", serif"#, None),
    system("Times New Roman", r#""Times New Roman", "Liberation Serif", serif"#, None),
    system("Courier New", r#""Courier New", "Liberation Mono", monospace"#, Some((0.8325, 0.3003))),
    system("Lucida Console", r#""Lucida Console", "DejaVu Sans Mono", monospace"#, Some((0.7886, 0.2114))),
    system("Impact", r#"Impact, "Arial Narrow", sans-serif"#, None),
];

fn known(name: &str) -> Option<&'static Known> {
    KNOWN.iter().find(|face| face.name.eq_ignore_ascii_case(trim(name)))
}

/// What an icon face is shown with, where words would come out as blanks.
pub fn sample(name: &str) -> Option<&'static str> {
    match known(name)?.name {
        "tfd" => Some("ABCDEFGHIJKLMNOPQRSTUVWXYZ 0123456789"),
        "Team Fortress Logo" => Some("Team Fortress 2"),
        _ => None,
    }
}

/// The game's own faces, to be loaded before a canvas names them: it does not wait for one.
pub fn bundled() -> impl Iterator<Item = &'static str> {
    KNOWN.iter().filter(|face| face.stack.is_none()).map(|face| face.name)
}
pub fn system_names() -> impl Iterator<Item = &'static str> {
    KNOWN.iter().filter(|face| face.stack.is_some()).map(|face| face.name)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// A file of the HUD.
    Custom,
    Bundled,
    System,
    /// Something else is shown for it, so the preview is not what the game shows.
    Missing,
}

/// A weight of the game's (to 1000, and 0 is the usual) as CSS has them.
pub fn css_weight(weight: f64) -> f64 {
    if weight == 0.0 { 400.0 } else { (round(weight / 100.0) * 100.0).clamp(100.0, 900.0) }
}

/// `toFixed(2)`: a half goes up, where Rust's goes to the even digit. Halves of a hundredth are eighths.
fn fixed(n: f64) -> String {
    let eighths = n * 8.0;
    format!("{:.2}", if eighths.fract() == 0.0 { n + 0.001_f64.copysign(n) } else { n })
}

#[derive(Clone, Debug, PartialEq)]
struct Custom {
    family: String,
    cell: Option<Cell>,
    sha1: Sha1,
}

/// The faces of the HUD's own font files that the page has loaded, by the names a scheme has for them.
#[derive(Clone, Debug, Default)]
pub struct Fonts {
    custom: Named<Custom>,
    count: usize,
}

/// A face to load.
#[derive(Clone, Debug, PartialEq)]
pub struct Load {
    /// In small letters.
    pub name: String,
    /// The file it is in, by its place among those given.
    pub file: usize,
}

/// A font file of the project.
pub struct FontFile<'a> {
    pub path: &'a str,
    pub bytes: &'a [u8],
    pub sha1: Sha1,
}

impl Fonts {
    fn custom(&self, name: &str) -> Option<&Custom> {
        self.custom.get(&trim(name).to_lowercase())
    }

    /// The CSS `font-family` for a scheme's name.
    pub fn family(&self, name: &str) -> String {
        let known = known(name);
        let stack = known.and_then(|face| face.stack);
        if let Some(custom) = self.custom(name) {
            return ["\"", &custom.family, "\", ", stack.unwrap_or("sans-serif")].concat();
        }
        match (known, stack) {
            (_, Some(stack)) => stack.to_owned(),
            // The rest is seen while the face still loads.
            (Some(face), _) => ["\"", face.name, "\", Impact, \"Arial Narrow\", Verdana, sans-serif"].concat(),
            _ => ["\"", &name.replace('"', ""), "\", Verdana, sans-serif"].concat(),
        }
    }

    fn cell(&self, name: &str) -> Cell {
        let own = self.custom(name).and_then(|custom| custom.cell);
        own.unwrap_or_else(|| {
            let heavy = trim(name).eq_ignore_ascii_case("arial black");
            let usual = if heavy { (1.1006, 0.3096) } else { (0.93, 0.22) };
            let (ascent, descent) = known(name).and_then(|face| face.cell).unwrap_or(usual);
            Cell { ascent, descent }
        })
    }

    /// The em of a font that is `px` tall: the game's `tall` is the height of the whole cell.
    pub fn em(&self, name: &str, px: f64) -> f64 {
        let cell = self.cell(name);
        px / (cell.ascent + cell.descent)
    }

    /// From the top of a line to what its letters stand on.
    pub fn baseline(&self, name: &str, px: f64) -> f64 {
        self.em(name, px) * self.cell(name).ascent
    }

    /// The CSS `font` for a face `px` tall.
    pub fn css(&self, name: &str, px: f64, weight: f64, italic: bool) -> String {
        let weight = crate::js::show(css_weight(weight));
        let slant = if italic { "italic " } else { "" };
        [slant, &weight, " ", &fixed(self.em(name, px)), "px ", &self.family(name)].concat()
    }

    pub fn status(&self, name: &str, installed: impl Fn(&str) -> bool) -> Status {
        match known(name) {
            _ if self.custom(name).is_some() => Status::Custom,
            Some(face) if face.stack.is_none() => Status::Bundled,
            _ if installed(name) => Status::System,
            _ => Status::Missing,
        }
    }

    /// A family no other face has, to load one under before it is [`put`](Self::put) here.
    pub fn new_family(&mut self, name: &str) -> String {
        self.count += 1;
        let mut out = String::from("tf2hud-");
        let mut gap = false;
        for c in trim(name).to_lowercase().chars() {
            let sign = !c.is_ascii_alphanumeric();
            if !(sign && gap) {
                out.push(if sign { '-' } else { c });
            }
            gap = sign;
        }
        [&out, "-", &self.count.to_string()].concat()
    }

    pub fn put(&mut self, name: &str, family: String, file: &FontFile) {
        let custom = Custom { family, cell: ttf::cell(file.bytes), sha1: file.sha1 };
        self.custom.set(trim(name).to_lowercase(), custom);
    }

    /// What the HUD's files bring that the game does not have, in order.
    pub fn custom_names(&self) -> Vec<&str> {
        let ours = |name: &str| known(name).is_some_and(|face| face.stack.is_none());
        let mut out: Vec<_> = self.custom.iter().map(|(name, _)| name).filter(|name| !ours(name)).collect();
        kit::js::sort_by(&mut out, Ord::cmp);
        out
    }

    /// Forgets the faces whose files are gone, and says which are to be loaded and put. A file answers to every family
    /// name inside it and to the one the scheme gives it. The flag is whether any was forgotten.
    pub fn sync(&mut self, files: &[FontFile], scheme: &Scheme) -> (Vec<Load>, bool) {
        let mut wanted: Named<usize> = Named::default();
        for (at, file) in files.iter().enumerate() {
            let name = file.path.rsplit('/').next().unwrap_or_default();
            let ending = name.rsplit_once('.').map_or("", |(name, ending)| if name.is_empty() { "" } else { ending });
            if !["ttf", "otf"].iter().any(|font| ending.eq_ignore_ascii_case(font)) {
                continue;
            }
            let given = scheme.custom_font_files.iter().filter(|given| crate::js::same(&given.file, file.path));
            let given = given.filter_map(|given| given.name.clone()).rfind(|name| !name.is_empty());
            for name in ttf::names(file.bytes).into_iter().chain(given) {
                wanted.set(trim(&name).to_lowercase(), at);
            }
        }
        let had = self.custom.len();
        self.custom.0.retain(|(name, _)| wanted.has(name));
        let stale = |name: &str, at: usize| self.custom.get(name).is_none_or(|had| had.sha1 != files[at].sha1);
        let load = wanted.iter().filter(|(name, at)| stale(name, **at));
        let load = load.map(|(name, at)| Load { name: name.to_owned(), file: *at }).collect();
        (load, self.custom.len() != had)
    }
}
