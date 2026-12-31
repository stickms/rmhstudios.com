//! `scripts/web-rs/client.mjs` in Rust: what it builds and why is written there.
//!
//!     pack-client [--quick] [<output folder>]        # web-rs/client

use std::path::Path;
use std::{fs, path};

use indexmap::IndexMap;
use regex::{Captures, Regex};
use site_pack::{Result, TARGET, Work, command, names, run, strict, target_dir, wasm_opt, workspace, write_named};

/// Every page with script loads the main file and the script.
const MOST_KB: f64 = 240.0;

/// The browser's classes a page's realm makes for it.
const MAKERS: [&str; 6] =
    ["WebSocket", "EventSource", "MutationObserver", "IntersectionObserver", "ResizeObserver", "PerformanceObserver"];

/// Starts each island on the page, outermost first.
const START: &str = r"
return async () => {
  await __wbg_init({ module_or_path: await compiled(WASM) });
  if (realm.state !== 'on') return;
  start();
  const islands = { ISLANDS };
  const above = [];
  const visit = (node) => {
    if (node.localName === 'leptos-island') {
      above.at(-1)?.();
      islands[node.dataset.component]?.(node);
    }
    const children = node.localName === 'leptos-children';
    if (children) above.push(node.$$on_hydrate);
    for (const child of node.children) visit(child);
    if (children) above.pop();
  };
  visit(document.body);
  attach();
};
";

/// The compiled files, which every page of this document starts from.
const COMPILED: &str = r"
const files = new Map();
const compiled = (name) => {
  if (!files.has(name)) {
    const file = WebAssembly.compileStreaming(fetch(new URL(name, import.meta.url)));
    file.catch(() => files.delete(name));
    files.set(name, file);
  }
  return files.get(name);
};
";

#[derive(serde::Serialize)]
struct Entry {
    js: String,
    wasm: String,
    parts: Vec<String>,
    needs: IndexMap<String, Vec<String>>,
}

/// Makes the glue wasm-bindgen wrote the code of one page of many. Every rule must find what it is for.
fn per_page(mut glue: String) -> Result<String> {
    // How many of the matches, 0 being all of them; the pattern; what goes there.
    let rules: [(usize, &str, &str); 14] = [
        (0, r"(?m)^export (function|class)", "${1}"),
        (1, r"(?m)^export \{.*\};?$", ""),
        (0, r#"const src = fetch\(new URL\(("[^"]+"), import\.meta\.url\)\);"#, "const src = compiled(${1});"),
        (
            0,
            r"return async \(imports\) => \(WebAssembly\.instantiateStreaming\(src, imports\)\);",
            "return async (imports) => ({ instance: await WebAssembly.instantiate(await src, imports) });",
        ),
        (0, r"(?-u:\b)(arg[0-9])\.addEventListener\(", "realm.listen(${1}, "),
        (0, r"(?-u:\b)(arg[0-9])\.removeEventListener\(", "realm.unlisten(${1}, "),
        (0, r"(?-u:\b)(arg[0-9])\.setInterval\(", "realm.every(${1}, "),
        (0, r"(?-u:\b)(arg[0-9])\.setTimeout\(", "realm.later(${1}, "),
        (0, r"(?-u:\b)(arg[0-9])\.(on[a-z]+) = (arg[0-9]);", "realm.tie(${1}, '${2}', ${3});"),
        (0, r"(?-u:\b)(arg[0-9])\.clearInterval\((arg[0-9])\);", "${1}.clearInterval(${2}); realm.stopEvery(${2});"),
        (0, r"(?-u:\b)(arg[0-9])\.pushState\(", "moves.push(${1}, "),
        (0, r"(?-u:\b)(arg[0-9])\.replaceState\(", "moves.replace(${1}, "),
        (0, r"(?-u:\b)(arg[0-9])\.assign\((getStringFromWasm0\([^)]*\))\);", "moves.assign(${1}, ${2});"),
        // The two kinds of closure: nothing calls into a page that is not on.
        (0, r"(const real = \(\.\.\.args\) => \{\n)", "${1}        if (!realm.runs(real, args)) return;\n"),
    ];
    for (limit, what, by) in rules {
        let now = Regex::new(what)?.replacen(&glue, limit, by).into_owned();
        if now == glue {
            return Err(format!("wasm-bindgen's glue has no {what}").into());
        }
        glue = now;
    }
    Ok(glue)
}

/// Cuts the built file as each cost says, and leaves the cut with the smallest main file in `work`.
fn split(built: &Path, work: &Path, quick: bool) -> Result {
    let costs = [("16384", "0.01"), ("8192", "0.02"), ("8192", "0.01"), ("4096", "0.01")];
    let unasked = Regex::new(r"No corresponding imports for split export\(s\) (.*)")?;
    let mut tried = Vec::new();
    for (request, chance) in &costs[..if quick { 1 } else { costs.len() }] {
        let folder = work.join(format!("cut-{request}-{chance}"));
        let said = std::process::Command::new("wasm-split-cli")
            .args(["--cost-model", "binary", "--request-cost", request, "--load-probability", chance])
            .args(["--out-name", "site"])
            .args([built, &folder])
            .output()?;
        let words = format!("{}{}", String::from_utf8_lossy(&said.stdout), String::from_utf8_lossy(&said.stderr));
        if !said.status.success() {
            return Err(format!("wasm-split-cli failed: {words}").into());
        }
        if let Some(found) = unasked.captures(&words) {
            let part = &found[1];
            return Err(
                format!("nothing calls this part of browser/lazy.rs, so every page would load it: {part}").into()
            );
        }
        let size = fs::metadata(folder.join("site.wasm"))?.len() + 1024 * names(&folder)?.len() as u64;
        tried.push((size, folder));
    }
    // The first of the smallest.
    let best = tried.iter().min_by_key(|(size, _)| *size).ok_or("nothing was cut")?;
    for file in names(&best.1)? {
        fs::rename(best.1.join(&file), work.join(&file))?;
    }
    for (_, folder) in &tried {
        fs::remove_dir_all(folder)?;
    }
    Ok(())
}

fn main() -> Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let quick = args.iter().any(|arg| arg == "--quick");
    if quick && strict() {
        return Err("--quick is not for what ships".into());
    }
    let profile = if quick { "browser-quick" } else { "browser" };
    let out = match args.iter().find(|arg| !arg.starts_with("--")) {
        Some(folder) => path::absolute(folder)?,
        None => workspace().join("client"),
    };

    // The splitter moves functions between files, and needs to know every place that names one.
    let flags = format!("{} -Clink-args=--emit-relocs", std::env::var("RUSTFLAGS").unwrap_or_default());
    run(command("cargo")
        .args(["build", "--locked", "--profile", profile, "--target", TARGET, "-p", "site-client"])
        .env("RUSTFLAGS", flags.trim()))?;

    let work = Work::new("web-rs-client-")?;
    let work = &work.0;
    split(&target_dir().join(TARGET).join(profile).join("site_client.wasm"), work, quick)?;
    let cut: Vec<String> =
        names(work)?.into_iter().filter(|file| file.ends_with(".wasm") && file != "site.wasm").collect();
    // The parts share the main file's table of functions, which wasm-bindgen drops unless told.
    run(command("wasm-bindgen")
        .args(["--target", "web", "--no-typescript", "--keep-lld-exports", "--out-dir"])
        .arg(work)
        .args(["--out-name", "site"])
        .arg(work.join("site.wasm")))?;
    // The bytes of a WebAssembly file, as small as they get.
    let smallest = |file: &str| -> Result<Vec<u8>> {
        if quick {
            return Ok(fs::read(work.join(file))?);
        }
        wasm_opt(&work.join(file), &work.join(format!("small-{file}")), &[], "web-rs")
    };

    // `games/` is pack-games's.
    fs::create_dir_all(&out)?;
    for file in names(&out)?.iter().filter(|file| *file != "games") {
        let path = out.join(file);
        if path.is_dir() { fs::remove_dir_all(path)? } else { fs::remove_file(path)? }
    }
    let mut total = 0.0;
    let mut write = |extension: &str, content: &[u8], stem: &str| -> Result<String> {
        let (name, small) = write_named(&out, stem, extension, content, quick)?;
        if stem == "site" {
            total += small;
        }
        println!("[web-rs] {name}: {:.0} KB, {small:.0} KB compressed", content.len() as f64 / 1024.0);
        Ok(name)
    };
    let wasm = write("wasm", &smallest("site_bg.wasm")?, "site")?;
    // The splitter's loaders go in the glue's file, as the object the import would have been.
    let loaders = fs::read_to_string(work.join("__wasm_split.js"))?;
    let mut loaders = Regex::new(r"(?m)^import .*$")?.replace(&loaders, "").into_owned();
    for file in &cut {
        let stem = file.strip_prefix("split_").unwrap_or(file);
        let stem = stem.strip_suffix(".wasm").unwrap_or(stem);
        let named = write("wasm", &smallest(file)?, stem)?;
        loaders = loaders.replace(&format!("\"./{file}\""), &serde_json::to_string(&format!("./{named}"))?);
    }
    let load: Vec<String> = Regex::new(r"(?m)^export const ((?-u:\w)+)")?
        .captures_iter(&loaders)
        .map(|found| found[1].to_string())
        .collect();
    let loaders = Regex::new(r"(?m)^export const ")?.replace_all(&loaders, "const ").into_owned();
    let imported = Regex::new(r#"(?m)^import \* as ((?-u:\w)+) from "./__wasm_split.js"$"#)?;
    let mut first: Option<String> = None;
    let glue = fs::read_to_string(work.join("site.js"))?;
    let glue = imported
        .replace_all(&glue, |found: &Captures<'_>| {
            let name = &found[1];
            if let Some(first) = &first {
                return format!("const {name} = {first};");
            }
            first = Some(name.to_string());
            format!("const {name} = (() => {{\n{loaders}\nreturn {{ {} }};\n}})();", load.join(", "))
        })
        .into_owned();
    if !cut.is_empty() && first.is_none() {
        return Err("wasm-bindgen no longer imports the loaders as it did".into());
    }
    let islands: Vec<String> = Regex::new(r"(?m)^export function ((?-u:\w)+_[0-9]+)\(el\)")?
        .captures_iter(&glue)
        .map(|found| found[1].to_string())
        .collect();
    if islands.is_empty() {
        return Err("wasm-bindgen exported no island".into());
    }
    let start = START.replacen("WASM", &serde_json::to_string(&wasm)?, 1).replacen("ISLANDS", &islands.join(", "), 1);
    let pages = fs::read_to_string(workspace().join("crates/client/pages.js"))?;
    let pages = Regex::new(r"(?m)^export ")?.replace_all(&pages, "");
    let page = format!(
        "const makePage = (realm, moves) => {{\nconst {{ {} }} = realm.makers();\n{}{start}}};",
        MAKERS.join(", "),
        per_page(glue)?
    );
    let whole = [COMPILED, &pages, &page, "await startPages(makePage);\n"].join("\n");
    let js = write("js", whole.as_bytes(), "site")?;
    // `const NAME = …makeLoad(() => { … new URL("./FILE" … }, [NAMES]…`: a part's own file, and those it shares.
    let loader = Regex::new(
        r#"(?m)^const ((?-u:\w)+) = (?:wrapAsyncCb\()?makeLoad\([\s\S]*?new URL\("\./([^"]+)"[\s\S]*?^, \[(.*)\]\)"#,
    )?;
    let separator = Regex::new(r",\s*")?;
    let mut files: IndexMap<String, Vec<String>> = IndexMap::new();
    let mut needs = IndexMap::new();
    for found in loader.captures_iter(&loaders) {
        let mut wanted = vec![found[2].to_string()];
        for other in separator.split(&found[3]) {
            wanted.extend(files.get(other).into_iter().flatten().cloned());
        }
        if let Some(part) = found[1].strip_prefix("__wasm_split_load_").filter(|part| !part.is_empty()) {
            needs.insert(part.to_string(), wanted.clone());
        }
        files.insert(found[1].to_string(), wanted);
    }
    if files.len() != cut.len() {
        return Err("wasm-split-cli no longer writes its loaders as it did".into());
    }
    let parts = names(&out)?.into_iter().filter(|file| file.ends_with(".wasm") && *file != wasm).collect();
    if !quick && total > MOST_KB {
        return Err(format!("the browser's part is {total:.0} KB compressed, over {MOST_KB} KB").into());
    }
    let entry = Entry { js, wasm, parts, needs };
    fs::write(out.join("entry.json"), serde_json::to_string(&entry)?)?;
    Ok(())
}
