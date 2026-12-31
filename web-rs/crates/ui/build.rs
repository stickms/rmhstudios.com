//! Finds the words the browser says (the islands', and the behaviours'), so that a page carries the translations of those
//! and no others.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::{env, fs};

/// The string literal right after each `name`, spaces and line breaks aside.
fn literals<'a>(code: &'a str, name: &str) -> impl Iterator<Item = &'a str> {
    code.match_indices(name)
        .filter_map(move |(at, name)| code[at + name.len()..].trim_start().strip_prefix('"')?.split('"').next())
}

fn main() {
    let mut words = BTreeMap::<String, BTreeSet<String>>::new();
    let mut folders: Vec<_> = [
        "src/islands",
        "src/browser",
        "src/calc",
        "../cars/src/app",
        "../cars/src/browser",
        "../dunesday/src/browser",
        "../doctrine/src/browser",
        "../odds/src/browser",
    ]
    .map(Path::new)
    .map(Path::to_path_buf)
    .into();
    for folder in &folders {
        println!("cargo::rerun-if-changed={}", folder.display());
    }
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let code = fs::read_to_string(&path).expect("a readable source file");
                // `word(..)` is the composer's short way to a word of `feed`.
                let keys: Vec<_> = [".s(", ".with(", ".count(", "word("]
                    .iter()
                    .flat_map(|call| literals(&code, call))
                    .map(str::to_owned)
                    .collect();
                let feed = literals(&code, "word(").next().map(|_| "feed");
                for namespace in literals(&code, "use_t(").chain(feed) {
                    words.entry(namespace.to_owned()).or_default().extend(keys.iter().cloned());
                }
            }
        }
    }
    let words: Vec<_> = words.iter().map(|(ns, keys)| (ns, keys.iter().collect::<Vec<_>>())).collect();
    let code = format!("&{words:?}").replace(", [", ", &[");
    let out = env::var_os("OUT_DIR").expect("cargo sets OUT_DIR");
    fs::write(Path::new(&out).join("island_words.rs"), code).expect("a writable OUT_DIR");
}
