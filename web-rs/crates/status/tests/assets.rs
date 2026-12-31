//! While go-services stands, the files in `assets/` are its own text.

use std::path::Path;

fn go(file: &str) -> Option<String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../go-services/internal/status");
    dir.exists().then(|| std::fs::read_to_string(dir.join(file)).unwrap())
}

#[test]
fn the_scripts_and_the_font_are_go_services() {
    let Some(page) = go("assets/page.js") else { return };
    assert_eq!(page, site_status::assets::PAGE_JS_SOURCE);
    assert_eq!(go("assets/field.js").unwrap(), site_status::assets::FIELD_JS);
    let font =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../go-services/internal/status/assets/rcb-latin.woff2");
    assert_eq!(std::fs::read(font).unwrap(), site_status::assets::FONT);
}

#[test]
fn the_styles_and_snippets_are_go_services() {
    use site_status::assets::*;
    let Some(style) = go("style.go") else { return };
    for part in [STYLE_CORE, STYLE_HOME, STYLE_STATION, STYLE_PAGES, STYLE_PREFS] {
        assert!(style.contains(&format!("`{part}`")));
    }
    let pages = go("pages.go").unwrap();
    assert!(pages.contains(&format!("`{EMBED_CSS}`")) && pages.contains(&format!("`{EMBED_JS}`")));
    assert!(go("script.go").unwrap().contains(&format!("`{BOOT_JS}`")));
}
