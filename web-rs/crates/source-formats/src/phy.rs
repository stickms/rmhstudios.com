//! PHY collision models (formats/phy.ts). The types; the parser is to be written.

use crate::math::Vec3;

#[derive(Clone, Debug, Default)]
pub struct PhyConvex {
    pub bone_index: i32,
    pub vertices: Vec<Vec3>,
    pub indices: Vec<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct PhySolid {
    pub convexes: Vec<PhyConvex>,
}

#[derive(Clone, Debug, Default)]
pub struct PhyFile {
    pub solids: Vec<PhySolid>,
    /// The text block after the solids.
    pub key_data: String,
}
