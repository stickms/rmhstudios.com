//! A panel's own settings: its keys that have a value, on one platform and in one layout.

use crate::cond::Env;
use crate::js::{Named, parse_float};
use crate::kv::Node;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    pub env: Env,
    /// `<key>_minmode` goes before `<key>`: the HUD's small layout.
    pub minmode: bool,
}

/// Keys are in small letters, in the file's order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Props {
    own: Named<String>,
    minmode: bool,
    /// What answers for a key that is not in `own`.
    under: Option<Box<Props>>,
}

/// More keys than any panel has. Each is looked for among all before it, and a file may be anybody's.
const MOST: usize = 2000;

fn number(value: Option<&str>, otherwise: f64) -> f64 {
    value.and_then(parse_float).unwrap_or(otherwise)
}
fn truth(value: Option<&str>, otherwise: bool) -> bool {
    value.map_or(otherwise, |value| !matches!(value, "0" | "") && !value.eq_ignore_ascii_case("false"))
}

impl Props {
    pub fn of(node: Node, reading: Reading) -> Self {
        Self::of_all(node.children(), reading)
    }

    /// Of entries that stand in several files, as `#base` puts them together.
    pub fn of_all<'a>(entries: impl Iterator<Item = Node<'a>>, reading: Reading) -> Self {
        let mut own = Named::default();
        for child in entries.filter(|child| reading.env.allows(child.cond())) {
            let Some(value) = child.value() else { continue };
            let key = child.key().to_lowercase();
            // Of two the engine reads the first.
            if own.len() < MOST && !own.has(&key) {
                own.0.push((key, value.to_owned()));
            }
        }
        Self { own, minmode: reading.minmode, under: None }
    }

    pub fn from_pairs<'a>(pairs: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let own = pairs.into_iter().map(|(key, value)| (key.to_lowercase(), value.to_owned())).collect();
        Self { own, ..Self::default() }
    }

    /// These settings, and `under` where these say nothing.
    pub fn over(mut self, under: Self) -> Self {
        self.under = Some(Box::new(match self.under.take() {
            Some(had) => had.over(under),
            None => under,
        }));
        self
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        let key = key.to_lowercase();
        self.find(&key)
    }
    fn find(&self, key: &str) -> Option<&str> {
        let small = if self.minmode { self.own.get(&[key, "_minmode"].concat()) } else { None };
        let own = small.or_else(|| self.own.get(key));
        own.map(String::as_str).or_else(|| self.under.as_ref()?.find(key))
    }
    pub fn has(&self, key: &str) -> bool {
        self.get(key).is_some()
    }
    pub fn num(&self, key: &str, otherwise: f64) -> f64 {
        number(self.get(key), otherwise)
    }
    pub fn bool(&self, key: &str, otherwise: bool) -> bool {
        truth(self.get(key), otherwise)
    }
    /// Those of what lies under first.
    pub fn keys(&self) -> Vec<&str> {
        let mut keys = self.under.as_ref().map(|under| under.keys()).unwrap_or_default();
        for (key, _) in self.own.iter() {
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
        keys
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cond::{PC, X360};
    use crate::kv::Doc;

    #[test]
    fn a_panels_settings() {
        let doc = Doc::read("p { Wide 10 wide 20 wide_minmode 5 visible 0 [$X360] visible False [$WIN32] tall 7px }");
        let node = doc.block().unwrap();
        let read = |env, minmode| Props::of(node, Reading { env, minmode });
        let pc = read(PC, false);
        assert_eq!((pc.num("WIDE", 0.0), pc.num("tall", 0.0), pc.num("xpos", 3.0)), (10.0, 7.0, 3.0));
        assert!(!pc.bool("visible", true) && pc.get("visible") == Some("False"));
        assert_eq!(read(X360, true).get("wide"), Some("5"));
        let over = Props::from_pairs([("wide", "1"), ("zpos", "2")]).over(pc);
        assert_eq!((over.get("wide"), over.get("tall")), (Some("1"), Some("7px")));
        assert_eq!(over.keys(), ["wide", "wide_minmode", "visible", "tall", "zpos"]);
    }
}
