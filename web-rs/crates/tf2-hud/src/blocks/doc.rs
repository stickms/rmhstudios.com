//! The file the blocks are in. It may have been edited by hand, or written by a newer editor.

use std::collections::{BTreeMap, BTreeSet};

use super::{Block, Member, Rule, is_sharable};
use crate::js::Named;
use crate::json::{Any, map};

fn member(of: &Any) -> Option<Member> {
    let texts = |key| of.get(key).map(Any::texts).unwrap_or_default();
    let path = texts("path");
    let file = of.get("file")?.text()?.to_owned();
    (!path.is_empty()).then(|| Member { file, path, pinned: texts("pinned") })
}

fn block(of: &Any) -> Option<Block> {
    let text = |key| of.get(key).and_then(Any::text).map(str::to_owned);
    let mut shared = Named::default();
    if let Some(Any::Map(all)) = of.get("shared") {
        // Each name once, where it came first and with the value it had last.
        let mut last: BTreeMap<&str, &Any> = all.iter().map(|(key, value)| (key.as_str(), value)).collect();
        for (key, _) in all.iter().filter(|(key, _)| is_sharable(key)) {
            if let Some(value) = last.remove(key.as_str()).and_then(Any::text) {
                shared.0.push((key.clone(), value.to_owned()));
            }
        }
    }
    let rule = of.get("rule").filter(|rule| rule.get("files").is_some_and(|files| files.list().is_some()));
    Some(Block {
        id: text("id")?,
        name: text("name")?,
        members: of.get("members").and_then(Any::list).unwrap_or_default().iter().filter_map(member).collect(),
        shared,
        rule: rule.map(|rule| Rule {
            files: rule.get("files").map(Any::texts).unwrap_or_default(),
            controls: rule.get("controls").filter(|controls| controls.list().is_some()).map(Any::texts),
            name: rule.get("name").and_then(Any::text).map(str::to_owned),
        }),
        preset: text("preset"),
    })
}

/// The blocks of the file's text. What is no block is not read, and of two with one id the first is.
pub fn read(text: Option<&str>) -> Vec<Block> {
    let read = text.and_then(Any::read);
    let all = read.as_ref().and_then(|read| read.get("blocks")).and_then(Any::list).unwrap_or_default();
    let mut seen = BTreeSet::new();
    all.iter().filter_map(block).filter(|block| seen.insert(block.id.clone())).collect()
}

pub fn write(blocks: &[Block]) -> String {
    let blocks = blocks.iter().map(|block| {
        let members = block.members.iter().map(|member| {
            map([
                ("file", member.file.as_str().into()),
                ("path", member.path.as_slice().into()),
                ("pinned", member.pinned.as_slice().into()),
            ])
        });
        let mut out = vec![
            ("id", block.id.as_str().into()),
            ("name", block.name.as_str().into()),
            ("members", Any::List(members.collect())),
            ("shared", (&block.shared).into()),
        ];
        out.extend(block.preset.as_deref().map(|preset| ("preset", preset.into())));
        out.extend(block.rule.as_ref().map(|rule| {
            let mut out = vec![("files", rule.files.as_slice().into())];
            out.extend(rule.controls.as_deref().map(|controls| ("controls", controls.into())));
            out.extend(rule.name.as_deref().map(|name| ("name", name.into())));
            ("rule", named(out))
        }));
        named(out)
    });
    let mut text = map([("version", 1.0.into()), ("blocks", Any::List(blocks.collect()))]).pretty();
    text.push('\n');
    text
}

fn named(all: Vec<(&str, Any)>) -> Any {
    Any::Map(all.into_iter().map(|(name, value)| (name.to_owned(), value)).collect())
}
