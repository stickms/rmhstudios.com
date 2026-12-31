//! The sandbox's files, the prompt's answers and the calculator are the TypeScript ones (`files-trace.ts` says how `files.jsonl` is made;
//! `FILES=<path>` reads another).

use std::path::Path;

use dunesday::apps::AppMsg;
use dunesday::apps::calculator::{Calc, Fault, Key, Op, fmt, reduce};
use dunesday::apps::cmd::Msg as Cmd;
use dunesday::engine::apps::AppId;
use dunesday::engine::os::Params;
use dunesday::engine::state::STORAGE_KEY;
use dunesday::engine::vfs::{self, Ids, Kind, New, Vfs};
use dunesday::ui::Dunesday;
use dunesday::ui::msg::Msg;
use kit::Start;
use kit::headless::Stage;
use serde_json::Value;

fn name_of(files: &Vfs, id: &str) -> String {
    files.get(id).map_or_else(String::new, |n| match &n.parent {
        Some(parent) => format!("{}/{}", name_of(files, parent), n.name),
        None => n.name.clone(),
    })
}

fn find(files: &Vfs, path: &Value) -> String {
    let path = path.as_str().unwrap_or_default();
    files.keys().find(|id| name_of(files, id) == path).cloned().unwrap_or_else(|| "none".to_owned())
}

fn listed(files: &Vfs) -> Vec<String> {
    let mut all: Vec<String> = files
        .values()
        .map(|n| {
            let kind = match n.kind {
                Kind::Folder => "folder",
                Kind::File => "file",
                Kind::Shortcut => "shortcut",
            };
            [
                name_of(files, &n.id),
                kind.to_owned(),
                n.content.as_ref().map_or(-1, |c| c.encode_utf16().count() as i64).to_string(),
                n.target.clone().unwrap_or_default(),
                n.system.map_or_else(String::new, |s| s.to_string()),
                n.deleted_from.as_ref().map_or_else(String::new, |d| name_of(files, d)),
                n.made.clone().unwrap_or_default(),
            ]
            .join("|")
        })
        .collect();
    all.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    all
}

/// FNV-1a over UTF-8.
fn hash(text: &str) -> u32 {
    text.bytes().fold(0x811c_9dc5, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

fn said(result: Result<(), vfs::Error>) -> String {
    let code = |c| match c {
        vfs::Code::InvalidName => "invalid-name",
        vfs::Code::Exists => "exists",
        vfs::Code::NotFound => "not-found",
        vfs::Code::System => "system",
        vfs::Code::IntoSelf => "into-self",
        vfs::Code::Quota => "quota",
        vfs::Code::NotFolder => "not-folder",
    };
    result.map_or_else(|e| format!("{}: {}", code(e.code), e.message), |()| String::new())
}

fn files(acts: &[Value], seed: &Value) {
    let mut ids = Ids { now: 1.0, counter: 0, seed: 1 };
    let mut files = vfs::seed("Ada", &[("planner", "Dunesday Planner")], &mut ids);
    for (i, act) in acts.iter().enumerate() {
        let at = find(&files, &act["at"]);
        let name = act["name"].as_str().unwrap_or_default();
        let out = match act["do"].as_str().unwrap() {
            "create" => {
                let kind = match act["kind"].as_str().unwrap() {
                    "folder" => Kind::Folder,
                    "file" => Kind::File,
                    _ => Kind::Shortcut,
                };
                let new = New {
                    name: name.to_owned(),
                    kind,
                    content: (kind == Kind::File).then(|| "hello".to_owned()),
                    target: (kind == Kind::Shortcut).then(|| "app:run".to_owned()),
                };
                said(vfs::create(&mut files, &at, new, &mut ids).map(drop))
            }
            "rename" => said(vfs::rename(&mut files, &at, name, 2.0)),
            "write" => said(vfs::write(&mut files, &at, name.to_owned(), 2.0)),
            "move" => {
                let to = find(&files, &act["to"]);
                said(vfs::move_to(&mut files, &at, &to, 2.0))
            }
            "copy" => {
                let to = find(&files, &act["to"]);
                said(vfs::copy(&mut files, &at, &to, &mut ids).map(drop))
            }
            "recycle" => said(vfs::recycle(&mut files, &at)),
            "restore" => {
                vfs::restore(&mut files, &at);
                String::new()
            }
            "purge" => {
                vfs::purge(&mut files, &at);
                String::new()
            }
            "resolve" => vfs::resolve(&files, &at, name).map_or_else(|| "-".to_owned(), |id| name_of(&files, &id)),
            "list" => vfs::children(&files, &at).iter().map(|n| n.name.as_str()).collect::<Vec<_>>().join("/"),
            _ => vfs::path_of(&files, &at),
        };
        let what = format!("seed {seed}, act {i}: {} {} {:?}", act["do"], act["at"], name);
        assert_eq!(out, act["said"].as_str().unwrap(), "{what}");
        let tree = listed(&files);
        assert_eq!(u64::from(hash(&tree.join("\n"))), act["tree"].as_u64().unwrap(), "{what}: {tree:#?}");
    }
}

fn key(of: &Value) -> Key {
    match of["k"].as_str().unwrap() {
        "digit" => Key::Digit(of["d"].as_str().unwrap().parse().unwrap()),
        "op" => Key::Op(match of["op"].as_str().unwrap() {
            "+" => Op::Add,
            "-" => Op::Subtract,
            "*" => Op::Multiply,
            _ => Op::Divide,
        }),
        "dot" => Key::Dot,
        "eq" => Key::Eq,
        "sqrt" => Key::Sqrt,
        "inv" => Key::Inv,
        "neg" => Key::Neg,
        "pct" => Key::Pct,
        "back" => Key::Back,
        "ce" => Key::Ce,
        "c" => Key::C,
        "mc" => Key::Mc,
        "mr" => Key::Mr,
        "ms" => Key::Ms,
        "mplus" => Key::Mplus,
        _ => Key::Mminus,
    }
}

fn sums(keys: &[Value], seed: &Value) {
    let mut calc = Calc::default();
    for (i, step) in keys.iter().enumerate() {
        calc = reduce(calc, key(&step[0]));
        let mut line = calc.history.clone();
        line.extend(calc.expr.clone());
        let error = match calc.error {
            None => "",
            Some(Fault::Div0) => "div0",
            Some(Fault::Undefined) => "undefined",
            Some(Fault::Invalid) => "invalid",
            Some(Fault::Overflow) => "overflow",
        };
        let got = [calc.entry.clone(), line.join(" "), error.to_owned(), calc.memory.map(fmt).unwrap_or_default()];
        let want: Vec<&str> = (1..5).map(|i| step[i].as_str().unwrap()).collect();
        assert_eq!(got.to_vec(), want, "seed {seed}, key {i}: {}", step[0]);
    }
}

/// Dates and times, and the free space, are each side's own.
fn plain(line: &str) -> String {
    let dated = line.len() > 20
        && line.starts_with(|c: char| c.is_ascii_digit())
        && line.split_once('/').is_some_and(|(month, _)| month.len() <= 2);
    if dated {
        return format!("{:<20}{}", "D", &line[20..]);
    }
    if let Some((before, after)) = line.split_once("Dir(s) ")
        && let Some((_, rest)) = after.split_once(" bytes free")
    {
        return format!("{before}Dir(s) N bytes free{rest}");
    }
    // `2027-01-15` as the trace writes a day, for the month, day and year of a test's.
    let mut words: Vec<String> = line.split(' ').map(str::to_owned).collect();
    for word in &mut words {
        let parts: Vec<&str> = word.split('/').collect();
        if let [month, day, year] = parts[..]
            && year.len() == 4
            && year.bytes().all(|b| b.is_ascii_digit())
        {
            *word = format!("{year}-{month}-{day}");
        }
    }
    words.join(" ")
}

fn console(of: &Value, seed: &Value) {
    let start = Start::with(None, &[("session:dunesday:session", "in"), (STORAGE_KEY, of["raw"].as_str().unwrap())]);
    let mut stage: Stage<Dunesday> = Stage::new(start);
    let windows: Vec<u32> = stage.game.desk.os.windows.iter().map(|w| w.id).collect();
    windows.into_iter().for_each(|id| stage.send(Msg::Close(id)));
    stage.send(Msg::Open(AppId::Cmd, Params::new(), None));
    let id = stage.game.desk.os.active.unwrap();
    let lines = |html: &str| -> Vec<String> {
        html.split("<div class=\"ds-cmd-line\"")
            .skip(1)
            .map(|part| {
                let text = part.split_once('>').unwrap().1.split_once("</div>").unwrap().0;
                let text = kit::diff::unescape(text);
                if text == "\u{a0}" { String::new() } else { text }
            })
            .collect()
    };
    for (i, act) in of["acts"].as_array().unwrap().iter().enumerate() {
        let command = act[0].as_str().unwrap();
        // A window the last command opened takes no part.
        stage.send(Msg::Focus(id));
        stage.send(Msg::App(id, AppMsg::Cmd(Cmd::Key("ctrl+l".into()))));
        stage.send(Msg::App(id, AppMsg::Cmd(Cmd::Typed(command.into()))));
        stage.send(Msg::App(id, AppMsg::Cmd(Cmd::Key("enter".into()))));
        // The dialog of `shutdown` is a window of its own, with no lines.
        let got: Vec<String> = lines(&stage.html).iter().map(|l| plain(l)).collect();
        let want: Vec<String> = act[1].as_array().unwrap().iter().map(|l| l.as_str().unwrap().to_owned()).collect();
        assert_eq!(got, want, "seed {seed}, command {i}: {command}");
    }
}

#[test]
fn files_and_sums_are_the_typescripts() {
    let file = std::env::var("FILES")
        .map(Into::into)
        .unwrap_or_else(|_| Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/files.jsonl"));
    let text = std::fs::read_to_string(&file).unwrap();
    for line in text.lines() {
        let game: Value = serde_json::from_str(line).unwrap();
        let seed = &game["seed"];
        files(game["files"].as_array().unwrap(), seed);
        console(&game["console"], seed);
        sums(game["keys"].as_array().unwrap(), seed);
        for pair in game["numbers"].as_array().unwrap() {
            let n = pair[0].as_f64().unwrap();
            assert_eq!(fmt(n), pair[1].as_str().unwrap(), "fmt({n:e})");
        }
    }
}
