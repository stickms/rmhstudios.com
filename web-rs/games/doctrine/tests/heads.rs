//! Each address's title and description in `page.json` are its route file's.

use std::path::Path;

#[test]
fn every_head_is_its_route_files() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let read = |path: &Path| std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{path:?}: {error}"));
    // Without the line breaks a formatter puts between the arguments.
    let flat = |text: String| text.split_whitespace().collect::<Vec<_>>().join(" ").replace("\\'", "'");
    let heads = flat(read(&here.join("page.json")));
    let routes = here.join("../../../app/routes/strategies");
    let files = [
        "incidents",
        "sahur",
        "puzzles/index",
        "puzzles/archive",
        "puzzles/leaderboard",
        "puzzles/$mode",
        "profile/index",
        "profile/reputation",
        "profile/settings",
        "profile/xp",
        "safehouse/index",
        "safehouse/drops",
        "safehouse/recruit",
    ];
    let mut seen = 0;
    for file in files {
        let route = flat(read(&routes.join([file, ".tsx"].concat())));
        let head = route.split("head: () =>").nth(1).and_then(|rest| rest.split("component:").next());
        // The words of the head: what stands in quotes and is more than a path.
        let words = head.into_iter().flat_map(|head| {
            head.split(['\'', '"']).map(str::trim).filter(|word| word.contains(' ') && !word.contains([':', '(']))
        });
        for word in words.filter(|word| word.chars().next().is_some_and(char::is_uppercase)) {
            assert!(heads.contains(word), "{file}: page.json does not say {word:?}");
            seen += 1;
        }
    }
    assert!(seen > 20, "only {seen} words were compared");
}
