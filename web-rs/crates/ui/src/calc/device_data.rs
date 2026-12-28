//! What signing out clears from this browser for a member who asked for that: the personal lines of the site's list
//! of everything it stores (`lib/device-data/registry.ts`, which the test below holds this to).

/// Databases that only hold what the member can get again, or agreed to lose by asking for the clear.
pub const DATABASES: [&str; 7] = [
    "rmh-library-reader",
    "rmh-library-layout",
    "rmh-tf2-hud",
    "rmh-balatro-mp",
    "rmh-balatro-replays",
    "hearthworks",
    "mjify",
];

/// Work that may exist only here, with the object stores whose records are counted before asking.
pub const STUDIO: (&str, [&str; 2]) = ("rmh-studio-db", ["projects", "samples"]);
pub const DRAFTS: (&str, [&str; 1]) = ("rmh-drafts", ["drafts"]);

/// Web Storage keys holding unsent writing, by prefix.
pub const DRAFT_KEYS: [&str; 5] =
    ["rmh-compose-draft", "rmh-tf2-loadout-drafts", "rmh-tf2-loadout-presets", "rmh-wiki-draft:", "dl-build-draft"];

/// The member's own markers, saves and progress, by prefix.
pub const PERSONAL_KEYS: [&str; 78] = [
    "rmh-auth-user",
    "rmh-explorer-key",
    "account-merge:",
    "rmh-recents",
    "rmh-games-has-recents",
    "rmh-games-follows-anyone",
    "rmh-reading-goal-shape",
    "rmh-continue-reading",
    "rmh-connections-shape",
    "rmh-margin-lists",
    "rmh-resume-hidden",
    "rmh:feed:seen-through:",
    "rmh-streak-last-checkin",
    "rmh-emoji-frequent",
    "reading-notebook",
    "rmh-library-favorites",
    "rmh-elections-picks:",
    "rmh-puzzle-history",
    "rmh-daily-puzzle",
    "blocked-muted",
    "rmh.toolbox.",
    "rmh-music-tap-beat-bpm",
    "rmh-studio-cloud-links:",
    "dr.hi.",
    "dr.practice",
    "dr:room:",
    "voidbreaker-save",
    "vb-meta",
    "vb-boss-rush",
    "nightrail.unlocks",
    "neon-driftway.unlocks",
    "ndw.livery",
    "ndw-ghost-mode",
    "temple_of_joy_save",
    "velum2099_story_save",
    "neurodrive_best",
    "haw-meta",
    "haw-save-v2",
    "haw-ngplus-v1",
    "versecraft-save-",
    "rmh-globeset-run",
    "rmh-globeset-stats",
    "lightsout-discord-",
    "dunesday:",
    "rmh-balatro-mp-history",
    "rmh-balatro-mp-rejoin",
    "rmh-balatro-mp-settings",
    "ss_mp_",
    "synapse-storm",
    "rmh-offline-best",
    "rmh-homes-",
    "rmh-tf2-game-hud",
    "rmh-tf2-loadout-class",
    "rmh:tf2-game:",
    "rmh:sp-game:save:",
    "rmhcharacters:roster",
    "rmhcalc:model",
    "rmhtube:",
    "gh:table-code",
    "velum.playerName",
    "rmh-kaikai-debt",
    "rmh:cursed-logic:run",
    "rmh:cursed-logic:tutorial-done",
    "cursed-logic-shop",
    "rmh:vega:run",
    "rmh:vega:tutorial-done",
    "rmh:vega:catalogued",
    "rmh:signal-forge:meta",
    "rmh:signal-forge:tutorial-done",
    "rmhcharacters:rolls:",
    "ndw-ghost-friend",
    "rmh:homes:compare-place",
    "rmexchange.drawings.",
    "rr-read:",
    "rr-cite-style",
    "rr-lately",
    "silo-from:",
    "rr-kept",
];

/// Preferences whose names begin with a personal prefix: they stay.
const KEPT: [&str; 2] = ["rmh:tf2-game:settings:", "synapse-storm-settings"];

pub fn is_draft_key(key: &str) -> bool {
    DRAFT_KEYS.iter().any(|prefix| key.starts_with(prefix))
}

pub fn is_personal_key(key: &str) -> bool {
    PERSONAL_KEYS.iter().any(|prefix| key.starts_with(prefix)) && !KEPT.iter().any(|kept| key.starts_with(kept))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Line {
        kind: String,
        names: Vec<String>,
        personal: bool,
        unsent: bool,
    }

    /// The registry's lines, read from its source.
    fn registry(source: &str) -> Vec<Line> {
        let from = source.find("DEVICE_STORES: readonly").unwrap();
        let to = source.find("export const CLEAR_ON_SIGN_OUT_KEY").unwrap();
        source[from..to]
            .split("\n  {\n")
            .skip(1)
            .map(|block| {
                let code: Vec<_> = block.lines().filter(|l| !l.trim_start().starts_with("//")).collect();
                let code = code.join("\n");
                let quoted = |from: &str, until: char| -> Vec<String> {
                    let rest = code.split_once(from).map_or("", |(_, rest)| rest);
                    let rest = rest.split(until).next().unwrap_or_default();
                    rest.split('\'').skip(1).step_by(2).map(str::to_owned).collect()
                };
                Line {
                    kind: quoted("kind:", ',').concat(),
                    names: quoted("names: [", ']'),
                    personal: code.contains("personal: true"),
                    unsent: code.contains("unsent: '"),
                }
            })
            .collect()
    }

    #[test]
    fn is_the_sites_own_list() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../lib/device-data/registry.ts");
        let Ok(source) = std::fs::read_to_string(path) else { return };
        let lines = registry(&source);
        let names = |kind: &str, keep: &dyn Fn(&Line) -> bool| {
            let mut names: Vec<_> = lines
                .iter()
                .filter(|l| l.kind == kind && keep(l))
                .flat_map(|l| l.names.iter().map(String::as_str))
                .collect();
            names.sort_unstable();
            names
        };
        let sorted = |mut v: Vec<&'static str>| {
            v.sort_unstable();
            v
        };
        assert_eq!(names("indexeddb", &|l| l.personal && !l.unsent), sorted(DATABASES.to_vec()));
        assert_eq!(names("indexeddb", &|l| l.unsent), sorted(vec![STUDIO.0, DRAFTS.0]));
        assert_eq!(names("localstorage-prefix", &|l| l.unsent), sorted(DRAFT_KEYS.to_vec()));
        assert_eq!(names("localstorage-prefix", &|l| l.personal && !l.unsent), sorted(PERSONAL_KEYS.to_vec()));
        assert!(names("cache-prefix", &|l| l.personal).is_empty(), "a personal cache needs clearing here");
        // A longer preference name under a personal prefix keeps its key.
        let preferences = names("localstorage-prefix", &|l| !l.personal);
        let under: Vec<_> =
            preferences.into_iter().filter(|n| PERSONAL_KEYS.iter().any(|p| n.starts_with(p))).collect();
        assert_eq!(under, sorted(KEPT.to_vec()));
    }

    #[test]
    fn a_preference_under_a_personal_prefix_stays() {
        assert!(is_personal_key("vb-meta") && is_personal_key("dr.hi.3") && !is_personal_key("dr.volume"));
        assert!(is_personal_key("synapse-storm-run") && !is_personal_key("synapse-storm-settings"));
        assert!(is_draft_key("rmh-wiki-draft:a") && !is_personal_key("rmh-style"));
    }
}
