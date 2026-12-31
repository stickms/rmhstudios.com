//! Textures, materials, fonts and colours, and what the assistant is told (`compare/looks.ts`).

mod common;

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;

use common::{base, compare, json};
use serde_json::{Value, json};
use tf2_hud::assets::distance_field::Field;
use tf2_hud::assets::fonts::{self, FontFile, Fonts};
use tf2_hud::assets::vmt::{Look, Material};
use tf2_hud::assets::{File, Found, picture, ttf, vtf};
use tf2_hud::color::Hsv;
use tf2_hud::cond::PC;
use tf2_hud::kv::Doc;
use tf2_hud::project::Sha1;
use tf2_hud::props::{Props, Reading};
use tf2_hud::scheme::{FontFile as Given, Rgba, Scheme};
use tf2_hud::{ai, color_vars, completions};

const SCHEME: &str = "resource/clientscheme.res";

/// A file under `public`.
fn bytes(path: &str) -> Option<Vec<u8>> {
    std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public").join(path)).ok()
}
fn hash(data: &[u8]) -> u32 {
    data.iter().fold(0x811c_9dc5, |h, b| (h ^ u32::from(*b)).wrapping_mul(0x0100_0193))
}
fn near(n: f64) -> f64 {
    (n * 1e6 + 0.5).floor() / 1e6
}
fn text(value: &Value) -> &str {
    value.as_str().unwrap()
}
fn list(value: &Value) -> &[Value] {
    value.as_array().unwrap()
}

/// `harm` of the comparison.
fn harmed(ask: &Value, path: &str) -> Vec<u8> {
    let mut out = bytes(path).unwrap();
    if let Some(cut) = ask["cut"].as_u64() {
        out.truncate(cut as usize);
    }
    for put in list(&ask["put"]) {
        if let Some(to) = out.get_mut(put[0].as_u64().unwrap() as usize) {
            *to = put[1].as_u64().unwrap() as u8;
        }
    }
    out
}

fn decoded(bytes: &[u8], ask: &Value) -> Value {
    json(vtf::decode(bytes, ask["frame"].as_u64().unwrap() as u32).map(|vtf| {
        let size = [vtf.pixels.width, vtf.pixels.height];
        json!({ "size": size, "frames": [vtf.frames, vtf.frame], "hash": hash(&vtf.pixels.data) })
    }))
}

fn material(text: &str) -> Value {
    let Some(had) = Material::read(text) else { return Value::Null };
    let params: HashMap<_, _> = had.params.0.iter().cloned().collect();
    let (info, field) = (Look::of(&had.params), Field::of(&had.params));
    json!({ "shader": had.shader, "params": params, "include": had.include, "info": info, "field": field })
}

/// As a page does it: reads what is asked for until there is an answer.
fn resolved(path: &str, files: &Value) -> Value {
    let read: RefCell<HashMap<String, Option<&'static [u8]>>> = RefCell::default();
    for _ in 0..40 {
        let found = picture(path, &|path| match read.borrow().get(path) {
            Some(Some(bytes)) => File::Here(bytes),
            Some(None) => File::Absent,
            None => File::Unread,
        });
        match found {
            Found::Read(path) => {
                let own = files[&path].as_str().map(|text| text.as_bytes().to_vec());
                let had = own.or_else(|| bytes(&format!("tf2-hud/base/{path}")));
                let new = read.borrow_mut().insert(path, had.map(|had| &*had.leak()));
                assert!(new.is_none(), "asked twice");
            }
            Found::Missing => return Value::Null,
            Found::Drawn(d) => {
                let bitmap =
                    json!({ "width": d.pixels.width, "height": d.pixels.height, "hash": hash(&d.pixels.data) });
                return json!({ "bitmap": bitmap, "width": d.width, "height": d.height, "additive": d.additive,
                    "alpha": d.alpha });
            }
            Found::Encoded { path, png } => {
                let had = read.borrow()[&path].unwrap();
                if !had.starts_with(b"good") {
                    read.borrow_mut().insert(path, None);
                    continue;
                }
                let (width, kind) = (had.len(), if png { "image/png" } else { "image/jpeg" });
                let bitmap = json!({ "width": width, "height": 1, "type": kind });
                return json!({ "bitmap": bitmap, "width": width, "height": 1, "additive": false, "alpha": 1 });
            }
        }
    }
    panic!("no end of files")
}

fn hues(ask: &Value) -> Value {
    let four = |key: &str| {
        let all: Vec<f64> = list(&ask[key]).iter().map(|n| n.as_f64().unwrap()).collect();
        Rgba { r: all[0], g: all[1], b: all[2], a: all[3] }
    };
    let (a, b) = (four("a"), four("b"));
    let [h, s, v] = [0, 1, 2].map(|i| ask["hsv"][i].as_f64().unwrap());
    let hsv = a.hsv();
    json!({
        "typed": Rgba::typed(text(&ask["hues"])),
        "hsv": { "h": hsv.h, "s": hsv.s, "v": hsv.v },
        "rgb": Rgba::from_hsv(Hsv { h, s, v }, a.a),
        "hex": [a.hex(false), a.hex(true)],
        "literal": a.literal(),
        "over": a.over(b),
        "contrast": near(a.contrast(b)),
    })
}

fn panels(ask: &Value, scheme: &Scheme) -> Value {
    let file = text(&ask["panels"]);
    let block = ask["block"].as_array().map(|block| (text(&block[0]), block[1].as_u64().unwrap() as usize));
    let mut all = Vec::new();
    let mut see = |name: &str, control: &str, key_path: &[String], props: &Props| {
        let about = ai::About { name, control, file, key_path, props, block };
        all.push(json!([color_vars::slots(props, scheme), ai::panel_context(&about, scheme)]));
    };
    if let Some(strange) = ask["strange"].as_str() {
        let props = Props::from_pairs(["labeltext", "font", "xpos", "fgcolor", "x_colour"].map(|key| (key, strange)));
        see(strange, strange, &[strange.to_owned(), "b".to_owned()], &props);
    } else {
        let doc = Doc::read(base(file).unwrap());
        let mut nodes = Vec::new();
        doc.top().walk(
            &mut |node, _| {
                nodes.push(node);
                true
            },
            0,
        );
        for node in nodes.into_iter().filter(|node| node.is_block()).take(40) {
            let path: Vec<_> = node.path().into_iter().map(str::to_owned).collect();
            see(node.key(), "Label", &path, &Props::of(node, Reading { env: PC, minmode: false }));
        }
    }
    let [value, target, message] = ["value", "target", "message"].map(|key| text(&ask[key]));
    let files = [file, "resource/ui/hudplayerhealth.res"].map(|path| base(path).unwrap());
    let line = ask["line"].as_u64().map(|line| line as usize);
    json!({
        "all": all,
        "described": color_vars::describe(scheme, "fgcolor", value),
        "cycle": [color_vars::would_cycle(scheme, target, value), color_vars::would_cycle(scheme, value, target)],
        "usage": color_vars::usage(value, base(SCHEME).as_deref(), files.iter().map(String::as_str)),
        "problem": ai::problem_context(file, value, message, line),
        "scheme": ai::scheme_context(message),
    })
}

fn changes(ask: &Value) -> Value {
    let (changes, malformed) = ai::read_changes(text(&ask["changes"]));
    let done = ai::apply(&|file| ask["files"][file].as_str(), &changes);
    let files: HashMap<_, _> = done.files.into_iter().collect();
    json!({
        "parsed": { "changes": changes, "malformed": malformed },
        "done": { "files": files, "applied": done.applied, "rejected": done.rejected },
    })
}

fn excerpt(ask: &Value) -> Value {
    let path = text(&ask["excerpt"]);
    let had = base(path).unwrap_or_else(|| text(&ask["part"]).repeat(ask["times"].as_u64().unwrap() as usize));
    let paths: Vec<_> = list(&ask["paths"]).iter().map(text).collect();
    json!({
        "text": ai::excerpt(path, &had),
        "offered": ai::offered(paths.iter().copied()),
        "chosen": ai::read_selection(text(&ask["chosen"]), &|path| paths.contains(&path)),
    })
}

/// A family's number is not compared.
fn nameless(css: &str) -> String {
    let Some(at) = css.find("tf2hud-") else { return css.to_owned() };
    let end = at + css[at..].find('"').unwrap();
    let name = css[..end].trim_end_matches(|c: char| c.is_ascii_digit());
    [name, &css[end..]].concat()
}

fn font_rounds(ask: &Value) -> Value {
    let mut fonts = Fonts::default();
    let (px, weight) = (ask["px"].as_f64().unwrap(), ask["weight"].as_f64().unwrap());
    let names: Vec<_> = list(&ask["names"]).iter().map(text).collect();
    let mut rounds = Vec::new();
    for (i, round) in list(&ask["fonts"]).iter().enumerate() {
        let had: Vec<_> =
            list(&round["files"]).iter().map(|file| (text(&file[0]), bytes(text(&file[1])).unwrap())).collect();
        let files: Vec<_> = had.iter().map(|(path, bytes)| FontFile { path, bytes, sha1: Sha1::of(bytes) }).collect();
        let given = list(&round["given"]).iter();
        let given = given.map(|given| Given {
            file: text(&given["file"]).to_owned(),
            name: given["name"].as_str().map(str::to_owned),
        });
        let scheme = Scheme { custom_font_files: given.collect(), ..Scheme::default() };
        let (load, gone) = fonts.sync(&files, &scheme);
        for load in &load {
            let family = fonts.new_family(&load.name);
            fonts.put(&load.name, family, &files[load.file]);
        }
        let all = names.iter().map(|name| {
            let css = nameless(&fonts.css(name, px, weight, i == 1));
            let status = fonts.status(name, |name| name.len() % 2 == 0);
            json!([nameless(&fonts.family(name)), css, fonts.em(name, px), fonts.baseline(name, px), status])
        });
        let all: Vec<_> = all.collect();
        rounds.push(json!({ "changed": gone || !load.is_empty(), "custom": fonts.custom_names(), "all": all }));
    }
    let groups = [fonts::bundled().collect::<Vec<_>>(), fonts::system_names().collect()];
    json!({ "rounds": rounds, "groups": groups })
}

#[test]
fn a_hud_looks_as_the_typescript_says() {
    let scheme = Scheme::read(&base(SCHEME).unwrap(), PC);
    compare("looks", |ask| {
        let of = |key: &str| ask[key].as_str();
        if let Some(path) = of("vtf") {
            decoded(&harmed(ask, path), ask)
        } else if let Some(hex) = of("bytes") {
            let byte = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).unwrap();
            decoded(&(0..hex.len()).step_by(2).map(byte).collect::<Vec<_>>(), ask)
        } else if let Some(text) = of("vmt").map(|path| base(path).unwrap()).or(of("vmtText").map(str::to_owned)) {
            material(&text)
        } else if let Some(path) = of("picture") {
            resolved(path, &ask["files"])
        } else if let Some(path) = of("font") {
            let file = harmed(ask, path);
            json!({ "names": ttf::names(&file), "cell": ttf::cell(&file) })
        } else if ask["fonts"].is_array() {
            font_rounds(ask)
        } else if of("hues").is_some() {
            hues(ask)
        } else if of("panels").is_some() {
            panels(ask, &scheme)
        } else if of("changes").is_some() {
            changes(ask)
        } else if of("excerpt").is_some() {
            excerpt(ask)
        } else {
            let key = of("key").unwrap();
            let other = Scheme::read(&base(of("scheme").unwrap()).unwrap_or_default(), PC);
            json!({
                "values": completions::values(key, &other),
                "color": color_vars::is_color(key),
                "suggested": (["image", "panel", key].map(color_vars::suggested)),
            })
        }
    });
}

#[test]
fn only_other_materials_are_a_change_of_pictures() {
    use tf2_hud::assets::materials_changed;
    use tf2_hud::project::{File as Own, Overlay};
    let with = |files: &[(&str, Option<&str>)]| {
        let mut out = Overlay::default();
        for (path, text) in files {
            out.set(path, text.map(Own::text));
        }
        out
    };
    let a = with(&[("materials/a.vmt", Some("a")), ("resource/b.res", Some("b"))]);
    let b = with(&[("resource/b.res", Some("c")), ("materials/a.vmt", Some("a"))]);
    assert!(!materials_changed(&a, &a.clone()) && !materials_changed(&a, &b));
    for other in [&[("materials/a.vmt", Some("b"))][..], &[("materials/a.vmt", None)], &[]] {
        assert!(materials_changed(&a, &with(other)) && materials_changed(&with(other), &a));
    }
}

#[test]
fn a_picture_that_cannot_be_read_makes_room_for_another() {
    let files = |broken: bool| {
        move |path: &str| match path {
            "materials/A.png" if !broken => File::Here(&b"png"[..]),
            "materials/a.jpg" => File::Here(b"jpg"),
            _ => File::Absent,
        }
    };
    let found = |path: &str, png| Found::Encoded { path: path.to_owned(), png };
    assert_eq!(picture("materials/A", &files(false)), found("materials/A.png", true));
    assert_eq!(picture("materials/A", &files(true)), found("materials/a.jpg", false));
    assert_eq!(picture("materials/A", &|_| File::Unread), Found::Read("materials/A.vmt".into()));
}
