//! Games the TypeScript handler played, played again, and its sanitizer's answers to hostile pages
//! (`traces/wiki_race.ts`).

use std::path::Path;

use rmhbox_server::games::wiki_race::sanitize;

#[test]
fn says_what_the_typescript_says() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../data/rmhbox");
    let (steps, said) = rmhbox_server::replay::replay(include_str!("traces/wiki_race.jsonl"), &data);
    println!("wiki-race: {steps} steps, {said} messages equal");
}

#[derive(serde::Deserialize)]
struct Page {
    html: String,
    clean: String,
    links: Vec<String>,
}

#[test]
fn cleans_as_the_typescript_cleans() {
    let mut pages = 0;
    let mut differing = Vec::new();
    for line in include_str!("traces/wiki_race_sanitize.jsonl").lines() {
        let page: Page = serde_json::from_str(line).unwrap();
        let tree = sanitize::parse(&page.html);
        let clean = sanitize::sanitize(&tree).unwrap();
        let mut links: Vec<String> = sanitize::links(&tree).into_iter().collect();
        links.sort_by_key(|l| l.encode_utf16().collect::<Vec<_>>());
        if clean != page.clean || links != page.links {
            differing
                .push(format!("{:?}\n  ts   {:?} {:?}\n  rust {clean:?} {links:?}", page.html, page.clean, page.links));
        }
        pages += 1;
    }
    println!("sanitizer: {pages} pages, {} differ", differing.len());
    assert!(differing.is_empty(), "{}", differing[..differing.len().min(8)].join("\n"));
}

#[test]
fn a_hostile_page_neither_runs_nor_breaks_the_server() {
    let deep = "<div>".repeat(100_000);
    assert_eq!(sanitize::clean(&deep), None);
    for html in ["<script>alert(1)</script>", "<img src=x onerror=alert(1)>", "<a href=javascript:alert(1)>x</a>"] {
        let clean = sanitize::clean(html).unwrap();
        assert!(!clean.contains("onerror") && !clean.contains("javascript:") && !clean.contains("<script"), "{clean}");
    }
}
