//! `sim/items/attributes.ts`: the econ attribute system, as far as the simulation reads it. A base value
//! goes through every attribute of a class on an item and the items that provide to it.

use crate::game::v::js;

/// SDK: ApplyAttribute.
pub fn apply_attribute_op(value: f64, op: i32, modifier: f64) -> f64 {
    match op {
        0 => value * modifier,
        1 => value + modifier,
        2 => modifier,
        3 => f64::from(js::to_int32(value) | js::to_int32(modifier)),
        _ => value,
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Attribute {
    /// The attribute class.
    pub class: String,
    pub value: f64,
    pub op: i32,
}

/// One item's attributes, in schema order.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AttributeSet {
    pub all: Vec<Attribute>,
    /// The item it came from (worn items: the demo shield, the Razorback), '' when unknown.
    #[serde(default)]
    pub item_class: String,
    #[serde(default)]
    pub defindex: i32,
}

impl AttributeSet {
    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    pub fn apply(&self, class: &str, mut value: f64) -> f64 {
        for a in &self.all {
            if a.class == class {
                value = apply_attribute_op(value, a.op, a.value);
            }
        }
        value
    }
}

/// CALL_ATTRIB_HOOK_INT: halves go to the even neighbour (RoundFloatToInt on a float).
pub fn hook_int(value: f64) -> f64 {
    let f = js::fround(value);
    let r = js::round(f);
    if r - f == 0.5 && js::to_int32(r) & 1 != 0 { r - 1.0 } else { r }
}
