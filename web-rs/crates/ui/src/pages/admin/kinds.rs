//! What a reported or removed thing is called (`components/feed/report-kind-label.ts`).

use crate::i18n::use_t;

const KINDS: &[(&str, &str, &str)] = &[
    ("rmhark", "kind-rmhark", "Post"),
    ("comment", "kind-comment", "Reply"),
    ("user", "kind-user", "Profile"),
    ("build", "kind-build", "Build"),
    ("dm", "kind-dm", "Message"),
    ("song", "kind-song", "Song"),
    ("stamp", "kind-stamp", "Stamp"),
    ("webring", "kind-webring", "Webring"),
    ("ladder-interview", "kind-ladder-interview", "Interview report"),
    ("music-score", "kind-music-score", "Music score"),
    ("music-song", "kind-music-song", "Music song"),
    ("music-share", "kind-music-share", "Shared music result"),
    ("jam-feedback", "kind-jam-feedback", "Jam feedback"),
    ("build-comment", "kind-build-comment", "Build comment"),
    ("build-issue", "kind-build-issue", "Build issue"),
    ("lights-out-board", "kind-lights-out-board", "Lights Out board"),
    ("bingo-set", "kind-bingo-set", "Bingo set"),
    ("studio-share", "kind-studio-share", "Shared Studio project"),
    ("connections-grid", "kind-connections-grid", "Connections grid"),
    ("study-deck", "kind-study-deck", "Flashcard deck"),
    ("persona", "kind-persona", "AI persona"),
    ("home-listing", "kind-home-listing", "Home listing"),
    ("tube-chat", "kind-tube-chat", "Room message"),
    ("ride", "kind-ride", "Trip"),
    ("rmhbox-pack", "kind-rmhbox-pack", "Prompt pack"),
    ("song-comment", "kind-song-comment", "Song comment"),
    ("game-review", "kind-game-review", "Game review"),
    ("game-guide", "kind-game-guide", "Game guide"),
    ("game-thread", "kind-game-thread", "Game discussion"),
    ("game-thread-post", "kind-game-thread-post", "Discussion reply"),
    ("achievement-tip", "kind-achievement-tip", "Achievement tip"),
    ("impersonation", "kind-impersonation", "Impersonation"),
    ("tube-room", "kind-tube-room", "Room"),
    ("tf2-hud", "kind-tf2-hud", "TF2 HUD"),
    ("tf2-loadout", "kind-tf2-loadout", "TF2 loadout"),
    ("versecraft-seed", "kind-versecraft-seed", "Versecraft story"),
    ("deadlock-build", "kind-deadlock-build", "Deadlock build"),
    ("prediction-comment", "kind-prediction-comment", "Market comment"),
    ("guestbook-entry", "kind-guestbook-entry", "Guestbook entry"),
    ("blog-comment", "kind-blog-comment", "Announcement comment"),
];

/// The kind in words, or the kind itself for one with no word yet.
pub(super) fn said(kind: &str) -> String {
    let t = use_t("my-reports");
    KINDS.iter().find(|k| k.0 == kind).map_or_else(|| kind.to_owned(), |k| t.s(k.1, k.2).to_owned())
}
