//! The `metadata` widget (`components/toolbox/widgets/metadata.ts`), and what it answers with.

use serde::Deserialize;
use serde::de::DeserializeOwned;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

use super::super::kit::call;
use crate::calc::tool::metadata::fields::Family;
use crate::calc::tool::metadata::session::{Format, Info, Picture, Tags};

/// A file the widget holds.
#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Picked {
    pub id: u32,
    pub name: String,
    pub folder: String,
    pub size: u64,
    pub target: u32,
    #[serde(rename = "inPlace")]
    pub in_place: bool,
    /// In an unpacked archive: which, and where in it.
    pub archive: u32,
    pub entry: usize,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Read {
    pub failed: Option<String>,
    pub unknown: bool,
    pub family: Option<Family>,
    pub info: Info,
    pub tags: Tags,
    pub preview: Option<Picture>,
    pub format: Format,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Opened {
    pub failed: Option<String>,
    pub archive: u32,
    pub name: String,
    pub paths: Vec<String>,
    pub inside: Vec<Picked>,
}

/// A built or rewritten file.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Made {
    pub failed: Option<String>,
    pub out: u32,
    pub size: u64,
    pub info: Info,
    pub tags: Tags,
}

/// A promise's answer.
pub async fn settled(value: Option<JsValue>) -> Option<JsValue> {
    let promise: js_sys::Promise = value?.dyn_into().ok()?;
    JsFuture::from(promise).await.ok()
}

pub fn read<T: DeserializeOwned>(value: &JsValue) -> Option<T> {
    let text = js_sys::JSON::stringify(value).ok()?.as_string()?;
    serde_json::from_str(&text).ok()
}

/// The answer of the widget's `name`; None when it could not be had.
pub async fn ask<T: DeserializeOwned>(lib: &JsValue, name: &str, args: &[JsValue]) -> Option<T> {
    read(&settled(call(lib, name, args)).await?)
}
