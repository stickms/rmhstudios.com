use super::*;

fn shares(env: fn(&str) -> Option<String>) -> Shares {
    Shares { on: On::read(None, None), data: None, build: None, env, store: Store::default() }
}

#[tokio::test]
async fn well_known_is_what_the_environment_says_or_nodes() {
    let none = shares(|_| None);
    for path in ["/.well-known/assetlinks.json", "/.well-known/apple-app-site-association", "/.well-known/other"] {
        assert!(none.answer(path, &HeaderMap::new()).await.is_none(), "{path}");
    }
    let set = shares(|name| {
        Some(match name {
            "IOS_APP_ID" => " TEAM.app ".to_owned(),
            "ANDROID_PACKAGE_NAME" => "com.rmh".to_owned(),
            _ => " AA:BB , ,CC ".to_owned(),
        })
    });
    let apple = set.answer("/.well-known/apple-app-site-association", &HeaderMap::new()).await.unwrap();
    assert_eq!(
        apple.body(),
        r#"{"applinks":{"apps":[],"details":[{"appID":"TEAM.app","paths":["/u/*","/blog/*","/news/*"]}]}}"#
    );
    let android = set.answer("/.well-known/assetlinks.json", &HeaderMap::new()).await.unwrap();
    assert!(android.body().ends_with(br#""sha256_cert_fingerprints":["AA:BB","CC"]}}]"#));
}

#[test]
fn a_switch_leaves_it_to_node() {
    let off = On::read(Some("0"), None);
    assert!(!off.well_known && !off.rss && !off.sitemap);
    let some = On::read(None, Some("rss, sitemap"));
    assert!(some.well_known && !some.rss && !some.sitemap);
}

#[test]
fn an_election_window_promotes_the_hub() {
    let build = Build {
        pages: vec!["quiet".into()],
        elections: Elections { windows: vec![(10, 20)], open: vec![(0, "loud".into())] },
        games: HashMap::new(),
    };
    assert_eq!(build.clone().pages_at(At(20)), ["quiet"]);
    assert_eq!(build.pages_at(At(10)), ["loud"]);
}

#[test]
fn a_sitemap_is_sent_as_it_was_asked_for() {
    let mut gzip = GzEncoder::new(Vec::new(), Compression::new(6));
    gzip.write_all(b"<urlset/>").unwrap();
    let kept = Kept { body: gzip.finish().unwrap().into(), tag: "abc".into() };
    let mut reader = HeaderMap::new();
    let plain = chunk_answer(&kept, &reader).unwrap();
    assert_eq!(
        (plain.body().as_ref(), &plain.headers()[header::ETAG]),
        (&b"<urlset/>"[..], &"\"abc-id\"".parse().unwrap())
    );
    reader.insert(header::ACCEPT_ENCODING, "br, gzip".parse().unwrap());
    let zipped = chunk_answer(&kept, &reader).unwrap();
    assert_eq!((zipped.body(), &zipped.headers()[header::CONTENT_ENCODING]), (&kept.body, &"gzip".parse().unwrap()));
    reader.insert(header::IF_NONE_MATCH, "W/\"abc\"".parse().unwrap());
    let fresh = chunk_answer(&kept, &reader).unwrap();
    assert_eq!((fresh.status(), fresh.body().len()), (StatusCode::NOT_MODIFIED, 0));
}
