//! VMT materials (formats/vmt.ts). The types; the parser is to be written.

use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct VmtProxy {
    pub name: String,
    pub params: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Vmt {
    /// Lower case ("lightmappedgeneric").
    pub shader: String,
    /// By lower-cased name ("$basetexture"), values as written.
    pub params: BTreeMap<String, String>,
    pub proxies: Vec<VmtProxy>,
    pub blocks: BTreeMap<String, BTreeMap<String, String>>,
    /// Materials a `patch` included, outermost first.
    pub includes: Vec<String>,
}
