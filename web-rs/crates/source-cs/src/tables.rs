//! The small tables of lib/csgo-game, generated into `tables.json` by `traces/gen-data.ts`.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::LazyLock;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tables {
    /// Seconds, by a weapon's short name.
    pub reload_times: BTreeMap<String, f64>,
    /// Shotguns that load shell by shell.
    pub singly_reloading: Vec<String>,
    /// The pouch's order.
    pub grenade_kinds: Vec<String>,
    pub thrown_models: BTreeMap<String, String>,
    /// What else a buy command may call an item.
    pub buy_aliases: BTreeMap<String, String>,
    /// Default weapons by team, the first that exists.
    pub team_rifle: BTreeMap<i32, Vec<String>>,
    pub team_smg: BTreeMap<i32, Vec<String>>,
    pub team_pistol: BTreeMap<i32, Vec<String>>,
    pub team_knife: BTreeMap<i32, Vec<String>>,
    /// Words in a material's name, and how easily it is shot through.
    pub material_penetration: Vec<(Vec<String>, f64)>,
    /// The view model's activities, by `VM_*`.
    pub vm_activities: Vec<String>,
    pub cvars: Vec<Cvar>,
    pub commands: Vec<Command>,
}

/// A server cvar of the console (console/server-commands.ts, the ones Counter-Strike has).
#[derive(Debug, Deserialize)]
pub struct Cvar {
    pub name: String,
    /// `int`, `float`, `bool` or `string`.
    #[serde(rename = "type")]
    pub kind: String,
    pub default: String,
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// `host` or `cheat`.
    pub access: String,
    /// FCVAR_* bits.
    pub flags: u32,
    pub help: String,
}

#[derive(Debug, Deserialize)]
pub struct Command {
    pub name: String,
    /// `player`, `cheat` or `host`.
    pub access: String,
    pub help: String,
    /// Arguments in any order.
    pub free: bool,
    pub args: Vec<Arg>,
}

#[derive(Debug, Deserialize)]
pub struct Arg {
    /// `float`, `int`, `word` or `text`.
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub optional: bool,
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// A word's pattern, as the TypeScript writes it.
    pub re: Option<String>,
    pub values: Option<Vec<String>>,
}

pub static TABLES: LazyLock<Tables> =
    LazyLock::new(|| serde_json::from_str(include_str!("tables.json")).expect("the generated tables"));
