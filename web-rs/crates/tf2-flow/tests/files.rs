//! What a page has to load before it draws one of these screens.

mod common;

/// The replays, the scheme under that of the engine's dialogs, the bug reporter and the question before quitting are only in the copy of the files
/// that the site serves.
#[test]
fn every_file_is_in_the_games_hud() {
    let files = tf2_flow::files();
    let is_known = |file: &str| {
        ["/replaybrowser/", "sourceschemebase", "buguipanel_public", "econ/confirmdialog"]
            .iter()
            .any(|part| file.contains(part))
    };
    let missing: Vec<_> = files.iter().filter(|file| !is_known(file) && common::file(file).is_none()).collect();
    assert!(missing.is_empty(), "{missing:?}");
    assert_eq!(files.iter().filter(|file| is_known(file)).count(), 5);
}
