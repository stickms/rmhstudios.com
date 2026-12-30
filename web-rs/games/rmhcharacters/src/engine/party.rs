//! The parties: what the endpoints take and answer (`party.contract.ts`, `party-rolls.contract.ts`,
//! `party-limits.ts`, `party-schema.ts`) and the client's side of table rolls (`party-rolls.ts`).

use serde::{Deserialize, Serialize};

use super::dice::Term;
use super::dnd5e::{self as d5, DND5E_SKILLS};
use super::formats::util::number;
pub use super::party_summary::PartySummary;
use super::pf2e as p2;
pub use super::rolls::{Degree, RollMode};
use super::types::*;
use super::value::Value;

// ── Limits ──────────────────────────────────────────────────────────────────────────────────────────────────────────

pub const PARTY_MAX_MEMBERS: usize = 8;
pub const PARTY_MAX_RUN: usize = 10;
pub const PARTY_MAX_PLAYING: usize = 20;
pub const PARTY_NAME_MAX: usize = 60;
pub const PARTY_MAX_EXTRAS: usize = 20;
pub const PARTY_MAX_ORDER: usize = PARTY_MAX_MEMBERS + PARTY_MAX_EXTRAS;
pub const PARTY_EXTRA_NAME_MAX: usize = 40;
pub const PARTY_ORDER_VALUE_MAX: i32 = 999;
/// How often the party page asks again while it is visible (ms).
pub const PARTY_REFETCH_MS: f64 = 20_000.0;
pub const PARTY_ROLL_KEEP: usize = 200;
pub const PARTY_ROLL_PAGE: usize = 50;
pub const PARTY_ROLL_POLL_MS: f64 = 5_000.0;

/// `/api/rmhcharacters/parties`, and `/api/rmhcharacters/party-join`.
pub const PARTIES_PATH: &str = "/api/rmhcharacters/parties";
pub const PARTY_JOIN_PATH: &str = "/api/rmhcharacters/party-join";

// ── What the endpoints answer ───────────────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartyListItem {
    pub id: String,
    pub name: String,
    pub system: GameSystem,
    /// `gm` or `player`.
    pub role: String,
    pub gm: String,
    pub players: i32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PartyList {
    pub parties: Vec<PartyListItem>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnLine {
    pub id: String,
    /// `member` or `extra`.
    pub kind: String,
    pub user_id: Option<String>,
    pub name: String,
    pub value: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PartyMemberView {
    pub user_id: String,
    pub name: String,
    pub joined_at: f64,
    pub is_gm: bool,
    pub sheet_shared: bool,
    pub summary: Option<PartySummary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PartyDetail {
    pub id: String,
    pub name: String,
    pub system: GameSystem,
    pub role: String,
    pub gm: String,
    pub invite_code: Option<String>,
    pub members: Vec<PartyMemberView>,
    pub order: Vec<TurnLine>,
    pub turn_index: i32,
    pub order_version: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PartyAnswer {
    pub party: PartyDetail,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartyJoinPreview {
    pub name: String,
    pub system: GameSystem,
    pub gm: String,
    pub players: i32,
    pub max: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct JoinPreviewAnswer {
    pub party: PartyJoinPreview,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PartyOrderResult {
    pub order: Vec<TurnLine>,
    pub turn_index: i32,
    pub order_version: i32,
}

/// `{ character }` of the shared sheet; `notes` and `portrait` are never sent.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SheetAnswer {
    pub character: Character,
}

// ── What they take ──────────────────────────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CreatePartyBody {
    pub name: String,
    pub system: GameSystem,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RenamePartyBody {
    pub name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JoinPartyBody {
    pub code: String,
    pub character_id: String,
    pub sheet_shared: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SwapCharacterBody {
    pub character_id: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SharingBody {
    pub sheet_shared: bool,
}

/// One stored line of the turn order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TurnEntry {
    pub id: String,
    pub kind: String,
    #[serde(rename = "userId", default, skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub value: i32,
}

/// `op` is `set` (with the order and the turn) or `advance`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WriteOrderBody {
    pub op: String,
    pub version: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initiative: Option<Vec<TurnEntry>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_index: Option<i32>,
}

/// Whether a text can be an invite code (`/^[\w-]{8,16}$/`).
pub fn is_invite_code(code: &str) -> bool {
    (8..=16).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

// ── Table rolls ─────────────────────────────────────────────────────────────────────────────────────────────────────

/// What the caller asked to roll. Never a modifier or a result: the server computes both.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum SheetRequest {
    Skill {
        key: String,
    },
    Check {
        ability: Ability,
    },
    /// An ability, or `fortitude`, `reflex`, `will`.
    Save {
        ability: String,
    },
    Attack {
        index: usize,
    },
    Damage {
        index: usize,
        critical: bool,
    },
    Initiative,
    Perception,
    Strike {
        index: usize,
        map: usize,
    },
    Free {
        notation: String,
        #[serde(rename = "as", default, skip_serializing_if = "Option::is_none")]
        hit_die: Option<String>,
    },
}

// Read by hand: a derived reader of a tagged enum asks for any value, which `kit::json` does not give.
impl<'de> Deserialize<'de> for SheetRequest {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let v = Value::deserialize(from)?;
        let text = |name: &str| v.get(name).str().map(str::to_owned);
        let count = |name: &str| v.get(name).num().map(|n| n as usize);
        let ability = || v.get("ability").str().and_then(Ability::from_word);
        let read = || {
            Some(match v.get("kind").str()? {
                "skill" => Self::Skill { key: text("key")? },
                "check" => Self::Check { ability: ability()? },
                "save" => Self::Save { ability: text("ability")? },
                "attack" => Self::Attack { index: count("index")? },
                "damage" => Self::Damage { index: count("index")?, critical: v.get("critical").bool()? },
                "initiative" => Self::Initiative,
                "perception" => Self::Perception,
                "strike" => Self::Strike { index: count("index")?, map: count("map")? },
                "free" => Self::Free { notation: text("notation")?, hit_die: text("as") },
                _ => return None,
            })
        };
        read().ok_or_else(|| serde::de::Error::custom("no roll"))
    }
}

impl SheetRequest {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Skill { .. } => "skill",
            Self::Check { .. } => "check",
            Self::Save { .. } => "save",
            Self::Attack { .. } => "attack",
            Self::Damage { .. } => "damage",
            Self::Initiative => "initiative",
            Self::Perception => "perception",
            Self::Strike { .. } => "strike",
            Self::Free { .. } => "free",
        }
    }
    /// Reads the caller's own character (`free` does not).
    pub fn is_sheet(&self) -> bool {
        !matches!(self, Self::Free { .. })
    }
    /// Rolls a d20 with a modifier (advantage and exhaustion apply to these in 5e).
    pub fn is_d20(&self) -> bool {
        !matches!(self, Self::Damage { .. } | Self::Free { .. })
    }
}

/// `table`, `gm` or `secret`.
pub type RollVisibility = String;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RollBody {
    pub roll: SheetRequest,
    pub mode: RollMode,
    pub visibility: RollVisibility,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dc: Option<i32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RollWho {
    /// `character` (with `name`), `gm`, `left` or `hidden`.
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartyRoll {
    pub id: String,
    /// Milliseconds since the epoch.
    pub at: f64,
    pub kind: String,
    pub label: String,
    pub notation: String,
    pub dice: Vec<u32>,
    pub modifier: f64,
    pub total: f64,
    pub mode: RollMode,
    pub visibility: RollVisibility,
    pub dc: Option<i32>,
    pub degree: Option<Degree>,
    pub who: RollWho,
    pub mine: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RollViewerSeat {
    pub character_id: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PartyRollList {
    pub rolls: Vec<PartyRoll>,
    pub next: Option<String>,
    pub mine: RollViewerSeat,
}

/// The flat modifier of a d20 request, from the sheet's own rules.
pub fn modifier_for(c: &Character, req: &SheetRequest) -> Option<i32> {
    use SheetRequest as R;
    match c {
        Character::Dnd5e(c) => match req {
            R::Check { ability } => Some(d5::ability_mod(d5::ability_scores(c)[*ability])),
            R::Save { ability } => {
                let ability = Ability::from_word(ability)?;
                let proficient = d5::save_proficiencies(c).contains(&ability);
                let pb = if proficient { d5::proficiency_bonus(d5::total_level(c)) } else { 0 };
                Some(d5::ability_mod(d5::ability_scores(c)[ability]) + pb)
            }
            R::Skill { key } => d5::skill_lines(c).iter().find(|s| s.id == key).map(|s| s.bonus),
            R::Initiative => Some(d5::initiative(c)),
            R::Attack { index } => d5::attacks(c).get(*index).map(|a| a.to_hit),
            _ => None,
        },
        Character::Pf2e(c) => match req {
            R::Check { ability } => Some(p2::attribute_mods(c)[*ability]),
            R::Save { ability } => {
                matches!(ability.as_str(), "fortitude" | "reflex" | "will").then(|| p2::save(c, ability).bonus)
            }
            R::Skill { key } => p2::skill_lines(c).iter().find(|s| s.id == *key).map(|s| s.bonus),
            R::Initiative | R::Perception => Some(p2::perception(c).bonus),
            R::Strike { index, map } => p2::strikes(c).get(*index).and_then(|s| s.attack.get(*map).copied()),
            _ => None,
        },
    }
}

/// The damage text of an attack or Strike the sheet lists.
pub fn damage_text_for(c: &Character, req: &SheetRequest) -> Option<String> {
    let SheetRequest::Damage { index, .. } = req else { return None };
    match c {
        Character::Dnd5e(c) => d5::attacks(c).get(*index).map(|a| a.damage.clone()),
        Character::Pf2e(c) => p2::strikes(c).get(*index).map(|s| s.damage.clone()),
    }
}

pub fn exhaustion_of(c: &Character) -> i32 {
    c.as_dnd5e().map_or(0, |c| c.exhaustion.max(0))
}

/// The rules key a roll is stored under: never free text.
pub fn label_for(req: &SheetRequest) -> String {
    use SheetRequest as R;
    match req {
        R::Skill { key } => {
            let known = DND5E_SKILLS.iter().any(|s| s.0 == key) || PF2E_SKILLS.contains(&key.as_str());
            if known { key.clone() } else { "lore".to_owned() }
        }
        R::Check { ability } => ability.word().to_owned(),
        R::Save { ability } => ability.clone(),
        R::Attack { index } => format!("a{index}"),
        R::Damage { index, critical } => format!("d{index}{}", if *critical { "c" } else { "" }),
        R::Strike { index, map } => format!("s{index}m{map}"),
        R::Initiative | R::Perception => req.kind().to_owned(),
        R::Free { hit_die, .. } => hit_die.clone().unwrap_or_default(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Label {
    pub index: usize,
    pub critical: bool,
    pub map: usize,
}

/// What an attack, damage or Strike label (`a0`, `d1c`, `s0m2`) points at.
pub fn parse_label(label: &str) -> Option<Label> {
    let digits = |s: &str| (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse().ok()).flatten();
    if let Some(n) = label.strip_prefix('a') {
        return Some(Label { index: digits(n)?, critical: false, map: 0 });
    }
    if let Some(n) = label.strip_prefix('d') {
        let (n, critical) = n.strip_suffix('c').map_or((n, false), |n| (n, true));
        return Some(Label { index: digits(n)?, critical, map: 0 });
    }
    let (index, map) = label.strip_prefix('s')?.split_once('m')?;
    let map = match map {
        "0" => 0,
        "1" => 1,
        "2" => 2,
        _ => return None,
    };
    Some(Label { index: digits(index)?, critical: false, map })
}

/// A roll's terms written as notation (`2d20kh1+5`), within 64 characters.
pub fn notation_of(terms: &[Term], multiplier: u32) -> String {
    let body = super::dice::format_dice(terms);
    let text = if multiplier > 1 { format!("({body})x{multiplier}") } else { body };
    super::factory::cut(&text, 64)
}

/// The flat part of a roll: its constant terms, signed.
pub fn flat_of(terms: &[Term]) -> f64 {
    terms.iter().fold(0.0, |n, term| match term {
        Term::Constant { sign, value } => n + f64::from(*sign) * value,
        Term::Dice { .. } => n,
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RollRefusal {
    Forbidden,
    InvalidInput,
    NoCharacter,
}

/// Who may roll what (the server enforces it; the screen uses it to offer only what can go).
pub fn roll_policy(
    is_gm: bool,
    has_seat: bool,
    system: GameSystem,
    req: &SheetRequest,
    visibility: &str,
    dc: Option<i32>,
) -> Option<RollRefusal> {
    if visibility == if is_gm { "gm" } else { "secret" } {
        return Some(RollRefusal::InvalidInput);
    }
    if dc.is_some() {
        if !is_gm {
            return Some(RollRefusal::Forbidden);
        }
        if visibility != "secret" || system != GameSystem::Pf2e {
            return Some(RollRefusal::InvalidInput);
        }
    }
    (req.is_sheet() && !has_seat).then_some(RollRefusal::NoCharacter)
}

/// Who sees a roll.
pub fn visible_to(visibility: &str, roller: &str, viewer: &str, viewer_is_gm: bool) -> bool {
    viewer_is_gm || visibility == "table" || (visibility == "gm" && roller == viewer)
}

/// The cursor of the next older page.
pub fn cursor_of(created_at: f64, id: &str) -> String {
    format!("{}_{id}", number(created_at))
}
