//! The research-archive recorder inside a running server: a member's order moves the top of book and the
//! next 50 ms book batch records it; depth rows come every second; a graceful stop finishes the segments.

mod common;

use std::io::Read;

use common::{call, fresh_db, order, SECRET};
use rmx_server::{App, Config};

fn rows(dir: &std::path::Path, dataset: &str) -> Vec<String> {
    let mut files: Vec<_> = walk(&dir.join(dataset));
    files.sort();
    let mut out = Vec::new();
    for f in files {
        assert!(
            f.to_string_lossy().ends_with(".csv.gz"),
            "unfinished segment {}",
            f.display()
        );
        let mut s = String::new();
        flate2::read::MultiGzDecoder::new(std::fs::File::open(&f).unwrap())
            .read_to_string(&mut s)
            .unwrap();
        out.extend(s.lines().map(String::from));
    }
    out
}

fn walk(d: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut v = Vec::new();
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        if e.path().is_dir() {
            v.extend(walk(&e.path()));
        } else {
            v.push(e.path());
        }
    }
    v
}

#[tokio::test]
async fn records_bbo_and_depth_segments() {
    let Some(url) = fresh_db().await else { return };
    let dir = std::env::temp_dir().join(format!("rmx-archive-it-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let app = App::start(Config {
        database_url: url,
        secret: SECRET.into(),
        season_seed: Some(7),
        ticking: false,
        ws: Default::default(),
        archive_dir: Some(dir.clone()),
    })
    .await
    .expect("start");
    call(&app, "GET", "/v1/account", Some("alice"), None).await;
    let (s, v) = call(
        &app,
        "POST",
        "/v1/orders",
        Some("alice"),
        Some(order("PEAR", "buy", "limit", "3", Some("1.00"))),
    )
    .await;
    assert!(s.is_success(), "{v}");
    let pear = rmx_core::symbol_id("PEAR").unwrap();
    let top = app
        .state
        .actor
        .call(move |c| rmx_core::Venue::top(c.ex.engine(), pear))
        .await
        .unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(1_200)).await;
    let (_, health) = call(&app, "GET", "/health", None, None).await;
    assert_eq!(health["archiveDropped"], 0);
    app.stop(true).await;

    let bbo = rows(&dir, "bbo");
    let last_pear = bbo
        .iter()
        .rev()
        .find(|r| r.split(',').nth(1) == Some("PEAR"))
        .expect("a PEAR bbo row");
    let f: Vec<&str> = last_pear.split(',').collect();
    let (bid, ask) = top;
    assert_eq!(
        f[2],
        bid.map_or(String::new(), |b| rmx_server::fmt::cents(b.0))
    );
    assert_eq!(
        f[4],
        ask.map_or(String::new(), |a| rmx_server::fmt::cents(a.0))
    );
    let depth = rows(&dir, "depth");
    assert!(
        depth.len() >= rmx_core::INSTRUMENTS.len(),
        "{} depth rows",
        depth.len()
    );
    assert!(depth.iter().all(|r| r.split(',').count() == 42));
    std::fs::remove_dir_all(&dir).unwrap();
}
