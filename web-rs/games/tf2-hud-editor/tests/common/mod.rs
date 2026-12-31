//! The editor with the game's own HUD in it, as a browser would give it.
#![allow(dead_code)]

use std::path::Path;

use kit::cx::User;
use kit::headless::Stage;
use kit::{Live, Start};
use serde_json::{Value, json};
use tf2_hud::project::Index;
use tf2_hud_editor::{Editor, Msg, io};

pub const HEALTH: &str = "resource/ui/hudplayerhealth.res";

/// A file of the base.
pub fn base(path: &str) -> Option<Vec<u8>> {
    std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/tf2-hud/base").join(path)).ok()
}

/// The browser says something.
pub fn device(stage: &mut Stage<Editor>, name: &str, data: Value) {
    stage.device(Live::Event(name.into(), data.to_string()));
}

/// Takes the commands of that name out of those that were given.
pub fn commands(stage: &mut Stage<Editor>, name: &str) -> Vec<Value> {
    let (these, rest) = std::mem::take(&mut stage.commands).into_iter().partition(|(had, _)| had == name);
    stage.commands = rest;
    let these: Vec<(String, String)> = these;
    these.iter().map(|(_, data)| serde_json::from_str(data).unwrap()).collect()
}

/// Brings every file of the base that is asked for, until no more is.
pub fn bring(stage: &mut Stage<Editor>) {
    loop {
        let wanted = commands(stage, "base");
        if wanted.is_empty() {
            return;
        }
        for one in wanted {
            let path = one[0].as_str().unwrap();
            if let Some(bytes) = base(path) {
                io::put(path, bytes);
            }
            device(stage, "base", json!(path));
        }
    }
}

/// An editor on a wide screen, with the base's list and the first page's files.
pub fn editor(user: Option<User>, path: &str) -> Stage<Editor> {
    let mut stage = Stage::new(Start::with(user, &[]).at(path));
    device(&mut stage, "media", json!(true));
    io::INDEX.set(Index::read(&String::from_utf8(base("manifest.json").unwrap()).unwrap()));
    device(&mut stage, "index", json!(null));
    bring(&mut stage);
    stage
}

pub fn member() -> Option<User> {
    Some(User { id: "u1".into(), name: Some("Ada".into()), ..User::default() })
}

/// Sets a value of a file, as an author would.
pub fn edit(stage: &mut Stage<Editor>, path: &str, from: &str, to: &str) {
    let text = stage.game.core.text(path).unwrap().replacen(from, to, 1);
    let mut cx = kit::Cx::new(stage.now, 1_800_000_000_000.0 + stage.now, 1);
    stage.game.core.write(&mut cx, path, &text, None);
    stage.send(Msg::Close);
}
