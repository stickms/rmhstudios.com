//! Each icon as a constant of its own, so that a page has only those it draws.

fn main() {
    println!("cargo::rerun-if-changed=data/icons.json");
    let text = std::fs::read_to_string("data/icons.json").unwrap_or_else(|error| panic!("data/icons.json: {error}"));
    let icons: std::collections::BTreeMap<String, String> =
        serde_json::from_str(&text).unwrap_or_else(|error| panic!("data/icons.json: {error}"));
    let rust: String =
        icons.iter().map(|(name, shape)| format!("pub const {name}: Icon = Icon({shape:?});\n")).collect();
    let out = std::path::Path::new(&std::env::var("OUT_DIR").unwrap_or_default()).join("icons.rs");
    std::fs::write(&out, rust).unwrap_or_else(|error| panic!("{}: {error}", out.display()));
}
