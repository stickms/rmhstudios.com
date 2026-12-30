//! The BSP (formats/bsp.ts, v19 to v21): the types that collision, the renderer and the game read. Arrays of the
//! file's structs are struct-of-arrays, as there. `parse_bsp`, the vis and leaf helpers and static props are to be written.

use crate::keyvalues::BspEntity;
use crate::math::Vec3;

pub const BSP_IDENT: u32 = 0x5053_4256; // 'VBSP'
pub const HEADER_LUMPS: usize = 64;

pub const DISP_SURF_NOPHYSICS_COLL: i32 = 0x2;
pub const DISP_SURF_NOHULL_COLL: i32 = 0x4;
pub const DISP_SURF_NORAY_COLL: i32 = 0x8;

pub const DISPTRI_TAG_SURFACE: u16 = 1 << 0;
pub const DISPTRI_TAG_WALKABLE: u16 = 1 << 1;
pub const DISPTRI_TAG_BUILDABLE: u16 = 1 << 2;
pub const DISPTRI_FLAG_SURFPROP1: u16 = 1 << 3;
pub const DISPTRI_FLAG_SURFPROP2: u16 = 1 << 4;
pub const DISPTRI_TAG_REMOVE: u16 = 1 << 5;

#[derive(Clone, Debug, Default)]
pub struct BspLumpInfo {
    pub offset: i32,
    pub length: i32,
    pub version: i32,
    /// Uncompressed size when the lump is LZMA-compressed, else 0.
    pub uncompressed_size: i32,
}

/// dplane_t, SoA.
#[derive(Clone, Debug, Default)]
pub struct BspPlanes {
    pub count: usize,
    /// xyz per plane.
    pub normal: Vec<f32>,
    pub dist: Vec<f32>,
    /// PLANE_X/Y/Z (0–2) or PLANE_ANYX/Y/Z (3–5).
    pub kind: Vec<i32>,
}

/// dnode_t, SoA. children[2i], children[2i+1]: ≥0 node index, <0 = -(leaf+1).
#[derive(Clone, Debug, Default)]
pub struct BspNodes {
    pub count: usize,
    pub plane_num: Vec<i32>,
    pub children: Vec<i32>,
    pub mins: Vec<i16>,
    pub maxs: Vec<i16>,
    pub first_face: Vec<u16>,
    pub num_faces: Vec<u16>,
    pub area: Vec<i16>,
}

/// dleaf_t (v1) / dleaf_version_0_t (v0), SoA.
#[derive(Clone, Debug, Default)]
pub struct BspLeafs {
    pub count: usize,
    /// Leaf struct version (0 = carries ambient lighting inline, 1 = not).
    pub version: i32,
    pub contents: Vec<i32>,
    pub cluster: Vec<i16>,
    pub area: Vec<i16>,
    pub flags: Vec<u8>,
    pub mins: Vec<i16>,
    pub maxs: Vec<i16>,
    pub first_leaf_face: Vec<u16>,
    pub num_leaf_faces: Vec<u16>,
    pub first_leaf_brush: Vec<u16>,
    pub num_leaf_brushes: Vec<u16>,
    pub leaf_water_data_id: Vec<i16>,
    /// v0 only: CompressedLightCube (6 × ColorRGBExp32 = 24 bytes) per leaf.
    pub ambient_lighting: Option<Vec<u8>>,
}

#[derive(Clone, Debug, Default)]
pub struct BspTexInfo {
    /// [s.xyz, s.offset, t.xyz, t.offset] in texels per world unit.
    pub texture_vecs: Vec<f32>,
    /// Same, in lightmap luxels per world unit.
    pub lightmap_vecs: Vec<f32>,
    /// SURF_* flags.
    pub flags: i32,
    pub tex_data: i32,
}

#[derive(Clone, Debug, Default)]
pub struct BspTexData {
    pub reflectivity: Vec3,
    pub name_string_table_id: i32,
    /// Material name (e.g. "TOOLS/TOOLSNODRAW"), as stored.
    pub name: String,
    pub width: i32,
    pub height: i32,
    pub view_width: i32,
    pub view_height: i32,
}

/// dface_t.
#[derive(Clone, Debug, Default)]
pub struct BspFace {
    /// The face's own plane: in shipped maps the winding is clockwise about this normal whatever `side` says, so it is the facing normal as is.
    pub plane_num: i32,
    /// Which side of its node's plane the face lies on (vbsp bookkeeping).
    pub side: i32,
    pub on_node: i32,
    pub first_edge: i32,
    pub num_edges: i32,
    pub tex_info: i32,
    pub disp_info: i32,
    pub surface_fog_volume_id: i32,
    pub styles: [u8; 4],
    /// Byte offset into the lighting lump, or -1.
    pub light_ofs: i32,
    pub area: i32,
    pub lightmap_texture_mins_in_luxels: [i32; 2],
    pub lightmap_texture_size_in_luxels: [i32; 2],
    pub orig_face: i32,
    pub num_prims: i32,
    pub first_prim_id: i32,
    pub smoothing_groups: i32,
    /// False when the top bit of m_NumPrims disables dynamic shadows.
    pub dynamic_shadows_enabled: bool,
}

#[derive(Clone, Debug, Default)]
pub struct BspModel {
    pub mins: Vec3,
    pub maxs: Vec3,
    pub origin: Vec3,
    pub head_node: i32,
    pub first_face: i32,
    pub num_faces: i32,
}

#[derive(Clone, Debug, Default)]
pub struct BspBrushes {
    pub count: usize,
    pub first_side: Vec<i32>,
    pub num_sides: Vec<i32>,
    pub contents: Vec<i32>,
}

#[derive(Clone, Debug, Default)]
pub struct BspBrushSides {
    pub count: usize,
    pub plane_num: Vec<u16>,
    /// −1 for sides without a texinfo (e.g. some bevels).
    pub tex_info: Vec<i16>,
    /// Not reliable in shipped maps (0 on ordinary sides); displacement brushes are removed by vbsp anyway.
    pub disp_info: Vec<i16>,
    pub bevel: Vec<i16>,
}

#[derive(Clone, Debug, Default)]
pub struct DispSubNeighbor {
    /// 0xffff = none.
    pub neighbor: i32,
    pub orientation: i32,
    pub span: i32,
    pub neighbor_span: i32,
}

#[derive(Clone, Debug, Default)]
pub struct BspDispInfo {
    pub start_position: Vec3,
    pub disp_vert_start: i32,
    pub disp_tri_start: i32,
    pub power: i32,
    /// minTess without the flag bit.
    pub min_tess: i32,
    /// CCoreDispInfo::SURF_* flags, from the high bit of minTess (SURF_NOPHYSICS_COLL 2, SURF_NOHULL_COLL 4, SURF_NORAY_COLL 8).
    pub flags: i32,
    pub smoothing_angle: f64,
    pub contents: i32,
    pub map_face: i32,
    pub lightmap_alpha_start: i32,
    pub lightmap_sample_position_start: i32,
    /// [edge][sub] per NEIGHBOREDGE_* (left, top, right, bottom).
    pub edge_neighbors: Vec<Vec<DispSubNeighbor>>,
    /// Neighbour indices per CORNER_*.
    pub corner_neighbors: Vec<Vec<u16>>,
    pub allowed_verts: Vec<u32>,
}

/// CDispVert, SoA.
#[derive(Clone, Debug, Default)]
pub struct BspDispVerts {
    pub count: usize,
    pub vector: Vec<f32>,
    pub dist: Vec<f32>,
    pub alpha: Vec<f32>,
}

/// dvis_t: per-cluster byte offsets of the compressed PVS / PAS rows (into `data`).
#[derive(Clone, Debug, Default)]
pub struct BspVisibility {
    pub num_clusters: i32,
    /// [cluster*2 + 0] = PVS offset, [cluster*2 + 1] = PAS offset (relative to the lump).
    pub bit_ofs: Vec<i32>,
    /// The raw lump.
    pub data: Vec<u8>,
}

#[derive(Clone, Debug, Default)]
pub struct BspWorldLight {
    pub origin: Vec3,
    pub intensity: Vec3,
    pub normal: Vec3,
    pub cluster: i32,
    /// emittype_t: 0 surface, 1 point, 2 spotlight, 3 skylight, 4 quakelight, 5 skyambient.
    pub kind: i32,
    pub style: i32,
    pub stopdot: f64,
    pub stopdot2: f64,
    pub exponent: f64,
    pub radius: f64,
    pub constant_attn: f64,
    pub linear_attn: f64,
    pub quadratic_attn: f64,
    pub flags: i32,
    pub tex_info: i32,
    pub owner: i32,
}

#[derive(Clone, Debug, Default)]
pub struct BspCubemap {
    pub origin: Vec3,
    /// 0 = default; otherwise 1 << (size - 1).
    pub size: i32,
}

#[derive(Clone, Debug, Default)]
pub struct BspOverlay {
    pub id: i32,
    pub tex_info: i32,
    pub face_count: usize,
    pub render_order: i32,
    pub faces: Vec<i32>,
    pub u: [f64; 2],
    pub v: [f64; 2],
    pub uv_points: [Vec3; 4],
    pub origin: Vec3,
    pub basis_normal: Vec3,
}

/// LUMP_LEAF_AMBIENT_LIGHTING(_HDR) + its index lump.
#[derive(Clone, Debug, Default)]
pub struct BspLeafAmbient {
    /// Per leaf: [ambientSampleCount, firstAmbientSample].
    pub index: Vec<u16>,
    /// Per sample: 24 bytes CompressedLightCube (6 × RGBE).
    pub cubes: Vec<u8>,
    /// Per sample: x, y, z fixed-point fractions of the leaf bounds (0–255).
    pub positions: Vec<u8>,
    pub sample_count: usize,
}

#[derive(Clone, Debug, Default)]
pub struct StaticProp {
    pub origin: Vec3,
    pub angles: Vec3,
    /// Index into `StaticPropsLump.models`.
    pub prop_type: i32,
    pub model: String,
    pub first_leaf: i32,
    pub leaf_count: usize,
    /// SOLID_NONE 0, SOLID_BBOX 2, SOLID_VPHYSICS 6.
    pub solid: i32,
    /// STATIC_PROP_* flags.
    pub flags: i32,
    pub skin: i32,
    pub fade_min_dist: f64,
    pub fade_max_dist: f64,
    pub lighting_origin: Vec3,
    pub forced_fade_scale: f64,
    pub min_dx_level: i32,
    pub max_dx_level: i32,
    pub min_cpu_level: i32,
    pub max_cpu_level: i32,
    pub min_gpu_level: i32,
    pub max_gpu_level: i32,
    /// RGBA 0–255 (v7+ / v8+ layouts); white otherwise.
    pub diffuse_modulation: [u8; 4],
    pub lightmap_res_x: i32,
    pub lightmap_res_y: i32,
    pub uniform_scale: f64,
}

#[derive(Clone, Debug, Default)]
pub struct StaticPropsLump {
    pub version: i32,
    /// Bytes per prop record as found in the file.
    pub record_size: usize,
    pub models: Vec<String>,
    pub leafs: Vec<u16>,
    pub props: Vec<StaticProp>,
}

#[derive(Clone, Debug, Default)]
pub struct BspGameLump {
    pub id: String,
    pub flags: i32,
    pub version: i32,
    pub data: Vec<u8>,
}

#[derive(Clone, Debug, Default)]
pub struct BspFile {
    pub version: i32,
    pub map_revision: i32,
    pub lumps: Vec<BspLumpInfo>,
    pub entities: Vec<BspEntity>,
    /// Raw entity lump text.
    pub entity_text: String,
    pub planes: BspPlanes,
    pub tex_data: Vec<BspTexData>,
    /// LUMP_TEXDATA_STRING_DATA resolved through the table: index = string table id.
    pub tex_data_strings: Vec<String>,
    /// xyz per vertex.
    pub vertexes: Vec<f32>,
    pub visibility: Option<BspVisibility>,
    pub nodes: BspNodes,
    pub tex_info: Vec<BspTexInfo>,
    pub faces: Vec<BspFace>,
    pub faces_hdr: Vec<BspFace>,
    pub original_faces: Vec<BspFace>,
    /// LDR lightmaps (ColorRGBExp32 samples). Decoded lazily on first access.
    pub lighting: Vec<u8>,
    /// HDR lightmaps (ColorRGBExp32 samples). Decoded lazily on first access.
    pub lighting_hdr: Vec<u8>,
    pub leafs: BspLeafs,
    /// v0,v1 vertex indices per edge.
    pub edges: Vec<u16>,
    pub surf_edges: Vec<i32>,
    pub models: Vec<BspModel>,
    pub world_lights: Vec<BspWorldLight>,
    pub world_lights_hdr: Vec<BspWorldLight>,
    pub leaf_faces: Vec<u16>,
    pub leaf_brushes: Vec<u16>,
    pub brushes: BspBrushes,
    pub brush_sides: BspBrushSides,
    pub disp_infos: Vec<BspDispInfo>,
    pub disp_verts: BspDispVerts,
    /// CDispTri tags.
    pub disp_tris: Vec<u16>,
    pub leaf_ambient_ldr: Option<BspLeafAmbient>,
    pub leaf_ambient_hdr: Option<BspLeafAmbient>,
    pub game_lumps: Vec<BspGameLump>,
    pub static_props: Option<StaticPropsLump>,
    /// Raw LUMP_PAKFILE bytes (a zip).
    pub pakfile: Vec<u8>,
    pub cubemaps: Vec<BspCubemap>,
    pub overlays: Vec<BspOverlay>,
    /// u16 per face: string table id of the macro texture, 0xffff = none. Empty if absent.
    pub face_macro_texture_info: Vec<u16>,
    /// LVLFLAGS_* from LUMP_MAP_FLAGS, or 0.
    pub map_flags: i32,
}
