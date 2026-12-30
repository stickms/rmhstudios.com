//! Which endpoint a path is, among all the site has (`paths.txt`, written by `pnpm api:routes`), as
//! `lib/api/route-match.ts` and the router in front of it decide it.

use std::collections::HashMap;
use std::sync::LazyLock;

use crate::js;

/// The parts of a path that vary, by name and decoded.
pub type Params = Vec<(&'static str, String)>;

#[derive(Default)]
struct Node {
    fixed: HashMap<String, Node>,
    any: Option<Box<Node>>,
    /// Takes the rest of the path, whatever it is.
    rest: Option<&'static str>,
    here: Option<&'static str>,
}

static PATHS: LazyLock<Node> = LazyLock::new(|| {
    let mut root = Node::default();
    for template in include_str!("paths.txt").lines() {
        let mut node = &mut root;
        let parts: Vec<&str> = parts(template).collect();
        for (i, part) in parts.iter().enumerate() {
            if *part == "$" {
                node.rest = Some(template);
                break;
            }
            node = if part.starts_with('$') {
                node.any.get_or_insert_default()
            } else {
                node.fixed.entry(part.to_ascii_lowercase()).or_default()
            };
            if i + 1 == parts.len() {
                node.here = Some(template);
            }
        }
    }
    root
});

fn parts(path: &str) -> impl Iterator<Item = &str> {
    path.trim_start_matches('/').split('/')
}

/// A fixed part before a part that varies, and either before one that takes the rest.
fn walk(node: &Node, parts: &[&str]) -> Option<&'static str> {
    let Some((part, left)) = parts.split_first() else { return node.here };
    node.fixed
        .get(&part.to_ascii_lowercase())
        .and_then(|next| walk(next, left))
        .or_else(|| node.any.as_deref().and_then(|next| walk(next, left)))
        .or(node.rest)
}

/// The endpoint `path` names, and its params. None also for a path spelled in any way that Node would tidy first: it
/// knows how.
pub fn find(path: &str) -> Option<(&'static str, Params)> {
    let parts: Vec<&str> = parts(path).collect();
    let plain = |part: &&str| {
        let is_dots = |text: &str| matches!(text, "." | "..");
        !part.is_empty() && !part.contains('\\') && !is_dots(&part.to_ascii_lowercase().replace("%2e", "."))
    };
    // Nor does Node leave a last part that is nothing but spaces.
    let is_blank = parts.last().is_some_and(|last| last.replace("%20", "").is_empty());
    if !path.starts_with("/api/") || is_blank || !parts.iter().all(plain) {
        return None;
    }
    let template = walk(&PATHS, &parts)?;
    let mut params = Params::new();
    for (of, part) in self::parts(template).zip(&parts) {
        match of.strip_prefix('$') {
            Some("") => return None,
            Some(name) => params.push((name, js::decode_component(part)?)),
            None if of != *part => return None,
            None => {}
        }
    }
    Some((template, params))
}

/// Whether the site has an endpoint of this name at all.
pub fn exists(template: &str) -> bool {
    include_str!("paths.txt").lines().any(|line| line == template)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(path: &str) -> Option<&'static str> {
        find(path).map(|(template, _)| template)
    }

    #[test]
    fn every_endpoint_is_found_under_its_own_name() {
        for template in include_str!("paths.txt").lines().filter(|line| !line.ends_with("/$")) {
            let path = template.replace('$', "x-");
            assert_eq!(name(&path), Some(template), "{path}");
        }
    }

    #[test]
    fn a_fixed_part_wins_over_one_that_varies() {
        assert_eq!(name("/api/rmharks/abc"), Some("/api/rmharks/$id"));
        assert_eq!(find("/api/rmharks/a%2Fb").unwrap().1, [("id", "a/b".to_owned())]);
        // Node finds this one whatever its case, so it is not a post called `BULK`. Nor is it spelled as Rust has it.
        for template in include_str!("paths.txt").lines().filter(|line| !line.contains('$')) {
            assert_eq!(name(&template.to_ascii_uppercase().replacen("/API/", "/api/", 1)), None, "{template}");
        }
    }

    #[test]
    fn what_node_tidies_first_is_nodes() {
        for path in [
            "/api/viewer/",
            "/api//viewer",
            "/api/x/../viewer",
            "/api/%2e%2E/viewer",
            "/api/rmharks/%zz",
            "/api/rmharks/%20%20",
            "/api/rmharks/a\\b",
            "/api/nothing-of-the-kind",
            "/api/auth/get-session",
            "/viewer",
        ] {
            assert_eq!(name(path), None, "{path}");
        }
    }
}
