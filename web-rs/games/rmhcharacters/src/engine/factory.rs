//! New characters and the normaliser every import goes through (`factory.ts`).

use super::types::*;
use super::value::Value;

fn base(env: &mut dyn Env) -> CharacterBase {
    let now = env.now();
    CharacterBase {
        id: env.new_id(),
        schema_version: 1,
        languages: vec!["Common".to_owned()],
        created_at: now,
        updated_at: now,
        ..Default::default()
    }
}

pub fn new_dnd5e(env: &mut dyn Env) -> Dnd5eCharacter {
    let score = |str, dex, con, int, wis, cha| Scores { str, dex, con, int, wis, cha, extra: Vec::new() };
    Dnd5eCharacter {
        base: base(env),
        own: Dnd5eFields {
            ability_method: "standard".to_owned(),
            base_abilities: score(15, 14, 13, 12, 10, 8),
            spells: Dnd5eSpells { slots_used: vec![0; 9], ..Default::default() },
            ..Default::default()
        },
    }
}

pub fn new_pf2e(env: &mut dyn Env) -> Pf2eCharacter {
    let mut levels = Dict::new();
    levels.insert("1", Vec::new());
    Pf2eCharacter {
        base: base(env),
        own: Pf2eFields {
            level: 1,
            boosts: Pf2eBoosts { levels, ..Default::default() },
            hero_points: 1,
            ..Default::default()
        },
    }
}

pub fn new_character(system: GameSystem, env: &mut dyn Env) -> Character {
    match system {
        GameSystem::Dnd5e => Character::Dnd5e(new_dnd5e(env)),
        GameSystem::Pf2e => Character::Pf2e(new_pf2e(env)),
    }
}

/// A copy with a fresh id and timestamps (duplicate, or an import that collides).
pub fn clone_character(c: &Character, name: Option<&str>, env: &mut dyn Env) -> Character {
    let mut copy = c.clone();
    let now = env.now();
    let id = env.new_id();
    let base = copy.base_mut();
    base.id = id;
    if let Some(name) = name {
        base.name = name.to_owned();
    }
    base.created_at = now;
    base.updated_at = now;
    copy
}

// ── Normaliser ──────────────────────────────────────────────────────────────────────────────────────────────────────

/// The first `max` UTF-16 units, as `slice` counts them (a half of a pair is left out).
pub(crate) fn cut(s: &str, max: usize) -> String {
    let mut units = 0;
    s.chars()
        .take_while(|c| {
            units += c.len_utf16();
            units <= max
        })
        .collect()
}

/// `Number(text)`.
pub(crate) fn js_number(s: &str) -> f64 {
    let s = s.trim();
    if s.is_empty() {
        return 0.0;
    }
    for (prefix, radix) in [("0x", 16), ("0X", 16), ("0o", 8), ("0O", 8), ("0b", 2), ("0B", 2)] {
        if let Some(digits) = s.strip_prefix(prefix) {
            return u64::from_str_radix(digits, radix).map_or(f64::NAN, |n| n as f64);
        }
    }
    if s.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'+' | b'-' | b'.' | b'e' | b'E')) {
        s.parse().unwrap_or(f64::NAN)
    } else if matches!(s, "Infinity" | "+Infinity") {
        f64::INFINITY
    } else if s == "-Infinity" {
        f64::NEG_INFINITY
    } else {
        f64::NAN
    }
}

fn str_(v: &Value, fallback: &str, max: usize) -> String {
    v.str().map_or_else(|| fallback.to_owned(), |s| cut(s, max))
}
fn text(v: &Value) -> String {
    str_(v, "", 20_000)
}
pub(crate) fn num(v: &Value, fallback: f64, min: f64, max: f64) -> f64 {
    let n = match v {
        Value::Num(n) => *n,
        Value::Str(s) => js_number(s),
        _ => f64::NAN,
    };
    if n.is_finite() { n.max(min).min(max) } else { fallback }
}
fn int(v: &Value, fallback: i32, min: i32, max: i32) -> i32 {
    num(v, fallback.into(), min.into(), max.into()) as i32
}
fn flag(v: &Value) -> bool {
    v.bool().unwrap_or(false)
}
fn str_arr(v: &Value, max: usize) -> Vec<String> {
    v.arr().iter().filter_map(Value::str).take(max).map(|s| cut(s, 200)).collect()
}
fn ability(v: &Value) -> Option<Ability> {
    v.str().and_then(Ability::from_word)
}
fn abil_arr(v: &Value, max: usize) -> Vec<Ability> {
    v.arr().iter().filter_map(ability).take(12.min(max)).collect()
}
fn str_record(v: &Value) -> Dict<String> {
    let mut out = Dict::new();
    for (k, x) in v.entries() {
        if let Some(x) = x.str() {
            out.insert(cut(k, 100), cut(x, 200));
        }
    }
    out
}

/// Uses spent per class resource: only positive whole numbers, capped.
fn uses_record(v: &Value) -> Dict<i32> {
    let mut out = Dict::new();
    for (k, x) in v.entries() {
        if out.len() >= 40 {
            break;
        }
        let Some(x) = x.num().filter(|x| x.is_finite()) else { continue };
        let n = x.floor();
        if n > 0.0 {
            out.insert(cut(k, 100), n.min(999.0) as i32);
        }
    }
    out
}

/// Spent Hit Dice by die size, only when some size is recorded.
fn spent_by_size(v: &Value) -> Option<Dict<i32>> {
    let mut out = Dict::new();
    for size in ["6", "8", "10", "12"] {
        let n = num(v.get(size), 0.0, 0.0, 20.0).floor() as i32;
        if n > 0 {
            out.insert(size, n);
        }
    }
    (!out.is_empty()).then_some(out)
}

/// Portraits are data URLs of an image, nothing else, and stay small.
pub(crate) fn portrait(v: &Value) -> Option<String> {
    let s = v.str()?;
    if s.encode_utf16().count() > 400_000 {
        return None;
    }
    let rest = s.strip_prefix("data:image/")?;
    let (kind, data) = rest.split_once(";base64,")?;
    let ok = matches!(kind, "png" | "jpeg" | "webp" | "gif")
        && !data.is_empty()
        && data.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='));
    ok.then(|| s.to_owned())
}

fn inventory(v: &Value, env: &mut dyn Env) -> Vec<InventoryItem> {
    v.arr()
        .iter()
        .filter(|i| i.is_obj())
        .take(500)
        .map(|i| {
            let mut id = text(i.get("id"));
            if id.is_empty() {
                id = env.new_id();
            }
            InventoryItem {
                id,
                name: str_(i.get("name"), "Item", 200),
                quantity: num(i.get("quantity"), 1.0, 0.0, 100_000.0),
                equipped: flag(i.get("equipped")),
                weight: i.has("weight").then(|| num(i.get("weight"), 0.0, 0.0, 100_000.0)),
                bulk: i.has("bulk").then(|| num(i.get("bulk"), 0.0, 0.0, 1000.0)),
                ref_id: i.get("refId").str().map(|s| cut(s, 100)),
                notes: i.get("notes").str().map(|s| cut(s, 2000)),
                extra: Vec::new(),
            }
        })
        .collect()
}

fn normalize_base(raw: &Value, fresh: CharacterBase, env: &mut dyn Env) -> CharacterBase {
    let cur = raw.get("currency");
    let hp = raw.get("hp");
    let coin = |name: &str| num(cur.get(name), 0.0, 0.0, 1e9);
    let id = str_(raw.get("id"), "", 100);
    CharacterBase {
        id: if id.is_empty() { fresh.id } else { id },
        schema_version: 1,
        name: str_(raw.get("name"), "", 120),
        player_name: str_(raw.get("playerName"), "", 120),
        portrait: portrait(raw.get("portrait")),
        appearance: text(raw.get("appearance")),
        personality: text(raw.get("personality")),
        backstory: text(raw.get("backstory")),
        notes: text(raw.get("notes")),
        languages: if raw.has("languages") { str_arr(raw.get("languages"), 50) } else { fresh.languages },
        inventory: inventory(raw.get("inventory"), env),
        currency: Currency {
            pp: coin("pp"),
            gp: coin("gp"),
            ep: coin("ep"),
            sp: coin("sp"),
            cp: coin("cp"),
            extra: Vec::new(),
        },
        hp: Hp {
            current: num(hp.get("current"), 0.0, -1000.0, 100_000.0),
            temp: num(hp.get("temp"), 0.0, 0.0, 100_000.0),
            extra: Vec::new(),
        },
        conditions: str_arr(raw.get("conditions"), 50),
        custom: raw
            .get("custom")
            .arr()
            .iter()
            .filter(|e| e.is_obj())
            .take(200)
            .map(|e| {
                let mut id = text(e.get("id"));
                if id.is_empty() {
                    id = env.new_id();
                }
                CustomEntry {
                    id,
                    name: str_(e.get("name"), "Entry", 200),
                    text: str_(e.get("text"), "", 10_000),
                    kind: e.get("kind").str().map(|s| cut(s, 60)),
                    extra: Vec::new(),
                }
            })
            .collect(),
        created_at: num(raw.get("createdAt"), fresh.created_at, 0.0, 1e15),
        updated_at: num(raw.get("updatedAt"), fresh.updated_at, 0.0, 1e15),
        extra: Vec::new(),
    }
}

/// A string that is there and not empty, cut.
fn some(v: &Value, max: usize) -> Option<String> {
    v.str().filter(|s| !s.is_empty()).map(|s| cut(s, max))
}

fn normalize_dnd5e(raw: &Value, env: &mut dyn Env) -> Dnd5eCharacter {
    let fresh = new_dnd5e(env);
    let base = normalize_base(raw, fresh.base, env);
    let abil = raw.get("baseAbilities");
    let spells = raw.get("spells");
    let death = raw.get("deathSaves");
    let method = raw.get("abilityMethod").str().filter(|m| ["pointbuy", "roll", "manual", "standard"].contains(m));
    let mut scores = Scores::default();
    for a in ABILITIES {
        scores[a] = int(abil.get(a.word()), 10, 1, 30);
    }
    let mut increases = abil_arr(raw.get("backgroundIncreases"), 12);
    increases.truncate(3);
    let objects = |name: &str, max: usize| raw.get(name).arr().iter().filter(|k| k.is_obj()).take(max);
    let own = Dnd5eFields {
        ability_method: method.unwrap_or("manual").to_owned(),
        base_abilities: scores,
        species_id: str_(raw.get("speciesId"), "", 100),
        species_option: some(raw.get("speciesOption"), 100),
        size: raw.get("size").str().filter(|s| matches!(*s, "Small" | "Medium")).map(str::to_owned),
        background_id: str_(raw.get("backgroundId"), "", 100),
        background_increases: increases,
        origin_feats: str_arr(raw.get("originFeats"), 10),
        classes: objects("classes", 12)
            .map(|k| Dnd5eClassLevel {
                class_id: str_(k.get("classId"), "", 100),
                level: int(k.get("level"), 1, 1, 20),
                hp_rolls: k
                    .get("hpRolls")
                    .arr()
                    .iter()
                    .take(19)
                    .map(|r| (*r != Value::Null).then(|| int(r, 1, 1, 12)))
                    .collect(),
                subclass_id: some(k.get("subclassId"), 100),
                custom_subclass: some(k.get("customSubclass"), 120),
                extra: Vec::new(),
            })
            .collect(),
        asi: objects("asi", 40)
            .map(|a| Dnd5eAsiChoice {
                slot: str_(a.get("slot"), "", 100),
                kind: if a.get("kind").str() == Some("feat") { "feat" } else { "asi" }.to_owned(),
                abilities: a.has("abilities").then(|| abil_arr(a.get("abilities"), 2)),
                feat_id: a.get("featId").str().map(|s| cut(s, 100)),
                feat_abilities: a.has("featAbilities").then(|| abil_arr(a.get("featAbilities"), 2)),
                extra: Vec::new(),
            })
            .collect(),
        skills: str_arr(raw.get("skills"), 30),
        expertise: str_arr(raw.get("expertise"), 30),
        tools: str_arr(raw.get("tools"), 30),
        weapon_masteries: str_arr(raw.get("weaponMasteries"), 20),
        choices: str_record(raw.get("choices")),
        spells: Dnd5eSpells {
            known: str_arr(spells.get("known"), 600),
            prepared: str_arr(spells.get("prepared"), 600),
            slots_used: (0..9)
                .map(|i| spells.get("slotsUsed").arr().get(i).map_or(0, |v| int(v, 0, 0, 20)))
                .collect(),
            pact_slots_used: int(spells.get("pactSlotsUsed"), 0, 0, 10),
            extra: Vec::new(),
        },
        armor_id: some(raw.get("armorId"), 100),
        shield: flag(raw.get("shield")),
        hit_dice_used: int(raw.get("hitDiceUsed"), 0, 0, 20),
        hit_dice_spent: spent_by_size(raw.get("hitDiceSpent")),
        resources_used: uses_record(raw.get("resourcesUsed")),
        death_saves: DeathSaves {
            successes: int(death.get("successes"), 0, 0, 3),
            failures: int(death.get("failures"), 0, 0, 3),
            extra: Vec::new(),
        },
        heroic_inspiration: flag(raw.get("heroicInspiration")),
        exhaustion: int(raw.get("exhaustion"), 0, 0, 6),
        xp: num(raw.get("xp"), 0.0, 0.0, 10_000_000.0),
        extra: Vec::new(),
    };
    Dnd5eCharacter { base, own }
}

fn normalize_pf2e(raw: &Value, env: &mut dyn Env) -> Pf2eCharacter {
    let fresh = new_pf2e(env);
    let base = normalize_base(raw, fresh.base, env);
    let boosts = raw.get("boosts");
    let mut levels = Dict::new();
    levels.insert("1", Vec::new());
    for lvl in ["1", "5", "10", "15", "20"] {
        if boosts.get("levels").has(lvl) {
            levels.insert(lvl, abil_arr(boosts.get("levels").get(lvl), 4));
        }
    }
    let spells = raw.get("spells");
    let mut prepared = Dict::new();
    for (k, v) in spells.get("prepared").entries() {
        prepared.insert(cut(k, 4), str_arr(v, 40));
    }
    let mut slots_used = Dict::new();
    for (k, v) in spells.get("slotsUsed").entries() {
        slots_used.insert(cut(k, 4), int(v, 0, 0, 20));
    }
    let own = Pf2eFields {
        level: int(raw.get("level"), 1, 1, 20),
        xp: num(raw.get("xp"), 0.0, 0.0, 999.0),
        ancestry_id: str_(raw.get("ancestryId"), "", 100),
        heritage_id: str_(raw.get("heritageId"), "", 100),
        background_id: str_(raw.get("backgroundId"), "", 100),
        class_id: str_(raw.get("classId"), "", 100),
        subclass_id: some(raw.get("subclassId"), 100),
        choices: str_record(raw.get("choices")),
        boosts: Pf2eBoosts {
            ancestry: abil_arr(boosts.get("ancestry"), 4),
            ancestry_flaws: abil_arr(boosts.get("ancestryFlaws"), 3),
            ancestry_alt_free: flag(boosts.get("ancestryAltFree")),
            background: abil_arr(boosts.get("background"), 2),
            class: Nullable(ability(boosts.get("class"))),
            levels,
            extra: Vec::new(),
        },
        trained_skills: str_arr(raw.get("trainedSkills"), 40),
        skill_increases: str_record(raw.get("skillIncreases")),
        lores: str_arr(raw.get("lores"), 20),
        feats: raw
            .get("feats")
            .arr()
            .iter()
            .filter(|f| f.is_obj())
            .take(120)
            .map(|f| Pf2eFeatChoice {
                slot: str_(f.get("slot"), "", 60),
                feat_id: some(f.get("featId"), 100),
                custom_name: some(f.get("customName"), 120),
                extra: Vec::new(),
            })
            .collect(),
        spells: Pf2eSpells {
            tradition: spells
                .get("tradition")
                .str()
                .filter(|t| ["arcane", "divine", "occult", "primal"].contains(t))
                .map(str::to_owned),
            known: str_arr(spells.get("known"), 600),
            prepared,
            slots_used,
            focus_spells: str_arr(spells.get("focusSpells"), 20),
            extra: Vec::new(),
        },
        focus_points: int(raw.get("focusPoints"), 0, 0, 3),
        hero_points: int(raw.get("heroPoints"), 1, 0, 3),
        armor_id: some(raw.get("armorId"), 100),
        shield_raised: flag(raw.get("shieldRaised")),
        dying: int(raw.get("dying"), 0, 0, 4),
        wounded: int(raw.get("wounded"), 0, 0, 4),
        extra: Vec::new(),
    };
    Pf2eCharacter { base, own }
}

/// Anything that claims to be a character, made complete and well-typed; None for what cannot be one.
pub fn normalize_character(raw: &Value, env: &mut dyn Env) -> Option<Character> {
    match raw.get("system").str()? {
        "dnd5e" => Some(Character::Dnd5e(normalize_dnd5e(raw, env))),
        "pf2e" => Some(Character::Pf2e(normalize_pf2e(raw, env))),
        _ => None,
    }
}
