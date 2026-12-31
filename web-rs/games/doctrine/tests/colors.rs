//! The sheet's doctrine colours are the site's.

use std::path::Path;

#[test]
fn every_colour_is_the_sites() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let read = |path: &str| std::fs::read_to_string(here.join(path)).unwrap_or_else(|error| panic!("{path}: {error}"));
    let sheet = read("game.css");
    let site = [read("../../../app/globals/base-interaction.css"), read("../../../app/globals/page-motion.css")];
    let mut seen = 0;
    for file in &site {
        for line in file.lines().map(str::trim).filter(|line| line.starts_with("--doctrine-")) {
            // Without what is said beside it.
            let line = line.split("/*").next().unwrap_or(line).trim();
            assert!(sheet.contains(line), "game.css does not say {line}");
            seen += 1;
        }
    }
    assert!(seen > 20, "only {seen} colours were compared");
}
