//! `scripts/web-rs/games.mjs` in Rust: what it builds and why is written there.
//!
//!     pack-games [--quick] [--out <folder>] [<id>…]        # web-rs/client/games

use std::{fs, path};

use indexmap::IndexMap;
use regex::Regex;
use site_pack::{Result, TARGET, Work, command, names, run, strict, target_dir, wasm_opt, workspace, write_named};

const MOST_KB: f64 = 200.0;

/// A game that does not start says so at once.
const START: &str = "await __wbg_init().catch((error) => {
  const broken = document.getElementById('play-broken');
  document.getElementById('play-wait')?.replaceWith(...broken.content.cloneNode(true).childNodes);
  throw error;
});
";

#[derive(serde::Deserialize)]
struct Page {
    most: Option<f64>,
}

fn main() -> Result {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let out = match args.iter().position(|arg| arg == "--out") {
        Some(at) => {
            let folder = args.drain(at..args.len().min(at + 2)).nth(1).ok_or("--out needs a folder")?;
            path::absolute(folder)?
        }
        None => workspace().join("client/games"),
    };
    let quick = args.iter().any(|arg| arg == "--quick");
    if quick && strict() {
        return Err("--quick is not for what ships".into());
    }
    let profile = if quick { "browser-quick" } else { "browser" };
    let games = workspace().join("games");
    let mut all = names(&games)?;
    all.retain(|id| games.join(id).join("page.json").exists());
    let wanted: Vec<String> = args.into_iter().filter(|arg| !arg.starts_with("--")).collect();
    let unknown: Vec<&str> = wanted.iter().filter(|id| !all.contains(id)).map(String::as_str).collect();
    if !unknown.is_empty() {
        return Err(format!("no such game: {}", unknown.join(", ")).into());
    }
    let ids = if wanted.is_empty() { &all } else { &wanted };

    // A folder of its own: the site's part is built with other flags, and one build would undo the other's.
    let built = target_dir().join("games");
    run(command("cargo")
        .args(["build", "--locked", "--lib", "--profile", profile, "--target", TARGET])
        .args(ids.iter().flat_map(|id| ["-p", id]))
        .env("CARGO_TARGET_DIR", &built))?;

    fs::create_dir_all(&out)?;
    let list = out.join("games.json");
    let mut entries: IndexMap<String, IndexMap<String, String>> =
        if list.exists() { serde_json::from_str(&fs::read_to_string(&list)?)? } else { IndexMap::new() };
    let comments = Regex::new(r"(?m)^\s*(?://.*|/\*\*[\s\S]*?\*/)\n")?;
    let work = Work::new("web-rs-games-")?;
    for id in ids {
        let stem = id.replace('-', "_");
        let folder = work.0.join(id);
        run(command("wasm-bindgen")
            .args(["--target", "web", "--no-typescript", "--out-dir"])
            .arg(&folder)
            .args(["--out-name", &stem])
            .arg(built.join(TARGET).join(profile).join(format!("{stem}.wasm"))))?;
        if folder.join("snippets").exists() {
            return Err(format!("{id}: a crate brings its own JavaScript").into());
        }
        let made = folder.join(format!("{stem}_bg.wasm"));
        let bytes =
            if quick { fs::read(&made)? } else { wasm_opt(&made, &folder.join("small.wasm"), &["simd"], "games")? };
        let (wasm, wasm_kb) = write_named(&out, id, "wasm", &bytes, quick)?;
        let glue = fs::read_to_string(folder.join(format!("{stem}.js")))?.replace(&format!("{stem}_bg.wasm"), &wasm);
        let glue = comments.replace_all(&glue, "");
        let (js, js_kb) = write_named(&out, id, "js", format!("{glue}\n{START}").as_bytes(), quick)?;
        for old in entries.get(id).into_iter().flat_map(IndexMap::values) {
            if *old != wasm && *old != js {
                for end in ["", ".br"] {
                    match fs::remove_file(out.join(format!("{old}{end}"))) {
                        Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
                        _ => {}
                    }
                }
            }
        }
        entries.insert(id.clone(), IndexMap::from([("js".into(), js), ("wasm".into(), wasm)]));
        let total = wasm_kb + js_kb;
        let page: Page = serde_json::from_str(&fs::read_to_string(games.join(id).join("page.json"))?)?;
        let most = page.most.unwrap_or(MOST_KB);
        println!("[games] {id}: {:.0} KB, {total:.1} KB compressed with its script", bytes.len() as f64 / 1024.0);
        if !quick && total > most {
            return Err(format!("{id} is {total:.0} KB compressed, over {most} KB").into());
        }
    }
    entries.retain(|id, _| all.contains(id));
    fs::write(&list, serde_json::to_string(&entries)?)?;
    Ok(())
}
