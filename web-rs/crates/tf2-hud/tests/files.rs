//! KeyValues, the scheme and where panels stand (`compare/files.ts`).

mod common;

use common::{base, compare, json};
use serde_json::{Value, json};
use tf2_hud::cond::Env;
use tf2_hud::kv::{self, Doc, Node};
use tf2_hud::layout::{self, Rect};
use tf2_hud::props::{Props, Reading};
use tf2_hud::scheme::Scheme;

fn tree(node: Node) -> Value {
    let (start, end) = node.range();
    let children = node.is_block().then(|| node.children().map(tree).collect::<Vec<_>>());
    json!([node.key(), node.value(), node.cond(), start, end, children])
}

fn read(text: &str, env: Env, minmode: bool) -> Value {
    let doc = Doc::read(text);
    let mut props = Vec::new();
    let screen = Rect { x: 0.0, y: 0.0, w: 1706.0, h: 960.0 };
    let sibling = Rect { x: 10.0, y: 20.0, w: 31.0, h: 41.0 };
    doc.top().walk(
        &mut |node, _| {
            if node.is_block() {
                let own = Props::of(node, Reading { env, minmode });
                let keys: Vec<_> = own.keys().into_iter().map(|key| (key, own.get(key))).collect();
                let rect = layout::place(&own, screen, 2.0, Some(sibling));
                props.push(json!([keys, rect, own.num("zpos", -1.0), own.bool("visible", true)]));
            }
            true
        },
        0,
    );
    let problems: Vec<_> = doc.problems.iter().map(|p| (p.warning, &p.message, p.line, p.column, p.at)).collect();
    json!({ "roots": doc.roots().map(tree).collect::<Vec<_>>(), "problems": problems, "props": props })
}

fn scheme(text: &str, env: Env, height: f64) -> Value {
    let read = Scheme::read(text, env);
    let fonts: Vec<_> = read
        .fonts
        .iter()
        .map(|(name, _)| {
            let picked = read.font(Some(name), height).map(|(def, px)| json!({ "def": def, "px": px }));
            json!([picked, read.describe_font(name, height)])
        })
        .collect();
    let colors = [false, true].map(|base| {
        let all = read.list_colors(base);
        json(all.into_iter().map(|c| (c.name, c.raw, c.rgba, c.alias)).collect::<Vec<_>>())
    });
    json!({ "read": read, "fonts": fonts, "colors": colors })
}

fn edits(ask: &Value, text: &str, env: Env) -> Value {
    let path: Vec<_> = ask["path"].as_array().unwrap().iter().map(|key| key.as_str().unwrap()).collect();
    let value = ask["value"].as_str().unwrap();
    let mut out = vec![
        kv::set(text, &path, value, Some(env)),
        kv::set(text, &path, value, None),
        kv::remove(text, &path, Some(env)),
        kv::rename(text, &path, value),
        kv::add_block(text, &path[..path.len() - 1], value, &[("ControlName", "Label"), ("x", value)]),
    ];
    let by = ask["by"].as_f64().unwrap();
    for raw in ["r120", "c-40", "7", "cs-0.5", "c-34+273", "f20", "junk", ".5", " R-3-2-1", value] {
        out.extend([layout::shift(Some(raw), by), layout::grow(Some(raw), by)]);
    }
    json(out)
}

#[test]
fn files_are_read_and_edited_as_the_typescript_does() {
    compare("files", |ask| {
        let env = Env::named(ask["env"].as_str().unwrap()).unwrap();
        let of = |key: &str| ask[key].as_str().map(str::to_owned);
        if let Some(path) = of("scheme") {
            return scheme(&base(&path).unwrap_or_default(), env, ask["height"].as_f64().unwrap());
        }
        let text = of("text").unwrap_or_else(|| base(&of("file").unwrap()).unwrap());
        if ask["path"].is_array() {
            return edits(ask, &text, env);
        }
        read(&text, env, ask["minmode"].as_bool().unwrap())
    });
}
