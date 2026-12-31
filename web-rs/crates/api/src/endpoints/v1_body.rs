//! What the bodies of `/api/v1`'s writes are refused with, word for word: the routes answer the first issue's message of
//! their Zod schema. Zod says the fields' issues in the order of the schema, then the keys it does not know, then what
//! the object as a whole refines.

use crate::developer::Dev;
use crate::fail::Fail;
use crate::js::{self, Json};
use crate::reply::Reply;

pub type Said = String;

pub fn invalid(dev: &Dev, message: &str) -> Result<Reply, Fail> {
    Ok(dev.error_as("invalid_request", message, 400))
}

/// The value, or the schema's refusal as the answer (which the last argument dresses).
macro_rules! said {
    ($dev:expr, $value:expr) => {
        match $value {
            Ok(value) => value,
            Err(why) => return crate::endpoints::v1_body::invalid(&$dev, &why),
        }
    };
    ($dev:expr, $value:expr, $dress:path) => {
        match $value {
            Ok(value) => value,
            Err(why) => return Ok($dress(crate::endpoints::v1_body::invalid(&$dev, &why)?)),
        }
    };
}
pub(crate) use said;

fn kind_of(value: Option<&Json>) -> &'static str {
    match value {
        None => "undefined",
        Some(Json::Null) => "null",
        Some(Json::Bool(_)) => "boolean",
        Some(Json::Number(n)) if n.is_infinite() => "Infinity",
        Some(Json::Number(_)) => "number",
        Some(Json::String(_)) => "string",
        Some(Json::Array(_)) => "array",
        Some(Json::Object(_)) => "object",
    }
}

pub fn expected(kind: &str, got: Option<&Json>) -> Said {
    format!("Invalid input: expected {kind}, received {}", kind_of(got))
}

/// `z.object`: an object's fields.
#[derive(Clone, Copy)]
pub struct Fields<'a>(pub &'a [(String, Json)]);

pub fn object(value: &Json) -> Result<Fields<'_>, Said> {
    value.as_object().map(Fields).ok_or_else(|| expected("object", Some(value)))
}

impl<'a> Fields<'a> {
    pub fn get(self, name: &str) -> Option<&'a Json> {
        self.0.iter().rev().find(|(known, _)| known == name).map(|(_, value)| value)
    }

    /// The issue of `.strict()`, said after those of the fields.
    pub fn only(self, names: &[&str]) -> Result<(), Said> {
        let unknown: Vec<String> = self
            .0
            .iter()
            .filter(|(name, _)| !names.contains(&name.as_str()))
            .map(|(name, _)| format!("\"{name}\""))
            .collect();
        match unknown.len() {
            0 => Ok(()),
            1 => Err(format!("Unrecognized key: {}", unknown[0])),
            _ => Err(format!("Unrecognized keys: {}", unknown.join(", "))),
        }
    }
}

pub fn string(value: Option<&Json>) -> Result<&str, Said> {
    value.and_then(Json::as_str).ok_or_else(|| expected("string", value))
}

pub fn boolean(value: Option<&Json>) -> Result<bool, Said> {
    value.and_then(Json::as_bool).ok_or_else(|| expected("boolean", value))
}

pub fn array(value: Option<&Json>) -> Result<&[Json], Said> {
    value.and_then(Json::as_array).ok_or_else(|| expected("array", value))
}

pub fn at_most(text: &str, most: usize) -> Result<&str, Said> {
    if js::points(text) > most {
        return Err(format!("Too big: expected string to have <={most} characters"));
    }
    Ok(text)
}

pub fn at_least(text: &str, least: usize) -> Result<&str, Said> {
    if js::points(text) < least {
        return Err(format!("Too small: expected string to have >={least} characters"));
    }
    Ok(text)
}

pub fn one_of(value: Option<&Json>, names: &[&'static str]) -> Result<&'static str, Said> {
    value
        .and_then(Json::as_str)
        .and_then(|given| names.iter().find(|name| **name == given).copied())
        .ok_or_else(|| crate::developer_input::no_option(names))
}

/// A part of the address: `z.string().min(1).max(most)`, which a route never gives empty.
pub fn path<'a>(dev: &'a Dev, name: &str, most: usize) -> Result<&'a str, Said> {
    at_most(at_least(dev.param(name), 1)?, most)
}
