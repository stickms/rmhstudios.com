//! The run that can be taken up again (`engine/saveSystem.ts` and `serializeGameState`), under `voidbreaker-save-v2`,
//! and the Forge's save under `vb-meta` (`metaProgression.ts`, `cloud.ts`).

use std::fmt;

use kit::json;
use serde::de::{MapAccess, SeqAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::consts::{MAX_WAVE, PLAYER_HP};
use super::data::{UPGRADES, map_for_wave};
use super::game::Game;
use super::map;
use super::meta::Meta;
use super::state::Phase;
use super::tables::{AbilityId, UpgradeId};

pub const SAVE_KEY: &str = "voidbreaker-save-v2";
pub const OLD_SAVE_KEY: &str = "voidbreaker-save-v1";
pub const META_KEY: &str = "vb-meta";
pub const META_OWNER_KEY: &str = "vb-meta::meta";
pub const RUSH_KEY: &str = "vb-boss-rush-unlocked";

/// An object whose names keep their order.
#[derive(Clone, Debug, Default)]
pub struct Named(pub Vec<(String, f64)>);

impl Serialize for Named {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let mut map = to.serialize_map(Some(self.0.len()))?;
        for (name, value) in &self.0 {
            map.serialize_entry(name, value)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for Named {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct All;
        impl<'de> Visitor<'de> for All {
            type Value = Named;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("an object")
            }
            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Named, M::Error> {
                let mut all = Vec::new();
                while let Some((name, value)) = map.next_entry::<String, f64>()? {
                    all.push((name, value));
                }
                Ok(Named(all))
            }
        }
        from.deserialize_map(All)
    }
}

/// A list of words.
#[derive(Clone, Debug, Default)]
pub struct Words(pub Vec<String>);

impl Serialize for Words {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(to)
    }
}

impl<'de> Deserialize<'de> for Words {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct All;
        impl<'de> Visitor<'de> for All {
            type Value = Words;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a list")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Words, A::Error> {
                let mut all = Vec::new();
                while let Some(word) = seq.next_element()? {
                    all.push(word);
                }
                Ok(Words(all))
            }
        }
        from.deserialize_seq(All)
    }
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
struct MetaFile {
    cores: f64,
    levels: Named,
    unlocked: Words,
    unlocked_weapons: Words,
}

/// `loadMeta`, and `parse` of the cloud save. None for what is no save.
pub fn read_meta(text: &str) -> Option<Meta> {
    let file: MetaFile = json::read(text)?;
    Some(Meta {
        cores: file.cores.floor().max(0.0),
        levels: file.levels.0,
        unlocked: file.unlocked.0,
        unlocked_weapons: file.unlocked_weapons.0,
    })
}

/// The save as it is written and sent.
pub fn meta_file(meta: &Meta) -> impl Serialize + use<> {
    MetaFile {
        cores: meta.cores,
        levels: Named(meta.levels.clone()),
        unlocked: Words(meta.unlocked.clone()),
        unlocked_weapons: Words(meta.unlocked_weapons.clone()),
    }
}

/// Whether `a` contains everything `b` does (`dominates` over the counters of `cloud.ts`).
pub fn dominates(a: &Meta, b: &Meta) -> bool {
    a.earned() >= b.earned()
        && a.total_levels() >= b.total_levels()
        && a.unlocked.len() >= b.unlocked.len()
        && a.unlocked_weapons.len() >= b.unlocked_weapons.len()
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Version {
    version: f64,
    #[serde(default)]
    saved_at: f64,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RunAt {
    wave: f64,
    #[serde(default)]
    max_wave: f64,
    #[serde(default)]
    map_id: f64,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedPlayer {
    hp: f64,
    max_hp: f64,
    x: f64,
    y: f64,
    shards: f64,
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct SavedStats {
    enemies_killed: f64,
    bosses_killed: f64,
    focus_used: f64,
    detonations: f64,
    shards_collected: f64,
    elapsed_ms: f64,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct SavedAlly {
    active: bool,
    #[serde(default)]
    hp: Option<f64>,
}

/// The engine's state as `serializeGameState` writes it.
#[derive(Clone, Serialize, Deserialize)]
pub struct State {
    meta: Version,
    run: RunAt,
    player: SavedPlayer,
    abilities: Words,
    #[serde(default)]
    upgrades: Option<Named>,
    #[serde(default)]
    score: f64,
    stats: SavedStats,
    #[serde(default)]
    ally: Option<SavedAlly>,
}

/// What stands in storage.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stored {
    pub version: f64,
    #[serde(default)]
    pub saved_at: f64,
    pub wave: f64,
    pub score: f64,
    #[serde(default)]
    pub state_json: Option<State>,
}

/// `loadGame`: None for another version or a broken one, which is then thrown away.
pub fn read_stored(text: &str) -> Option<Stored> {
    json::read::<Stored>(text).filter(|stored| stored.version == 2.0)
}

/// `saveGame(serializeGameState())`. None for one too large.
pub fn write_stored(game: &Game, now: f64) -> Option<String> {
    let p = game.player;
    let score = super::jsmath::round(game.score);
    let state = State {
        meta: Version { version: 2.0, saved_at: now },
        run: RunAt { wave: f64::from(game.wave), max_wave: f64::from(MAX_WAVE), map_id: f64::from(game.map.id) },
        player: SavedPlayer { hp: p.hp, max_hp: p.max_hp, x: p.x, y: p.y, shards: f64::from(p.shards) },
        abilities: Words(game.abilities.unlocked.iter().map(|id| id.word().to_owned()).collect()),
        upgrades: Some(Named(
            game.stacks.0.iter().map(|(id, n)| (id.word().to_owned(), f64::from(*n))).collect(),
        )),
        score,
        stats: SavedStats {
            enemies_killed: game.enemies_killed,
            bosses_killed: game.bosses_killed,
            focus_used: game.focus_used,
            detonations: game.detonations,
            shards_collected: game.shards_collected,
            elapsed_ms: game.elapsed_ms,
        },
        ally: Some(SavedAlly { active: game.ally.active, hp: Some(game.ally.hp) }),
    };
    let stored = Stored { version: 2.0, saved_at: now, wave: f64::from(game.wave), score, state_json: Some(state) };
    json::write(&stored).filter(|text| text.len() <= 200_000)
}

fn ability(word: &str) -> Option<AbilityId> {
    use AbilityId::*;
    [Dash, Focus, VoidPulse, PhaseShift, ReflectShield, AllySynergy].into_iter().find(|id| id.word() == word)
}

fn upgrade(word: &str) -> Option<UpgradeId> {
    UPGRADES.iter().map(|def| def.id).find(|id| id.word() == word)
}

impl Game {
    /// `hydrateGameState`: false for a save of another version.
    pub fn hydrate(&mut self, save: &State) -> bool {
        if save.meta.version < 2.0 {
            return false;
        }
        self.start();
        let wave = save.run.wave.clamp(0.0, 10_000.0) as i32;
        self.wave = wave;
        self.map = map_for_wave(wave);
        self.obstacles = map::build(self.map);
        let p = save.player;
        self.player.hp = p.hp;
        self.player.max_hp = p.max_hp;
        self.player.x = p.x;
        self.player.y = p.y;
        self.player.shards = p.shards.clamp(-10_000.0, 10_000.0) as i32;
        self.score = save.score;
        self.enemies_killed = save.stats.enemies_killed;
        self.bosses_killed = save.stats.bosses_killed;
        self.focus_used = save.stats.focus_used;
        self.detonations = save.stats.detonations;
        self.shards_collected = save.stats.shards_collected;
        self.elapsed_ms = save.stats.elapsed_ms;
        for id in save.abilities.0.iter().filter_map(|word| ability(word)) {
            if !self.abilities.unlocked.contains(&id) {
                self.abilities.unlocked.push(id);
            }
        }
        if let Some(upgrades) = &save.upgrades {
            for (name, n) in &upgrades.0 {
                let Some(id) = upgrade(name) else { continue };
                if *n == 0.0 {
                    continue;
                }
                let times = n.clamp(0.0, 1_000.0);
                for _ in 0..times.ceil() as u32 {
                    self.stats.apply(id);
                }
                self.stacks.set(id, times as u32);
            }
            self.player.max_hp = PLAYER_HP + self.stats.max_hp_bonus;
            self.player.hp = self.player.hp.min(self.player.max_hp);
        }
        if let Some(ally) = save.ally.filter(|ally| ally.active) {
            self.ally.spawn(self.player.x - 80.0, self.player.y);
            if let Some(hp) = ally.hp {
                self.ally.hp = hp;
            }
        }
        self.state = Phase::Playing;
        self.next_wave();
        true
    }
}
