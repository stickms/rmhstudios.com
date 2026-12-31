//! Console variables (`ConVar`): a typed value with a default, limits, flags and help.

use source_formats::keyvalues::js_parse_float;

// FCVAR_*, the engine's bits.
pub const GAMEDLL: u32 = 1 << 2;
pub const CLIENTDLL: u32 = 1 << 3;
pub const HIDDEN: u32 = 1 << 4;
pub const SPONLY: u32 = 1 << 6;
pub const ARCHIVE: u32 = 1 << 7;
pub const NOTIFY: u32 = 1 << 8;
pub const REPLICATED: u32 = 1 << 13;
pub const CHEAT: u32 = 1 << 14;

/// Longest text a variable holds.
pub const STRING_MAX: usize = 256;

pub fn flag_names(flags: u32) -> String {
    let all = [
        (GAMEDLL, "game"),
        (CLIENTDLL, "client"),
        (ARCHIVE, "archive"),
        (NOTIFY, "notify"),
        (REPLICATED, "replicated"),
        (CHEAT, "cheat"),
        (SPONLY, "sp"),
    ];
    let set: Vec<_> = all.iter().filter(|(bit, _)| flags & bit != 0).map(|(_, name)| *name).collect();
    set.join(" ")
}

pub fn atof(s: &str) -> f64 {
    let v = js_parse_float(s.trim());
    if v.is_finite() { v } else { 0.0 }
}

/// A number as the engine prints one.
pub fn format_number(v: f64) -> String {
    let v = if v.fract() == 0.0 { v } else { (v * 1e6).round() / 1e6 };
    if v == 0.0 { "0".into() } else { v.to_string() }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Type {
    Int,
    Float,
    Bool,
    #[default]
    String,
}

#[derive(Clone, Debug, Default)]
pub struct Def {
    pub name: String,
    pub kind: Type,
    pub default: String,
    pub flags: u32,
    pub help: String,
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// What completion offers, and with `strict` all that is taken.
    pub values: Vec<String>,
    pub strict: bool,
    /// Kept by the game's settings record, not by config.cfg.
    pub settings_backed: bool,
}

#[derive(Clone, Debug)]
pub struct ConVar {
    pub def: Def,
    value: String,
}

impl ConVar {
    pub fn new(mut def: Def) -> Self {
        let mut cvar = Self { def: def.clone(), value: String::new() };
        if let Ok(value) = cvar.normal(&def.default) {
            def.default = value;
        }
        cvar.value.clone_from(&def.default);
        cvar.def = def;
        cvar
    }

    pub fn string(&self) -> &str {
        &self.value
    }
    pub fn float(&self) -> f64 {
        atof(&self.value)
    }
    pub fn int(&self) -> i32 {
        self.float() as i32
    }
    pub fn bool(&self) -> bool {
        self.float() != 0.0
    }
    pub fn has(&self, flag: u32) -> bool {
        self.def.flags & flag != 0
    }

    /// What it would hold after `raw`, or why it does not take that.
    pub fn normal(&self, raw: &str) -> Result<String, String> {
        let d = &self.def;
        if d.kind == Type::String {
            let s: String = raw.chars().take(STRING_MAX).collect();
            if d.strict && !d.values.contains(&s) {
                let all: Vec<_> = d.values.iter().map(|v| format!("\"{v}\"")).collect();
                return Err(format!("{}: \"{s}\" is not one of {}", d.name, all.join(", ")));
            }
            return Ok(s);
        }
        let mut v = atof(raw);
        v = d.min.map_or(v, |m| v.max(m));
        v = d.max.map_or(v, |m| v.min(m));
        Ok(match d.kind {
            Type::Bool => if v != 0.0 { "1" } else { "0" }.into(),
            Type::Int => format_number(v.trunc()),
            _ => format_number(v),
        })
    }

    /// `ConVar::SetValue`: whether it is another value now.
    pub fn set(&mut self, raw: &str) -> Result<bool, String> {
        let v = self.normal(raw)?;
        let changed = v != self.value;
        self.value = v;
        Ok(changed)
    }

    /// What typing the name prints.
    pub fn describe(&self) -> Vec<String> {
        let d = &self.def;
        let bound = |word: &str, v: Option<f64>| v.map_or(String::new(), |v| format!(" {word} {}", format_number(v)));
        let range = [bound("min.", d.min), bound("max.", d.max)].concat();
        let mut lines = vec![format!("\"{}\" = \"{}\" ( def. \"{}\" ){range}", d.name, self.value, d.default)];
        let flags = flag_names(d.flags);
        if !flags.is_empty() {
            lines.push(format!(" {flags}"));
        }
        if !d.help.is_empty() {
            lines.push(format!(" - {}", d.help));
        }
        lines
    }
}
