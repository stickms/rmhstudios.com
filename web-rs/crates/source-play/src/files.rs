//! Where a game's published files are (`assets/{urls,paths,versions,game-maps}.ts`) and who fetches them. A path is
//! `<kind>/<file>`; the site serves it from `/api/<game>-game/assets/`.

use std::collections::{HashMap, VecDeque};
use tf2_loadout::particles::bundle::{self, MANIFEST};

use tf2_client::Game;
pub use tf2_net::load::Fetched;

const KINDS: [&str; 7] = ["maps", "mdl", "tex", "snd", "particles", "ui", "menu"];
const TYPES: [&str; 12] = ["glb", "webp", "json", "mp3", "bin", "bsp", "svg", "ttf", "otf", "woff", "woff2", "webm"];

/// The address that a game's paths are under, with a slash at its end.
pub fn base(game: Game) -> String {
    ["/api/", game.word(), "-game/assets/"].concat()
}

/// Whether a path may be asked for: of a known kind and type, and no way out of its folder.
pub fn is_safe(path: &str) -> bool {
    let named = path.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_./-".contains(&b));
    let mut parts = path.split('/');
    let kind = parts.next().is_some_and(|kind| KINDS.contains(&kind));
    let file = path.rsplit('/').next().unwrap_or_default();
    let known = file.rsplit_once('.').is_some_and(|(_, end)| TYPES.contains(&end));
    path.len() <= 512
        && named
        && kind
        && known
        && !path.contains("..")
        && path.split('/').all(|part| !part.is_empty() && !part.starts_with(['.', '_']))
}

/// The address of a file; None for a path that is not one. `loadout/<name>.glb` is of the loadout's own models, which
/// have names and no hashes.
pub fn url(game: Game, path: &str) -> Option<String> {
    if let Some(name) = path.strip_prefix("loadout/") {
        let known = |b: u8| b.is_ascii_alphanumeric() || b"_.-".contains(&b);
        let good = name.bytes().all(known) && name.ends_with(".glb") && !name.starts_with('.');
        return good.then(|| ["/api/tf2-loadout/models/", name].concat());
    }
    // The unusual effects are the loadout's too.
    if let Some(name) = path.strip_prefix("unusual/") {
        let good = name == MANIFEST || bundle::is_safe(name);
        return good.then(|| [bundle::PARTICLES_URL, name].concat());
    }
    is_safe(path).then(|| base(game) + path)
}

/// A map that a game has as a package.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameMap {
    pub name: &'static str,
    pub title: &'static str,
    /// The mode of a match, `sp` for one player.
    pub mode: &'static str,
}

const fn map(name: &'static str, title: &'static str, mode: &'static str) -> GameMap {
    GameMap { name, title, mode }
}

const TF2: [GameMap; 10] = [
    map("ctf_2fort", "2Fort", "ctf"),
    map("ctf_turbine", "Turbine", "ctf"),
    map("cp_dustbowl", "Dustbowl", "cp_ad"),
    map("cp_granary", "Granary", "cp"),
    map("cp_badlands", "Badlands", "cp"),
    map("koth_viaduct", "Viaduct", "koth"),
    map("koth_harvest_final", "Harvest", "koth"),
    map("pl_badwater", "Badwater Basin", "pl"),
    map("pl_upward", "Upward", "pl"),
    // The HUD editor's, never offered to players.
    map("itemtest", "Item Test", "koth"),
];
const HL2: [GameMap; 2] = [
    map("d1_trainstation_01", "Point Insertion: Arrival", "sp"),
    map("d1_trainstation_02", "Point Insertion: City 17 Plaza", "sp"),
];
const PORTAL: [GameMap; 7] = [
    map("testchmb_a_00", "Test Chambers 00–01", "sp"),
    map("testchmb_a_01", "Test Chambers 02–03", "sp"),
    map("testchmb_a_02", "Test Chambers 04–05", "sp"),
    map("testchmb_a_03", "Test Chambers 06–07", "sp"),
    map("testchmb_a_04", "Test Chamber 08", "sp"),
    map("testchmb_a_05", "Test Chamber 09", "sp"),
    map("testchmb_a_06", "Test Chamber 10", "sp"),
];
const CSGO: [GameMap; 1] = [map("de_dust2", "Dust II", "de")];

/// The maps of a game, the first level first.
pub fn maps(game: Game) -> &'static [GameMap] {
    match game {
        Game::Tf2 => &TF2,
        Game::Hl2 => &HL2,
        Game::Portal => &PORTAL,
        Game::Csgo => &CSGO,
    }
}

pub fn find_map(game: Game, name: &str) -> Option<&'static GameMap> {
    maps(game).iter().find(|map| map.name == name)
}

/// Whoever gets the files: `browser::Net` in a page. Each path is answered once.
pub trait Fetch {
    fn fetch(&mut self, path: &str);
    /// What came since the last call.
    fn arrived(&mut self) -> Vec<(String, Fetched)>;
    /// The files on their way that say how large they are: bytes here, and in all.
    fn arriving(&self) -> Vec<(String, f64, f64)> {
        Vec::new()
    }
    /// Nothing that was asked for is wanted any more.
    fn cancel(&mut self);
}

/// Files that are here already, for a test. One that is not is 404.
#[derive(Clone, Debug, Default)]
pub struct Memory {
    pub files: HashMap<String, Vec<u8>>,
    asked: VecDeque<String>,
}

impl Memory {
    pub fn new(files: HashMap<String, Vec<u8>>) -> Self {
        Self { files, asked: VecDeque::new() }
    }
}

impl Fetch for Memory {
    fn fetch(&mut self, path: &str) {
        self.asked.push_back(path.to_owned());
    }
    fn arrived(&mut self) -> Vec<(String, Fetched)> {
        let answer = |path: String| {
            let found = self.files.get(&path).cloned().map_or(Fetched::Status(404), Fetched::Bytes);
            (path, found)
        };
        std::mem::take(&mut self.asked).into_iter().map(answer).collect()
    }
    fn cancel(&mut self) {
        self.asked.clear();
    }
}

/// Files that several parts of a client ask for, each fetched once at a time and given to everyone who asked.
pub struct Desk<T> {
    pub fetch: Box<dyn Fetch>,
    asked: Vec<(String, T)>,
}

impl<T: Copy + PartialEq> Desk<T> {
    pub fn new(fetch: Box<dyn Fetch>) -> Self {
        Self { fetch, asked: Vec::new() }
    }

    pub fn ask(&mut self, path: &str, who: T) {
        let on_its_way = self.asked.iter().any(|(had, _)| had == path);
        self.asked.push((path.to_owned(), who));
        if !on_its_way {
            self.fetch.fetch(path);
        }
    }

    /// What came, and for whom.
    pub fn arrived(&mut self) -> Vec<(String, Vec<T>, Fetched)> {
        let came = self.fetch.arrived();
        came.into_iter()
            .map(|(path, got)| {
                let who = self.asked.iter().filter(|(had, _)| *had == path).map(|(_, who)| *who).collect();
                self.asked.retain(|(had, _)| *had != path);
                (path, who, got)
            })
            .collect()
    }

    /// One who asks for all of its files as itself.
    pub fn of(&mut self, who: T) -> Asker<'_, T> {
        Asker { desk: self, who }
    }

    /// Everybody but `who` is gone: what they asked for is not given to them.
    pub fn keep(&mut self, who: &[T]) {
        self.asked.retain(|(_, had)| who.contains(had));
    }
}

pub struct Asker<'a, T> {
    desk: &'a mut Desk<T>,
    who: T,
}

impl<T: Copy + PartialEq> Fetch for Asker<'_, T> {
    fn fetch(&mut self, path: &str) {
        self.desk.ask(path, self.who);
    }
    fn arrived(&mut self) -> Vec<(String, Fetched)> {
        Vec::new()
    }
    fn cancel(&mut self) {}
}

/// None for whatever went wrong.
pub fn bytes(got: &Fetched) -> Option<&[u8]> {
    match got {
        Fetched::Bytes(bytes) => Some(bytes),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_published_file_has_an_address() {
        assert_eq!(url(Game::Hl2, "maps/index.json").as_deref(), Some("/api/hl2-game/assets/maps/index.json"));
        let part = url(Game::Tf2, "loadout/c_hat.glb");
        assert_eq!(part.as_deref(), Some("/api/tf2-loadout/models/c_hat.glb"));
        for bad in [
            "maps/../x.json",
            "loadout/../x.glb",
            "maps/_state.json",
            "/maps/a.json",
            "maps//a.json",
            "x/a.json",
            "maps/a.exe",
            "maps/A.json",
        ] {
            assert_eq!(url(Game::Tf2, bad), None, "{bad}");
        }
    }
}
