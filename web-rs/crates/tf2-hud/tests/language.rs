//! The game's words (`compare/language.ts`).

mod common;

use std::collections::HashMap;
use std::rc::Rc;

use common::compare;
use serde_json::{Value, json};
use tf2_hud::js::Named;
use tf2_hud::language::{self, Tokens, Words};
use tf2_hud::scene::label_text;

fn bytes(hex: &str) -> Vec<u8> {
    hex.as_bytes().chunks(2).map(|two| u8::from_str_radix(std::str::from_utf8(two).unwrap(), 16).unwrap()).collect()
}

fn answer(ask: &Value) -> Value {
    let text = |key: &str| ask[key].as_str().unwrap();
    let files: HashMap<_, _> = ask["files"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(path, hex)| (path.clone(), Rc::new(Words::read(&bytes(hex.as_str().unwrap())))))
        .collect();
    let paths: Vec<_> = ask["paths"].as_array().unwrap().iter().map(|path| path.as_str().unwrap()).collect();
    let fallback: Tokens = ["a", "only"].map(|key| (key.to_owned(), "fallback".to_owned())).into();
    let game = |path: &str| files.get(path).cloned();
    let hud = |path: &str| files.get(&["hud:", path].concat()).cloned();
    let language = text("language");
    let tokens = language::tokens(language, game, hud, paths.iter().copied(), fallback);
    let vars: Named<String> = [("health".to_owned(), "7".to_owned())].into_iter().collect();
    let said = ["TF_Foo", "#tf_foo", "Attack", "É_x", "GameUI_Ok", "A"]
        .map(|token| label_text(&["#", token].concat(), &vars, Some(&tokens)));
    // The game's own file alone, over that in English.
    let own = |path: &str| game(path).filter(|_| path.starts_with("resource/tf_"));
    let plain = language::tokens(language, own, |_| None, [], Tokens::new());
    let locale = text("locale");
    json!({
        "texts": files.iter().map(|(path, words)| (path, &words.language)).collect::<HashMap<_, _>>(),
        "tokens": tokens,
        "said": said,
        "plain": plain,
        "paths": language::hud_files(paths.iter().copied(), language),
        "site": [
            json!(language::of_site(locale)),
            json!(language::for_site(locale, |path| path != "resource/tf_french.txt")),
        ],
    })
}

#[test]
fn words_are_the_typescripts() {
    compare("language", answer);
}

#[test]
fn every_language_has_a_file() {
    assert!(language::LANGUAGES.iter().any(|one| one.id.0 == language::ENGLISH));
    assert_eq!(language::language_file("latam"), "resource/tf_latam.txt");
}
