//! War paints against the TypeScript and the compositor it draws with (`compare/warpaint.ts`).

mod common;

use common::{compare, read};
use kit::js::mulberry32;
use serde_json::{Value, json};
use tf2_loadout::warpaint::{KitScript, Node, Texture, compose, kit_texture_url, kit_url};

fn answer(ask: &Value) -> Value {
    let tree: Node = read(&ask["tree"]);
    let number = |of: &Value, name: &str| of[name].as_i64().unwrap();
    let textures: Vec<(&str, Texture)> = ask["textures"]
        .as_array()
        .unwrap()
        .iter()
        .map(|of| {
            let (w, h) = (number(of, "w") as usize, number(of, "h") as usize);
            let mut seed = number(of, "seed") as i32;
            let bytes: Vec<u8> = (0..w * h * 4).map(|_| (mulberry32(&mut seed) * 256.0) as u8).collect();
            (of["path"].as_str().unwrap(), Texture::new(w, h, &bytes).unwrap())
        })
        .collect();
    let find = |path: &str| textures.iter().find(|(had, _)| *had == path).map(|(_, texture)| texture);
    let (seed, wear) = (number(ask, "seed") as i32, number(ask, "wear") as i32);
    json!({
        "pixels": compose(&tree, number(ask, "size") as usize, seed, wear, &find),
        "reads": tree.textures(),
        "urls": textures.iter().map(|(path, _)| [kit_url(path), kit_texture_url(path)]).collect::<Vec<_>>(),
    })
}

#[test]
fn as_the_typescript() {
    compare("warpaint", answer);
}

#[test]
fn a_script_that_is_broken_is_no_script() {
    let read = |text: &str| kit::json::read::<KitScript>(text);
    let whole = read(r#"{"v":1,"w":[["t","a",0,{}],null,["m"],["t","b","c",{}]]}"#).unwrap();
    assert!(whole.tree(0) == whole.tree(1) && whole.tree(1).is_some());
    assert!(whole.tree(2).is_none() && whole.tree(5).is_none());
    for broken in [r#"["x"]"#, "[]", r#"["t"]"#, r#"["t","a"]"#, r#"["m",3]"#, "3"] {
        assert_eq!(read(&["{\"w\":[", broken, "]}"].concat()), None, "{broken}");
    }
    let deep = ["{\"w\":[", &"[\"m\",".repeat(100_000), "[\"m\"]", &"]".repeat(100_000), "]}"].concat();
    assert_eq!(read(&deep), None);
}

#[test]
fn a_picture_has_all_its_pixels() {
    assert!(Texture::new(2, 1, &[0; 8]).is_some());
    let wrong = [Texture::new(2, 2, &[0; 8]), Texture::new(2, 1, &[0; 9]), Texture::new(0, 0, &[])];
    assert!(wrong.iter().all(Option::is_none) && Texture::missing("a_ao").is_some() && Texture::missing("a").is_none());
}
