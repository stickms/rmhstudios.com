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

/// Whether a character is written as `%41` that needs no such thing. Node's router writes it plainly first, and it may then
/// be a fixed part, or dots.
fn is_overspelled(part: &str) -> bool {
    part.split('%').skip(1).any(|code| {
        let byte = code.get(..2).and_then(|code| u8::from_str_radix(code, 16).ok());
        byte.is_some_and(|byte| byte.is_ascii_alphanumeric() || b"-._~".contains(&byte))
    })
}

/// The endpoint `path` names, and its params. None also for a path spelled in any way that Node would tidy first: it
/// knows how.
pub fn find(path: &str) -> Option<(&'static str, Params)> {
    let parts: Vec<&str> = parts(path).collect();
    let plain = |part: &&str| {
        let is_dots = |text: &str| matches!(text, "." | "..");
        !part.is_empty() && !part.contains('\\') && !is_dots(part.trim_end_matches("%20")) && !is_overspelled(part)
    };
    // Node loses the spaces an address ends with.
    if !path.starts_with("/api/") || path.ends_with("%20") || !parts.iter().all(plain) {
        return None;
    }
    let template = walk(&PATHS, &parts)?;
    let mut params = Params::new();
    for (of, part) in self::parts(template).zip(&parts) {
        match of.strip_prefix('$') {
            // The rest of the path, as it is written: each endpoint of one reads it itself. The catch-all of the whole
            // API and of signing in are Node's.
            Some("") if template != "/api/$" && template != "/api/auth/$" => {
                let before = self::parts(template).count() - 1;
                params.push(("_splat", parts[before..].join("/")));
                break;
            }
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
            "/api/rmharks/a%20",
            "/api/rmharks/..%20/viewer",
            "/api/rmharks/%62ulk",
            "/api/%72mharks/a",
            "/api/rmharks/a%7Eb",
            "/api/nothing-of-the-kind",
            "/api/auth/get-session",
            "/viewer",
        ] {
            assert_eq!(name(path), None, "{path}");
        }
    }
}
