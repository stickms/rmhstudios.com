//! A project: its files, their history, zips, and how it is stored (`compare/project.ts`).

mod common;

use common::{base, compare, json};
use serde_json::{Value, json};
use tf2_hud::drafts::{self, Draft, Kept};
use tf2_hud::project::base::{Entry, Source};
use tf2_hud::project::text::{decode, from_editor, has_crlf, place_in_editor, to_editor};
use tf2_hud::project::{Base, Body, File, Index, Meta, Overlay, Project, Sha1, diff, paths};
use tf2_hud::view::{self, Prefs, SCREENS, View};
use tf2_hud::zip::{self, Export, Scope, Zip};

const NAMES: [&str; 10] = [
    "resource/ui/a.res",
    "resource/ui/b2.res",
    "resource/ui/b10.res",
    "resource/ui/sub/c.res",
    "resource/ui/sub/d.res",
    "resource/clientscheme.res",
    "scripts/hud.txt",
    "materials/hud/x.vtf",
    "materials/hud/x.vmt",
    "info.vdf",
];

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
fn text(of: &Value) -> &str {
    of.as_str().unwrap()
}
fn list(of: &Value) -> &[Value] {
    of.as_array().map_or(&[], Vec::as_slice)
}
fn bytes(of: &Value) -> Vec<u8> {
    list(of).iter().map(|n| n.as_u64().unwrap() as u8).collect()
}

fn shown(file: Option<&File>) -> Value {
    file.map_or(Value::Null, |file| {
        let kind = if matches!(file.body, Body::Text(_)) { "text" } else { "binary" };
        json!([kind, file.sha1, hex(file.bytes())])
    })
}
fn listed(overlay: &Overlay) -> Value {
    overlay.iter().map(|(path, file)| json!([&**path, shown(file)])).collect()
}

fn index(files: &Value) -> Index {
    let source = Source { commit: "c0".into(), ..Source::default() };
    let entry = |text: &str| Entry { size: text.len() as f64, sha1: Some(Sha1::of(text.as_bytes())) };
    Index::new(2.0, source, list(files).iter().map(|file| (text(&file[0]), entry(text(&file[1])))))
}
/// A base with all its files here.
fn full(files: &Value) -> Base {
    let mut base = Base::new(index(files));
    for file in list(files) {
        base.came(text(&file[0]), text(&file[1]).as_bytes());
    }
    base
}

fn files_of(record: &Value) -> Overlay {
    let mut out = Overlay::default();
    for entry in list(record) {
        let own = if entry[1].is_array() { bytes(&entry[1]) } else { Vec::new() };
        let kept = match &entry[1] {
            Value::Null => Kept::Deleted,
            Value::String(text) => Kept::Text(text),
            _ => Kept::Bytes(&own),
        };
        out.set(text(&entry[0]), kept.file());
    }
    out
}

fn about(overlay: &Overlay, base: Option<&Index>) -> Value {
    let changed: Vec<_> =
        overlay.changed(base).iter().map(|(path, status)| json!({ "path": &**path, "status": status })).collect();
    json!({
        "files": listed(overlay),
        "status": NAMES.map(|name| overlay.status(base, name)),
        "paths": overlay.paths(base).iter().map(|path| path.to_string()).collect::<Vec<_>>(),
        "changed": changed,
        "manifest": drafts::entries(overlay),
        "refused": drafts::too_much(overlay),
    })
}

fn history(ask: &Value) -> Value {
    let base = full(&ask["base"]);
    let i = base.index();
    let mut project = Project::default();
    let mut out = Vec::new();
    for step in list(&ask["steps"]) {
        let (now, a, b) = (step[0].as_f64().unwrap(), &step[2], &step[3]);
        match text(&step[1]) {
            "write" => project.write_text(i, text(a), text(b), step[4].as_str(), now),
            "create" => drop(project.create(i, text(a), text(b), now)),
            "delete" => drop(project.delete(i, text(a), now)),
            "rename" => drop(project.rename(&base, text(a), text(b), now)),
            "revert" => project.revert(text(a), now),
            "revertAll" => project.revert_all(now),
            "travel" => drop(project.travel(a.as_i64().unwrap() as isize)),
            "batch" => {
                let files = list(a).iter().map(|file| (text(&file[0]), text(&file[1])));
                project.write_all(i, "Several", files, b.as_str(), now);
            }
            _ => project.gesture = a.as_str().map(str::to_owned),
        }
        let steps = |all: &[tf2_hud::project::Step]| -> Vec<Value> {
            all.iter().map(|step| json!([step.label, step.at, listed(&step.overlay)])).collect()
        };
        let texts = NAMES.map(|name| project.text(&base, name).map(|text| text.to_string()));
        out.push(json!([steps(&project.past), steps(&project.future), texts]));
    }
    out.extend([about(&project.overlay, i), about(&project.overlay, None)]);
    out.into()
}

fn meta(of: &Value) -> Meta {
    serde_json::from_value(of.clone()).unwrap()
}

fn export(ask: &Value) -> Value {
    let (base, meta, overlay) = (full(&ask["base"]), meta(&ask["meta"]), files_of(&ask["files"]));
    let scope = if ask["export"] == "full" { Scope::Full } else { Scope::Changed };
    let zip = zip::export(&Export {
        meta: &meta,
        overlay: &overlay,
        base: &base,
        scope,
        info_vdf: ask["includeInfoVdf"] == true,
        blocks: ask["includeEditorData"] == true,
        license: Some("A licence"),
        time: zip::dos_time([2026, 12, 30, 23, 59, 58]),
    });
    let read = Zip::read(&zip).unwrap();
    let mut files: Vec<_> =
        read.files.iter().map(|file| (file.name.clone(), hex(&read.unpack(file).unwrap()))).collect();
    files.sort();
    json!({
        "files": files,
        "slug": zip::slug(&meta.name),
        "info": zip::info_vdf(&meta),
        "readme": zip::readme(&meta, scope, Some("c0")),
    })
}

fn unbase64(text: &str) -> Vec<u8> {
    const SIGNS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let of = |b: u8| SIGNS.iter().position(|sign| *sign == b).unwrap() as u32;
    let four = |four: &[u8]| {
        let own: Vec<_> = four.iter().filter(|b| **b != b'=').map(|b| of(*b)).collect();
        let all = own.iter().enumerate().fold(0, |n, (at, v)| n | v << (18 - 6 * at));
        all.to_be_bytes()[1..own.len()].to_vec()
    };
    text.as_bytes().chunks(4).flat_map(four).collect()
}

fn import(ask: &Value) -> Value {
    let limit = |key: &str| ask["limits"][key].as_u64().unwrap() as usize;
    let limits = if ask["limits"].is_null() {
        zip::LIMITS
    } else {
        zip::Limits { files: limit("maxEntries"), file_bytes: limit("maxFileBytes"), all_bytes: limit("maxTotalBytes") }
    };
    match zip::import(&unbase64(text(&ask["zip"])), Some(&index(&ask["base"])), limits) {
        Ok(read) => json!({
            "overlay": listed(&read.overlay),
            "changed": read.overlay.len(),
            "unchanged": read.unchanged,
            "root": read.root,
            "warnings": read.warnings,
            "infoVdf": read.info_vdf,
        }),
        Err(refused) => json!([refused.why, refused.message]),
    }
}

fn draft(of: &Value) -> Value {
    let draft = Draft {
        id: text(&of["id"]).into(),
        meta: meta(&of["meta"]),
        updated_at: of["updatedAt"].as_f64().unwrap(),
        overlay: files_of(&of["files"]),
        remote_id: of["remoteId"].as_str().map(str::to_owned),
    };
    let files: Value = draft
        .overlay
        .iter()
        .map(|(path, file)| match Kept::of(file) {
            Kept::Deleted => json!([&**path, null]),
            Kept::Text(text) => json!([&**path, text]),
            Kept::Bytes(bytes) => json!([&**path, bytes]),
        })
        .collect();
    let mut again = json!({ "id": draft.id, "meta": json(&draft.meta), "updatedAt": draft.updated_at, "files": files });
    if let Some(id) = &draft.remote_id {
        again["remoteId"] = json!(id);
    }
    json!({ "back": listed(&draft.overlay), "again": again })
}

fn diffed(old: &str, new: &str, around: usize) -> Value {
    let all = diff::lines_of(old, new);
    let (added, removed) = diff::count(&all);
    json!([all, { "added": added, "removed": removed }, diff::with_context(&all, around)])
}

fn screens(ask: &Value) -> Value {
    let (w, h) = (ask["size"][0].as_f64().unwrap(), ask["size"][1].as_f64().unwrap());
    let look = View {
        resolution: text(&ask["resolution"]).into(),
        custom: tf2_hud::layout::Screen { w, h },
        ..View::default()
    };
    let all = SCREENS.map(|screen| {
        json!({ "id": view::screen_id(screen), "label": view::screen_label(screen), "w": screen.0, "h": screen.1 })
    });
    json!([
        view::shape(w, h),
        view::clamp(w, h),
        (h != 0.0).then(|| view::in_units(w, h)),
        view::width_for(16.0 / 9.0, h),
        look.screen(),
        all,
        View::default(),
    ])
}

fn wanted(ask: &Value) -> Value {
    let manifest = json!({ "source": {}, "files": ask["files"] }).to_string();
    let mut base = Base::new(Index::read(&manifest).unwrap());
    let rounds = list(&ask["rounds"]).iter().map(|round| {
        let mut wants = base.wants(list(round).iter().map(text));
        wants.sort_by(|a, b| a.path.cmp(&b.path));
        for want in &wants {
            if want.bundled {
                base.failed(want);
            } else {
                base.came(&want.path, ["\u{feff}", &want.path].concat().into_bytes());
            }
        }
        let wants: Vec<_> = wants.iter().map(|want| (&want.path, want.sha1, want.bundled)).collect();
        let texts: Vec<_> =
            list(&ask["names"]).iter().map(|name| base.text(text(name)).map(|t| t.to_string())).collect();
        json!([wants, texts])
    });
    rounds.collect()
}

fn answer(ask: &Value) -> Value {
    let has = |key: &str| !ask[key].is_null();
    if has("paths") {
        let of = |raw: &Value| {
            let raw = text(raw);
            json!([
                paths::clean(raw),
                paths::ext(raw),
                paths::kind(raw),
                paths::most_bytes(raw),
                paths::is_allowed(raw),
                paths::is_packed(raw),
            ])
        };
        return list(&ask["paths"]).iter().map(of).collect();
    }
    if has("data") {
        let (raw, data) = (text(&ask["text"]), bytes(&ask["data"]));
        let doc = to_editor(raw);
        return json!([
            has_crlf(raw),
            doc,
            from_editor(&doc, true),
            place_in_editor(raw, ask["at"].as_u64().unwrap() as usize),
            Sha1::of(raw.as_bytes()),
            Sha1::of(&data),
            &*decode(&data),
        ]);
    }
    if has("edits") {
        let old = ask["file"].as_str().map_or_else(|| text(&ask["old"]).to_owned(), |file| base(file).unwrap());
        let mut lines: Vec<_> = old.split('\n').collect();
        for edit in list(&ask["edits"]) {
            let at = (edit["at"].as_f64().unwrap() * lines.len() as f64) as usize;
            let end = (at + edit["cut"].as_u64().unwrap() as usize).min(lines.len());
            lines.splice(at..end, list(&edit["add"]).iter().map(text));
        }
        return diffed(&old, &lines.join("\n"), ask["around"].as_u64().unwrap() as usize);
    }
    if has("long") {
        let of = |n: &Value, by: u64| {
            (0..n.as_u64().unwrap()).map(|i| ((i * i * by) % 23).to_string()).collect::<Vec<_>>().join("\n")
        };
        return diffed(&of(&ask["long"][0], 3), &of(&ask["long"][1], 5), 3);
    }
    if has("prefs") {
        let mut prefs = Prefs::read(text(&ask["prefs"]));
        prefs.picked(text(&ask["color"]));
        return serde_json::from_str(&prefs.write()).unwrap();
    }
    match () {
        () if has("steps") => history(ask),
        () if has("export") => export(ask),
        () if has("zip") => import(ask),
        () if has("draft") => draft(&ask["draft"]),
        () if has("root") => json!(zip::root_of(list(&ask["root"]).iter().map(text))),
        () if has("size") => screens(ask),
        () => wanted(ask),
    }
}

#[test]
fn a_project_is_what_the_typescript_makes_of_it() {
    compare("project", answer);
}

#[test]
fn the_bases_own_files_and_list() {
    let index = Index::read(&base("manifest.json").unwrap()).unwrap();
    let scheme = "resource/clientscheme.res";
    assert_eq!(index.sha1(scheme), Some(Sha1::of(base(scheme).unwrap().as_bytes())));
    assert!(index.len() > 4000);

    // A folder moves whole, and an edit that is taken back by hand is no change.
    let mut overlay = Overlay::default();
    overlay.rename(Some(&index), "resource/ui/econ/", "resource/ui/shop/", &|path| Some(File::text(path)));
    let after = overlay.paths(Some(&index));
    assert!(!after.iter().any(|path| path.starts_with("resource/ui/econ/")));
    assert!(after.iter().any(|path| path.starts_with("resource/ui/shop/")));
    let mut overlay = Overlay::default();
    overlay.write(Some(&index), scheme, File::text("x"));
    overlay.write(Some(&index), scheme, File::text(base(scheme).unwrap()));
    assert!(overlay.is_empty());

    assert!(Index::read("{}").is_none() && Index::read("[").is_none());
    let want =
        |path: &str| tf2_hud::project::base::Want { path: path.into(), sha1: index.sha1(scheme), bundled: false };
    assert_eq!(want("a b/é(1).res").url(false), "/tf2-hud/base/a%20b/%C3%A9(1).res");
    let hash = &index.sha1(scheme).unwrap().hex()[..12];
    assert_eq!(want("a.res").url(true), format!("/api/tf2-hud/base/a.res?v={hash}"));
}

/// Every file of the game's HUD goes into a zip and comes out as it was, and is not much larger there than need be.
#[test]
fn a_whole_hud_in_a_zip() {
    let index = Index::read(&base("manifest.json").unwrap()).unwrap();
    let texts = index.in_order().iter().filter(|path| path.ends_with(".res") || path.ends_with(".txt"));
    let files: Vec<_> = texts.filter_map(|path| Some((path, base(path)?))).collect();
    let packed = zip::zip("hud", files.iter().map(|(path, text)| (&***path, text.as_bytes())), 0);
    let whole: usize = files.iter().map(|(_, text)| text.len()).sum();
    println!("{} files, {whole} bytes, {} packed", files.len(), packed.len());
    assert!(packed.len() * 4 < whole);
    let read = Zip::read(&packed).unwrap();
    for ((path, text), entry) in files.iter().zip(&read.files) {
        assert_eq!(entry.name, format!("hud/{path}"));
        assert!(read.unpack(entry).unwrap() == text.as_bytes(), "{path}");
    }
    let into = zip::import(&packed, Some(&index), zip::LIMITS).unwrap();
    assert_eq!((into.root.as_str(), into.overlay.len()), ("hud", 0));
}

/// Zips that Rust made, for a look with `fflate`: `ZIPS=<folder> cargo test -p tf2-hud --test project`.
#[test]
fn zips_for_others() {
    let Ok(folder) = std::env::var("ZIPS") else { return };
    let index = Index::read(&base("manifest.json").unwrap()).unwrap();
    let folder = std::path::Path::new(&folder);
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/tf2-hud/base");
    let files: Vec<_> =
        index.in_order().iter().filter_map(|path| Some((path, std::fs::read(root.join(&**path)).ok()?))).collect();
    std::fs::write(folder.join("all.zip"), zip::zip("é", files.iter().map(|(p, b)| (&***p, &**b)), 1 << 21 | 1 << 16))
        .unwrap();
}

#[test]
fn a_file_that_did_not_come_is_asked_for_again() {
    let list = json!({ "source": {}, "files": [["a.res", 1, "abc"]] }).to_string();
    let mut base = Base::new(Index::read(&list).unwrap());
    let first = base.wants(["a.res", "b.res", "a.res"]);
    assert_eq!(first.iter().map(|want| want.path.as_str()).collect::<Vec<_>>(), ["a.res"]);
    assert!(base.wants(["a.res"]).is_empty(), "it is on its way");
    base.failed(&first[0]);
    assert_eq!(base.wants(["a.res"]).len(), 1);
}

/// A file that is in the zip three thousand times under one name, and one that unpacks to more than there may be.
#[test]
fn a_zip_that_means_harm() {
    let zeros = vec![0; 9_000_000];
    let zip = zip::zip("hud", [("resource/a.vtf", &*zeros)], 0);
    assert!(zip.len() < 100_000);
    assert_eq!(zip::import(&zip, None, zip::LIMITS).unwrap_err().why, zip::Why::TooLarge);
    let many = (0..3_000).map(|_| ("resource/a.res", &b"x"[..]));
    let read = zip::import(&zip::zip("hud", many, 0), None, zip::LIMITS).unwrap();
    assert_eq!(read.overlay.len(), 1);
}

/// An account refuses a file that is not what its name says, and with it the whole HUD.
#[test]
fn a_text_that_is_no_utf8_is_named_by_what_it_holds_now() {
    let (path, latin) = ("resource/a.res", &b"\"\xe9\""[..]);
    let zip = zip::zip("hud", [(path, latin)], 0);
    let read = zip::import(&zip, None, zip::LIMITS).unwrap();
    let file = read.overlay.file(path).unwrap();
    assert_eq!(file.bytes(), "\"\u{fffd}\"".as_bytes());
    let entry = &drafts::entries(&read.overlay)[0];
    assert_eq!((entry.sha1, entry.size), (Some(Sha1::of(file.bytes())), Some(5.0)));

    let own = Index::new(2.0, Source::default(), [(path, Entry { size: 3.0, sha1: Some(Sha1::of(latin)) })]);
    let read = zip::import(&zip, Some(&own), zip::LIMITS).unwrap();
    assert_eq!((read.unchanged, read.overlay.len()), (1, 0));
}
