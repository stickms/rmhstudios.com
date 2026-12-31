//! `sim/net-schema.ts`: what each kind of entity puts on the wire. Ids are explicit and stable. TF2's are
//! generated (`schema_tables.rs`); another game adds its own with [`register`].

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock, RwLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldKind {
    F32,
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    /// Degrees in 8 bits.
    Angle8,
    /// Degrees in 16 bits.
    Angle16,
    /// A world coordinate (SDK bitcoord, 1/32 unit).
    Coord,
    Str,
    Bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field {
    pub name: &'static str,
    pub kind: FieldKind,
    /// Sent to the owning player only.
    pub private: bool,
}

#[derive(Debug)]
pub struct Schema {
    pub id: u32,
    pub kind: &'static str,
    pub fields: Vec<Field>,
    pub has_private: bool,
}

impl Schema {
    pub fn index(&self, name: &str) -> Option<usize> {
        self.fields.iter().position(|f| f.name == name)
    }
}

pub type StaticSchema = (u32, &'static str, &'static [(&'static str, FieldKind, bool)]);

fn build(&(id, kind, fields): &StaticSchema) -> Arc<Schema> {
    let fields: Vec<Field> = fields.iter().map(|&(name, kind, private)| Field { name, kind, private }).collect();
    let has_private = fields.iter().any(|f| f.private);
    Arc::new(Schema { id, kind, fields, has_private })
}

fn registry() -> &'static RwLock<BTreeMap<u32, Arc<Schema>>> {
    static REGISTRY: OnceLock<RwLock<BTreeMap<u32, Arc<Schema>>>> = OnceLock::new();
    REGISTRY.get_or_init(|| RwLock::new(super::schema_tables::SCHEMAS.iter().map(|s| (s.0, build(s))).collect()))
}

/// Registers a net type (ids 512 to 575 are Counter-Strike's). Registering the same type again is fine.
pub fn register(schema: &StaticSchema) -> Result<Arc<Schema>, String> {
    let mut all = registry().write().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(existing) = all.get(&schema.0) {
        if existing.kind == schema.1 {
            return Ok(existing.clone());
        }
        return Err(format!("net schema id {} already used by \"{}\"", schema.0, existing.kind));
    }
    if all.values().any(|s| s.kind == schema.1) {
        return Err(format!("net schema type \"{}\" already registered", schema.1));
    }
    let built = build(schema);
    all.insert(schema.0, built.clone());
    Ok(built)
}

pub fn by_id(id: u32) -> Option<Arc<Schema>> {
    registry().read().unwrap_or_else(std::sync::PoisonError::into_inner).get(&id).cloned()
}

pub fn by_type(kind: &str) -> Option<Arc<Schema>> {
    registry().read().unwrap_or_else(std::sync::PoisonError::into_inner).values().find(|s| s.kind == kind).cloned()
}

pub const NET_ENTITY: u32 = 1;
pub const NET_BRUSH: u32 = 2;
pub const NET_PROJECTILE: u32 = 3;
pub const NET_PICKUP: u32 = 4;
pub const NET_PLAYER: u32 = 5;
pub const NET_WEAPON: u32 = 6;
pub const NET_OBJECT: u32 = 7;
pub const NET_RULES: u32 = 8;
