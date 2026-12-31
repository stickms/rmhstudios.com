//! Panels found anywhere in the project.

use super::{Member, Read, Rule};
use crate::cond::Env;
use crate::js::same;
use crate::kv::{Doc, Node};

/// A letter as a regular expression without regard to case sees it.
fn fold(c: char) -> char {
    let mut upper = c.to_uppercase();
    match (upper.next(), upper.next()) {
        // A letter of ASCII and another are never one.
        (Some(one), None) if c.is_ascii() || !one.is_ascii() && c.len_utf16() == 1 => one,
        _ => c,
    }
}

/// Whether a path is one of `glob`, in which a `*` is anything but a `/`.
pub fn matches(glob: &str, path: &str) -> bool {
    let folded = |text: &str| text.chars().map(fold).collect::<Vec<_>>();
    let path = folded(path);
    let mut parts = glob.split('*').map(folded);
    let Some(rest) = parts.next().and_then(|first| path.strip_prefix(&*first)) else { return false };
    let mut rest = rest;
    let mut parts = parts.peekable();
    if parts.peek().is_none() {
        return rest.is_empty();
    }
    while let Some(part) = parts.next() {
        // What the star stands for ends at the next `/`, which the part itself may begin with.
        let most = rest.iter().position(|c| *c == '/').unwrap_or(rest.len());
        let at = if parts.peek().is_none() {
            rest.len().checked_sub(part.len()).filter(|at| *at <= most && rest[*at..] == *part)
        } else {
            (0..=most).find(|at| rest[*at..].starts_with(&part))
        };
        let Some(at) = at else { return false };
        rest = &rest[at + part.len()..];
    }
    true
}

impl Rule {
    /// The files to look in. They must have come before [`Rule::find`] is asked.
    pub fn files<'a, S: AsRef<str>>(&self, paths: &'a [S]) -> Vec<&'a str> {
        let paths = paths.iter().map(AsRef::as_ref);
        paths.filter(|path| self.files.iter().any(|glob| matches(glob, path))).collect()
    }

    /// The panels it finds now. A file that is not here yet is passed over.
    pub fn find<S: AsRef<str>>(&self, paths: &[S], read: Read, env: Env) -> Vec<Member> {
        let named = self.name.as_deref().filter(|name| !name.is_empty()).map(Name::new);
        let mut out = Vec::new();
        for file in self.files(paths) {
            let Some(text) = read(file) else { continue };
            for panel in panels(&text, env) {
                let is_control =
                    self.controls.as_ref().is_none_or(|all| all.iter().any(|one| same(one, &panel.control)));
                if is_control && named.as_ref().is_none_or(|named| named.fits(panel.name())) {
                    out.push(Member::new(file, &panel.path));
                }
            }
        }
        out
    }
}

/// A panel of a file.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub path: Vec<String>,
    /// Its `ControlName`, in small letters.
    pub control: String,
}

impl Found {
    pub fn name(&self) -> &str {
        self.path.last().map_or("", String::as_str)
    }
}

/// Every entry of a panel file that names a control, and those in it.
pub fn panels(text: &str, env: Env) -> Vec<Found> {
    fn add(node: Node, env: Env, path: &mut Vec<String>, out: &mut Vec<Found>) {
        path.push(node.key().to_owned());
        for child in node.live(env).filter(Node::is_block) {
            let control = child.live(env).filter(|one| same(one.key(), "controlname")).find_map(Node::value);
            if let Some(control) = control.filter(|control| !control.is_empty()) {
                let at = out.len();
                out.push(Found { path: path.clone(), control: control.to_lowercase() });
                out[at].path.push(child.key().to_owned());
                add(child, env, path, out);
            }
        }
        path.pop();
    }
    let doc = Doc::read(text);
    let mut out = Vec::new();
    if let Some(top) = doc.block() {
        add(top, env, &mut Vec::new(), &mut out);
    }
    out
}

/// The regular expression of a rule. A browser has them, and nothing else that this runs in needs one: there a name is
/// plain letters, with `^` or `$` at its ends, and any other finds nothing.
struct Name {
    #[cfg(target_arch = "wasm32")]
    test: Option<js_sys::RegExp>,
    #[cfg(not(target_arch = "wasm32"))]
    test: String,
}

impl Name {
    #[cfg(target_arch = "wasm32")]
    fn new(name: &str) -> Self {
        use js_sys::wasm_bindgen::JsCast;
        // `RegExp::new` would stop the program at one that is none.
        let make = js_sys::Reflect::get(&js_sys::global(), &"RegExp".into()).ok();
        let make = make.and_then(|make| make.dyn_into::<js_sys::Function>().ok());
        let with = js_sys::Array::of2(&name.into(), &"i".into());
        Self { test: make.and_then(|make| js_sys::Reflect::construct(&make, &with).ok()?.dyn_into().ok()) }
    }
    #[cfg(target_arch = "wasm32")]
    fn fits(&self, name: &str) -> bool {
        self.test.as_ref().is_some_and(|test| test.test(name))
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn new(name: &str) -> Self {
        Self { test: name.chars().map(fold).collect() }
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn fits(&self, name: &str) -> bool {
        let name: String = name.chars().map(fold).collect();
        let (from_start, test) = self.test.strip_prefix('^').map_or((false, &*self.test), |rest| (true, rest));
        let (to_end, test) = test.strip_suffix('$').map_or((false, test), |rest| (true, rest));
        if test.contains(|c: char| "\\^$.*+?()[]{}|".contains(c)) {
            return false;
        }
        match (from_start, to_end) {
            (true, true) => name == test,
            (true, false) => name.starts_with(test),
            (false, true) => name.ends_with(test),
            _ => name.contains(test),
        }
    }
}
