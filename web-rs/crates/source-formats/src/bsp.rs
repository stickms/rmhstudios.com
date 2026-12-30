//! The BSP (formats/bsp.ts, v19 to v21): the types that collision, the renderer and the game read. Arrays of the
//! file's structs are struct-of-arrays, as there. TF2 ships v20, CS:GO v21. Any lump may be LZMA-compressed, and
//! game lumps one by one. CS:GO's v21 differs in leafs (v1), static props (v10/v11), dworldlight_t (100 bytes)
//! and a brush side's last short (`byte bevel, byte thin`).
//!
//! The parser checks what it reads, not what the numbers in it point at: a node may name a plane that is not
//! there. The helpers here hold such a map without panicking; other readers have to as well.

use std::borrow::Cow;

use crate::binary::{
    BinaryReader, Result, decode_text, err, f32_array, i32_array, latin1, read_cstring, subarray, u16_array, u32_at,
};
use crate::keyvalues::{BspEntity, parse_entity_lump};
use crate::lzma::{decode_valve_lzma, is_valve_lzma};
use crate::math::{Vec3, vec3};
use crate::zip::{ZipArchive, parse_zip};

pub const BSP_IDENT: u32 = 0x5053_4256; // 'VBSP'
pub const HEADER_LUMPS: usize = 64;

/// Lump numbers.
pub mod lump {
    pub const ENTITIES: usize = 0;
    pub const PLANES: usize = 1;
    pub const TEXDATA: usize = 2;
    pub const VERTEXES: usize = 3;
    pub const VISIBILITY: usize = 4;
    pub const NODES: usize = 5;
    pub const TEXINFO: usize = 6;
    pub const FACES: usize = 7;
    pub const LIGHTING: usize = 8;
    pub const OCCLUSION: usize = 9;
    pub const LEAFS: usize = 10;
    pub const FACEIDS: usize = 11;
    pub const EDGES: usize = 12;
    pub const SURFEDGES: usize = 13;
    pub const MODELS: usize = 14;
    pub const WORLDLIGHTS: usize = 15;
    pub const LEAFFACES: usize = 16;
    pub const LEAFBRUSHES: usize = 17;
    pub const BRUSHES: usize = 18;
    pub const BRUSHSIDES: usize = 19;
    pub const AREAS: usize = 20;
    pub const AREAPORTALS: usize = 21;
    pub const DISPINFO: usize = 26;
    pub const ORIGINALFACES: usize = 27;
    pub const PHYSDISP: usize = 28;
    pub const PHYSCOLLIDE: usize = 29;
    pub const VERTNORMALS: usize = 30;
    pub const VERTNORMALINDICES: usize = 31;
    pub const DISP_LIGHTMAP_ALPHAS: usize = 32;
    pub const DISP_VERTS: usize = 33;
    pub const DISP_LIGHTMAP_SAMPLE_POSITIONS: usize = 34;
    pub const GAME_LUMP: usize = 35;
    pub const LEAFWATERDATA: usize = 36;
    pub const PRIMITIVES: usize = 37;
    pub const PRIMVERTS: usize = 38;
    pub const PRIMINDICES: usize = 39;
    pub const PAKFILE: usize = 40;
    pub const CLIPPORTALVERTS: usize = 41;
    pub const CUBEMAPS: usize = 42;
    pub const TEXDATA_STRING_DATA: usize = 43;
    pub const TEXDATA_STRING_TABLE: usize = 44;
    pub const OVERLAYS: usize = 45;
    pub const LEAFMINDISTTOWATER: usize = 46;
    pub const FACE_MACRO_TEXTURE_INFO: usize = 47;
    pub const DISP_TRIS: usize = 48;
    pub const PHYSCOLLIDESURFACE: usize = 49;
    pub const WATEROVERLAYS: usize = 50;
    pub const LEAF_AMBIENT_INDEX_HDR: usize = 51;
    pub const LEAF_AMBIENT_INDEX: usize = 52;
    pub const LIGHTING_HDR: usize = 53;
    pub const WORLDLIGHTS_HDR: usize = 54;
    pub const LEAF_AMBIENT_LIGHTING_HDR: usize = 55;
    pub const LEAF_AMBIENT_LIGHTING: usize = 56;
    pub const XZIPPAKFILE: usize = 57;
    pub const FACES_HDR: usize = 58;
    pub const MAP_FLAGS: usize = 59;
    pub const OVERLAY_FADES: usize = 60;
}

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
    /// The face's surface in square units.
    pub area: f64,
    pub lightmap_texture_mins_in_luxels: [i32; 2],
    pub lightmap_texture_size_in_luxels: [i32; 2],
    pub orig_face: i32,
    pub num_prims: i32,
    pub first_prim_id: i32,
    pub smoothing_groups: u32,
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
    pub flags: u32,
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
    pub map_flags: u32,
}

// --- reading ----------------------------------------------------------------

/// The bytes of a lump, decompressed. A lump that is not within the file is empty.
pub fn lump_bytes<'a>(bytes: &'a [u8], info: &BspLumpInfo) -> Result<Cow<'a, [u8]>> {
    let (Ok(offset), Ok(length)) = (usize::try_from(info.offset), usize::try_from(info.length)) else {
        return Ok(Cow::Borrowed(&[]));
    };
    let Some(raw) = offset.checked_add(length).and_then(|end| bytes.get(offset..end)) else {
        return Ok(Cow::Borrowed(&[]));
    };
    if info.uncompressed_size != 0 && is_valve_lzma(raw) {
        return Ok(Cow::Owned(decode_valve_lzma(raw)?));
    }
    Ok(Cow::Borrowed(raw))
}

fn records<'a, T>(b: &'a [u8], size: usize, read: impl Fn(&mut BinaryReader<'a>) -> Result<T>) -> Result<Vec<T>> {
    b.chunks_exact(size).map(|c| read(&mut BinaryReader::new(c, 0))).collect()
}

fn triple_i16(r: &mut BinaryReader, out: &mut Vec<i16>) -> Result<()> {
    for _ in 0..3 {
        out.push(r.i16()?);
    }
    Ok(())
}

fn read_planes(b: &[u8]) -> Result<BspPlanes> {
    let mut p = BspPlanes { count: b.len() / 20, ..BspPlanes::default() };
    for c in b.as_chunks::<20>().0 {
        let mut r = BinaryReader::new(c, 0);
        for _ in 0..3 {
            p.normal.push(r.f32()?);
        }
        p.dist.push(r.f32()?);
        p.kind.push(r.i32()?);
    }
    Ok(p)
}

fn read_nodes(b: &[u8]) -> Result<BspNodes> {
    let mut n = BspNodes { count: b.len() / 32, ..BspNodes::default() };
    for c in b.as_chunks::<32>().0 {
        let mut r = BinaryReader::new(c, 0);
        n.plane_num.push(r.i32()?);
        n.children.push(r.i32()?);
        n.children.push(r.i32()?);
        triple_i16(&mut r, &mut n.mins)?;
        triple_i16(&mut r, &mut n.maxs)?;
        n.first_face.push(r.u16()?);
        n.num_faces.push(r.u16()?);
        n.area.push(r.i16()?);
    }
    Ok(n)
}

fn read_leafs(b: &[u8], lump_version: i32, bsp_version: i32) -> Result<BspLeafs> {
    // Version 0 leafs (BSP 19 and some 20) carry a 24-byte ambient cube: 56 bytes; v1 is 32.
    let mut version = lump_version;
    if version != 0 && version != 1 {
        version = if bsp_version <= 19 { 0 } else { 1 };
    }
    if b.len().is_multiple_of(56) && !b.len().is_multiple_of(32) {
        version = 0;
    }
    if b.len().is_multiple_of(32) && !b.len().is_multiple_of(56) {
        version = 1;
    }
    let size = if version == 0 { 56 } else { 32 };
    let mut ambient = Vec::new();
    let mut l = BspLeafs { count: b.len() / size, version, ..BspLeafs::default() };
    for c in b.chunks_exact(size) {
        let mut r = BinaryReader::new(c, 0);
        l.contents.push(r.i32()?);
        l.cluster.push(r.i16()?);
        let area_flags = r.u16()?;
        l.area.push((area_flags & 0x1ff) as i16);
        l.flags.push((area_flags >> 9) as u8);
        triple_i16(&mut r, &mut l.mins)?;
        triple_i16(&mut r, &mut l.maxs)?;
        l.first_leaf_face.push(r.u16()?);
        l.num_leaf_faces.push(r.u16()?);
        l.first_leaf_brush.push(r.u16()?);
        l.num_leaf_brushes.push(r.u16()?);
        l.leaf_water_data_id.push(r.i16()?);
        if version == 0 {
            ambient.extend_from_slice(r.take(24)?);
        }
    }
    l.ambient_lighting = (version == 0).then_some(ambient);
    Ok(l)
}

fn read_tex_info(b: &[u8]) -> Result<Vec<BspTexInfo>> {
    records(b, 72, |r| {
        let mut texture_vecs = Vec::with_capacity(8);
        let mut lightmap_vecs = Vec::with_capacity(8);
        for _ in 0..8 {
            texture_vecs.push(r.f32()?);
        }
        for _ in 0..8 {
            lightmap_vecs.push(r.f32()?);
        }
        Ok(BspTexInfo { texture_vecs, lightmap_vecs, flags: r.i32()?, tex_data: r.i32()? })
    })
}

/// The names may not add up to more than this: every one may point at the start of one long run.
const MAX_STRINGS: usize = 1 << 24;

fn read_tex_data_strings(data: &[u8], table: &[u8]) -> Result<Vec<String>> {
    let mut total = 0;
    i32_array(table)
        .into_iter()
        .map(|ofs| {
            let s = match usize::try_from(ofs) {
                // TEXTURE_NAME_LENGTH is 128.
                Ok(o) if o < data.len() => read_cstring(data, o, 1024),
                _ => String::new(),
            };
            total += s.len() + 1;
            if total > MAX_STRINGS {
                return err("bsp: material names too long");
            }
            Ok(s)
        })
        .collect()
}

fn read_tex_data(b: &[u8], strings: &[String]) -> Result<Vec<BspTexData>> {
    records(b, 32, |r| {
        let reflectivity = r.vec3()?;
        let id = r.i32()?;
        let name = usize::try_from(id).ok().and_then(|i| strings.get(i)).cloned().unwrap_or_default();
        Ok(BspTexData {
            reflectivity,
            name_string_table_id: id,
            name,
            width: r.i32()?,
            height: r.i32()?,
            view_width: r.i32()?,
            view_height: r.i32()?,
        })
    })
}

fn read_faces(b: &[u8]) -> Result<Vec<BspFace>> {
    records(b, 56, |r| {
        let plane_num = r.u16()? as i32;
        let side = r.u8()? as i32;
        let on_node = r.u8()? as i32;
        let first_edge = r.i32()?;
        let num_edges = r.i16()? as i32;
        let tex_info = r.i16()? as i32;
        let disp_info = r.i16()? as i32;
        let surface_fog_volume_id = r.i16()? as i32;
        let styles = [r.u8()?, r.u8()?, r.u8()?, r.u8()?];
        let light_ofs = r.i32()?;
        let area = r.f32()?;
        let lightmap_texture_mins_in_luxels = [r.i32()?, r.i32()?];
        let lightmap_texture_size_in_luxels = [r.i32()?, r.i32()?];
        let orig_face = r.i32()?;
        let num_prims = r.u16()?;
        let first_prim_id = r.u16()? as i32;
        let smoothing_groups = r.u32()?;
        Ok(BspFace {
            plane_num,
            side,
            on_node,
            first_edge,
            num_edges,
            tex_info,
            disp_info,
            surface_fog_volume_id,
            styles,
            light_ofs,
            area: area as f64,
            lightmap_texture_mins_in_luxels,
            lightmap_texture_size_in_luxels,
            orig_face,
            num_prims: (num_prims & 0x7fff) as i32,
            first_prim_id,
            smoothing_groups,
            dynamic_shadows_enabled: num_prims & 0x8000 == 0,
        })
    })
}

fn read_models(b: &[u8]) -> Result<Vec<BspModel>> {
    records(b, 48, |r| {
        Ok(BspModel {
            mins: r.vec3()?,
            maxs: r.vec3()?,
            origin: r.vec3()?,
            head_node: r.i32()?,
            first_face: r.i32()?,
            num_faces: r.i32()?,
        })
    })
}

/// dworldlight_t: lump version 0 is 88 bytes; version 1 (BSP v21) adds `shadow_cast_offset` after `normal`
/// (100). The lump's length is checked too, so a mislabelled lump still parses.
pub fn read_world_lights(b: &[u8], lump_version: i32) -> Result<Vec<BspWorldLight>> {
    let mut size = if lump_version >= 1 { 100 } else { 88 };
    if !b.len().is_multiple_of(size) {
        if b.len().is_multiple_of(100) && !b.len().is_multiple_of(88) {
            size = 100;
        } else if b.len().is_multiple_of(88) && !b.len().is_multiple_of(100) {
            size = 88;
        }
    }
    records(b, size, |r| {
        let origin = r.vec3()?;
        let intensity = r.vec3()?;
        let normal = r.vec3()?;
        if size == 100 {
            r.skip(12);
        }
        Ok(BspWorldLight {
            origin,
            intensity,
            normal,
            cluster: r.i32()?,
            kind: r.i32()?,
            style: r.i32()?,
            stopdot: r.f32()? as f64,
            stopdot2: r.f32()? as f64,
            exponent: r.f32()? as f64,
            radius: r.f32()? as f64,
            constant_attn: r.f32()? as f64,
            linear_attn: r.f32()? as f64,
            quadratic_attn: r.f32()? as f64,
            flags: r.i32()?,
            tex_info: r.i32()?,
            owner: r.i32()?,
        })
    })
}

fn read_brushes(b: &[u8]) -> Result<BspBrushes> {
    let mut out = BspBrushes { count: b.len() / 12, ..BspBrushes::default() };
    for c in b.as_chunks::<12>().0 {
        let mut r = BinaryReader::new(c, 0);
        out.first_side.push(r.i32()?);
        out.num_sides.push(r.i32()?);
        out.contents.push(r.i32()?);
    }
    Ok(out)
}

/// dbrushside_t. v19/v20: `short bevel`; v21: `byte bevel; byte thin`, where a short would make a thin side look
/// like a bevel.
pub fn read_brush_sides(b: &[u8], bsp_version: i32) -> Result<BspBrushSides> {
    let mut out = BspBrushSides { count: b.len() / 8, ..BspBrushSides::default() };
    for c in b.as_chunks::<8>().0 {
        let mut r = BinaryReader::new(c, 0);
        out.plane_num.push(r.u16()?);
        out.tex_info.push(r.i16()?);
        out.disp_info.push(r.i16()?);
        out.bevel.push(if bsp_version >= 21 { r.u8()? as i16 } else { r.i16()? });
    }
    Ok(out)
}

fn read_disp_infos(b: &[u8]) -> Result<Vec<BspDispInfo>> {
    records(b, 176, |r| {
        let start_position = r.vec3()?;
        let disp_vert_start = r.i32()?;
        let disp_tri_start = r.i32()?;
        let power = r.i32()?;
        let min_tess = r.u32()?;
        let smoothing_angle = r.f32()? as f64;
        let contents = r.i32()?;
        let map_face = r.u16()? as i32;
        r.skip(2); // alignment
        let lightmap_alpha_start = r.i32()?;
        let lightmap_sample_position_start = r.i32()?;
        let mut edge_neighbors = Vec::with_capacity(4);
        for _ in 0..4 {
            let mut subs = Vec::with_capacity(2);
            for _ in 0..2 {
                let neighbor = r.u16()? as i32;
                let orientation = r.u8()? as i32;
                let span = r.u8()? as i32;
                let neighbor_span = r.u8()? as i32;
                r.skip(1);
                subs.push(DispSubNeighbor { neighbor, orientation, span, neighbor_span });
            }
            edge_neighbors.push(subs);
        }
        let mut corner_neighbors = Vec::with_capacity(4);
        for _ in 0..4 {
            let ids = [r.u16()?, r.u16()?, r.u16()?, r.u16()?];
            let n = r.u8()? as usize;
            r.skip(1);
            corner_neighbors.push(ids[..n.min(4)].to_vec());
        }
        let mut allowed_verts = Vec::with_capacity(10);
        for _ in 0..10 {
            allowed_verts.push(r.u32()?);
        }
        // The high bit of minTess marks it as flags.
        let has_flags = min_tess & 0x8000_0000 != 0;
        Ok(BspDispInfo {
            start_position,
            disp_vert_start,
            disp_tri_start,
            power,
            min_tess: if has_flags { 0 } else { min_tess as i32 },
            flags: if has_flags { (min_tess & 0x7fff_ffff) as i32 } else { 0 },
            smoothing_angle,
            contents,
            map_face,
            lightmap_alpha_start,
            lightmap_sample_position_start,
            edge_neighbors,
            corner_neighbors,
            allowed_verts,
        })
    })
}

fn read_disp_verts(b: &[u8]) -> Result<BspDispVerts> {
    let mut out = BspDispVerts { count: b.len() / 20, ..BspDispVerts::default() };
    for c in b.as_chunks::<20>().0 {
        let mut r = BinaryReader::new(c, 0);
        for _ in 0..3 {
            out.vector.push(r.f32()?);
        }
        out.dist.push(r.f32()?);
        out.alpha.push(r.f32()?);
    }
    Ok(out)
}

fn read_visibility(b: &[u8]) -> Option<BspVisibility> {
    let num_clusters = u32_at(b, 0).ok()? as i32;
    let n = usize::try_from(num_clusters).ok().filter(|&n| n > 0)?;
    let table = b.get(4..n.checked_mul(8)?.checked_add(4)?)?;
    Some(BspVisibility { num_clusters, bit_ofs: i32_array(table), data: b.to_vec() })
}

/// One cluster's PVS (`kind` 0) or PAS (1) row as `num_clusters` bits; zero bytes are run-length coded. A
/// cluster outside the map sees everything.
pub fn decompress_vis(vis: &BspVisibility, cluster: i32, kind: usize) -> Vec<u8> {
    let row_bytes = (vis.num_clusters.max(0) as usize).div_ceil(8);
    if cluster < 0 || cluster >= vis.num_clusters {
        return vec![0xff; row_bytes];
    }
    let mut row = vec![0; row_bytes];
    let at = vis.bit_ofs.get(cluster as usize * 2 + kind).and_then(|&o| usize::try_from(o).ok());
    let Some(mut at) = at else { return row };
    let d = &vis.data;
    let mut o = 0;
    while o < row_bytes && at < d.len() {
        let c = d[at];
        at += 1;
        if c != 0 {
            row[o] = c;
            o += 1;
            continue;
        }
        let run = d.get(at).copied().unwrap_or(0);
        at += 1;
        o = o.saturating_add(run as usize).min(row_bytes);
    }
    row
}

/// Whether `other` is in a row from [`decompress_vis`].
pub fn vis_test(row: &[u8], other: i32) -> bool {
    other < 0 || row.get(other as usize >> 3).is_some_and(|b| b & (1 << (other & 7)) != 0)
}

fn read_cubemaps(b: &[u8]) -> Result<Vec<BspCubemap>> {
    records(b, 16, |r| {
        let origin = vec3(r.i32()? as f64, r.i32()? as f64, r.i32()? as f64);
        Ok(BspCubemap { origin, size: r.u8()? as i32 })
    })
}

fn read_overlays(b: &[u8]) -> Result<Vec<BspOverlay>> {
    records(b, 352, |r| {
        let id = r.i32()?;
        let tex_info = r.i16()? as i32;
        let fc = r.u16()?;
        let face_count = (fc & 0x3fff) as usize;
        let mut faces = Vec::new();
        for k in 0..64 {
            let f = r.i32()?;
            if k < face_count {
                faces.push(f);
            }
        }
        let u = [r.f32()? as f64, r.f32()? as f64];
        let v = [r.f32()? as f64, r.f32()? as f64];
        let uv_points = [r.vec3()?, r.vec3()?, r.vec3()?, r.vec3()?];
        Ok(BspOverlay {
            id,
            tex_info,
            face_count,
            render_order: (fc >> 14) as i32,
            faces,
            u,
            v,
            uv_points,
            origin: r.vec3()?,
            basis_normal: r.vec3()?,
        })
    })
}

fn read_leaf_ambient(index: &[u8], lighting: &[u8]) -> Option<BspLeafAmbient> {
    if index.is_empty() || lighting.is_empty() {
        return None;
    }
    let mut out = BspLeafAmbient { index: u16_array(index), sample_count: lighting.len() / 28, ..Default::default() };
    for c in lighting.as_chunks::<28>().0 {
        out.cubes.extend_from_slice(&c[..24]);
        out.positions.extend_from_slice(&c[24..27]);
    }
    Some(out)
}

/// ColorRGBExp32 to linear float RGB; zero when `offset` is past the data.
pub fn rgb_exp32_to_linear(src: &[u8], offset: usize) -> Vec3 {
    let Some(c) = offset.checked_add(4).and_then(|end| src.get(offset..end)) else { return Vec3::ZERO };
    let scale = libm::scalbn(1.0, (c[3] as i8) as i32) / 255.0;
    vec3(c[0] as f64 * scale, c[1] as f64 * scale, c[2] as f64 * scale)
}

/// More than any map has (props, collision, detail, ...).
const MAX_GAME_LUMPS: i32 = 64;

fn read_game_lumps(bytes: &[u8], info: &BspLumpInfo) -> Result<Vec<BspGameLump>> {
    let (Ok(offset), Ok(length)) = (usize::try_from(info.offset), usize::try_from(info.length)) else {
        return Ok(Vec::new());
    };
    if length < 4 {
        return Ok(Vec::new());
    }
    let head = subarray(bytes, offset, offset.saturating_add(length));
    let count = u32_at(head, 0)? as i32;
    if count > MAX_GAME_LUMPS {
        return err("bsp: too many game lumps");
    }
    struct Entry {
        id: u32,
        flags: u16,
        version: u16,
        ofs: i32,
        len: i32,
    }
    let mut dir = Vec::new();
    for c in head[4..].as_chunks::<16>().0.iter().take(count.max(0) as usize) {
        let mut r = BinaryReader::new(c, 0);
        dir.push(Entry { id: r.u32()?, flags: r.u16()?, version: r.u16()?, ofs: r.i32()?, len: r.i32()? });
    }
    let mut out = Vec::new();
    for (i, g) in dir.iter().enumerate() {
        if g.id == 0 {
            continue; // the dummy entry that ends compressed maps
        }
        let at = usize::try_from(g.ofs).unwrap_or(usize::MAX);
        let data = if g.flags & 1 != 0 {
            // Compressed: `len` is the size unpacked; the stored bytes run to the next entry's offset.
            let next = dir[i + 1..].iter().find(|d| d.ofs > g.ofs);
            let end = next.map_or(offset.saturating_add(length), |n| n.ofs as usize);
            let raw = subarray(bytes, at, end);
            if g.len > 0 && is_valve_lzma(raw) { decode_valve_lzma(raw)? } else { Vec::new() }
        } else {
            let end = at.saturating_add(usize::try_from(g.len).unwrap_or(0));
            subarray(bytes, at, end).to_vec()
        };
        out.push(BspGameLump {
            id: latin1(&g.id.to_be_bytes()),
            flags: g.flags as i32,
            version: g.version as i32,
            data,
        });
    }
    Ok(out)
}

/// GAMELUMP_STATIC_PROPS, versions 4 to 11. The record size comes from the lump (it differs between branches
/// that share a version number), and fields are read by version with that size as the tie-breaker. `Ok(None)`
/// for a lump too short to be one.
pub fn parse_static_props(data: &[u8], version: i32) -> Result<Option<StaticPropsLump>> {
    if data.len() < 12 {
        return Ok(None);
    }
    let mut r = BinaryReader::new(data, 0);
    let n_dict = r.i32()?.max(0) as usize;
    if n_dict > r.remaining() / 128 {
        return err("bsp: static prop dictionary past the lump");
    }
    let models: Vec<String> = (0..n_dict).map(|_| r.fixed_string(128)).collect();
    let n_leafs = usize::try_from(r.i32()?).or_else(|_| err("bsp: static prop leaf count"))?;
    let leafs = u16_array(r.take(n_leafs.saturating_mul(2))?);
    let n_props = r.i32()?;
    let mut lump = StaticPropsLump { version, record_size: 0, models, leafs, props: Vec::new() };
    let Ok(n_props) = usize::try_from(n_props) else { return Ok(Some(lump)) };
    if n_props == 0 {
        return Ok(Some(lump));
    }
    let record_size = r.remaining() / n_props;
    if record_size == 0 {
        return err("bsp: more static props than the lump holds");
    }
    lump.record_size = record_size;
    for _ in 0..n_props {
        let base = r.offset;
        let origin = r.vec3()?;
        let angles = r.vec3()?;
        let prop_type = r.u16()? as usize;
        let first_leaf = r.u16()? as i32;
        let leaf_count = r.u16()? as usize;
        let solid = r.u8()? as i32;
        // u8 flags in v4 to v9 and CS:GO's v10; padding in the SDK 2013 v10 layout.
        let mut flags = r.u8()? as u32;
        let skin = r.i32()?;
        let fade_min_dist = r.f32()? as f64;
        let fade_max_dist = r.f32()? as f64;
        let lighting_origin = r.vec3()?; // ends at 56
        let mut p = StaticProp {
            origin,
            angles,
            prop_type: prop_type as i32,
            model: lump.models.get(prop_type).cloned().unwrap_or_default(),
            first_leaf,
            leaf_count,
            solid,
            flags: 0,
            skin,
            fade_min_dist,
            fade_max_dist,
            lighting_origin,
            forced_fade_scale: 1.0,
            diffuse_modulation: [255; 4],
            uniform_scale: 1.0,
            ..StaticProp::default()
        };
        if version >= 5 && record_size >= 60 {
            p.forced_fade_scale = r.f32()? as f64;
        }
        let sdk2013 = version == 10 && record_size == 72;
        if version == 6 || version == 7 || sdk2013 {
            if record_size >= 64 {
                p.min_dx_level = r.u16()? as i32;
                p.max_dx_level = r.u16()? as i32;
            }
        } else if version >= 8 && record_size >= 64 {
            p.min_cpu_level = r.u8()? as i32;
            p.max_cpu_level = r.u8()? as i32;
            p.min_gpu_level = r.u8()? as i32;
            p.max_gpu_level = r.u8()? as i32;
        }
        let fits = |r: &BinaryReader| r.offset - base + 4 <= record_size;
        if sdk2013 {
            // TF2's StaticPropLump_t: u32 flags, then the lightmap resolution.
            flags = r.u32()?;
            p.lightmap_res_x = r.u16()? as i32;
            p.lightmap_res_y = r.u16()? as i32;
        } else if version >= 7 && fits(&r) {
            p.diffuse_modulation = [r.u8()?, r.u8()?, r.u8()?, r.u8()?];
            if version >= 9 && fits(&r) {
                r.skip(4); // bDisableX360 and padding
            }
            if version >= 10 && fits(&r) {
                flags |= r.u32()? << 8; // FlagsEx
            }
            if version >= 11 && fits(&r) {
                p.uniform_scale = r.f32()? as f64;
            }
        }
        p.flags = flags;
        r.offset = base + record_size;
        lump.props.push(p);
    }
    Ok(Some(lump))
}

/// Parses a whole BSP.
pub fn parse_bsp(bytes: &[u8]) -> Result<BspFile> {
    parse(bytes, true)
}

/// The same without the lightmaps, which are most of the unpacking and which only a renderer needs.
pub fn parse_bsp_without_lighting(bytes: &[u8]) -> Result<BspFile> {
    parse(bytes, false)
}

fn parse(bytes: &[u8], lighting: bool) -> Result<BspFile> {
    if bytes.len() < 8 + HEADER_LUMPS * 16 + 4 || u32_at(bytes, 0)? != BSP_IDENT {
        return err("bsp: not a VBSP file");
    }
    let mut r = BinaryReader::new(bytes, 4);
    let version = r.i32()?;
    if !(19..=21).contains(&version) {
        return err(format!("bsp: unsupported version {version}"));
    }
    let mut lumps = Vec::with_capacity(HEADER_LUMPS);
    for _ in 0..HEADER_LUMPS {
        lumps.push(BspLumpInfo { offset: r.i32()?, length: r.i32()?, version: r.i32()?, uncompressed_size: r.i32()? });
    }
    let map_revision = r.i32()?;
    let l = |i: usize| lump_bytes(bytes, &lumps[i]);

    let entity_text = decode_text(&l(lump::ENTITIES)?).trim_end_matches('\0').to_string();
    let tex_data_strings = read_tex_data_strings(&l(lump::TEXDATA_STRING_DATA)?, &l(lump::TEXDATA_STRING_TABLE)?)?;
    let game_lumps = read_game_lumps(bytes, &lumps[lump::GAME_LUMP])?;
    let static_props = match game_lumps.iter().find(|g| g.id == "sprp") {
        Some(g) => parse_static_props(&g.data, g.version)?,
        None => None,
    };
    let lights = |i: usize| read_world_lights(&l(i)?, lumps[i].version);
    let ambient = |index: usize, data: usize| Ok(read_leaf_ambient(&l(index)?, &l(data)?));
    let kept = |i: usize| if lighting { l(i).map(Cow::into_owned) } else { Ok(Vec::new()) };

    Ok(BspFile {
        version,
        map_revision,
        entities: parse_entity_lump(&entity_text),
        entity_text,
        planes: read_planes(&l(lump::PLANES)?)?,
        tex_data: read_tex_data(&l(lump::TEXDATA)?, &tex_data_strings)?,
        tex_data_strings,
        vertexes: f32_array(&l(lump::VERTEXES)?),
        visibility: read_visibility(&l(lump::VISIBILITY)?),
        nodes: read_nodes(&l(lump::NODES)?)?,
        tex_info: read_tex_info(&l(lump::TEXINFO)?)?,
        faces: read_faces(&l(lump::FACES)?)?,
        faces_hdr: read_faces(&l(lump::FACES_HDR)?)?,
        original_faces: read_faces(&l(lump::ORIGINALFACES)?)?,
        lighting: kept(lump::LIGHTING)?,
        lighting_hdr: kept(lump::LIGHTING_HDR)?,
        leafs: read_leafs(&l(lump::LEAFS)?, lumps[lump::LEAFS].version, version)?,
        edges: u16_array(&l(lump::EDGES)?),
        surf_edges: i32_array(&l(lump::SURFEDGES)?),
        models: read_models(&l(lump::MODELS)?)?,
        world_lights: lights(lump::WORLDLIGHTS)?,
        world_lights_hdr: lights(lump::WORLDLIGHTS_HDR)?,
        leaf_faces: u16_array(&l(lump::LEAFFACES)?),
        leaf_brushes: u16_array(&l(lump::LEAFBRUSHES)?),
        brushes: read_brushes(&l(lump::BRUSHES)?)?,
        brush_sides: read_brush_sides(&l(lump::BRUSHSIDES)?, version)?,
        disp_infos: read_disp_infos(&l(lump::DISPINFO)?)?,
        disp_verts: read_disp_verts(&l(lump::DISP_VERTS)?)?,
        disp_tris: u16_array(&l(lump::DISP_TRIS)?),
        leaf_ambient_ldr: ambient(lump::LEAF_AMBIENT_INDEX, lump::LEAF_AMBIENT_LIGHTING)?,
        leaf_ambient_hdr: ambient(lump::LEAF_AMBIENT_INDEX_HDR, lump::LEAF_AMBIENT_LIGHTING_HDR)?,
        game_lumps,
        static_props,
        pakfile: l(lump::PAKFILE)?.into_owned(),
        cubemaps: read_cubemaps(&l(lump::CUBEMAPS)?)?,
        overlays: read_overlays(&l(lump::OVERLAYS)?)?,
        face_macro_texture_info: u16_array(&l(lump::FACE_MACRO_TEXTURE_INFO)?),
        map_flags: u32_at(&l(lump::MAP_FLAGS)?, 0).unwrap_or(0),
        lumps,
    })
}

/// The pakfile lump as a zip.
pub fn open_pakfile(bsp: &BspFile) -> Result<ZipArchive> {
    parse_zip(bsp.pakfile.clone())
}

/// Material name of a texinfo (through texdata), "" if none.
pub fn tex_info_material(bsp: &BspFile, tex_info: i32) -> &str {
    let ti = usize::try_from(tex_info).ok().and_then(|i| bsp.tex_info.get(i));
    let td = ti.and_then(|t| usize::try_from(t.tex_data).ok()).and_then(|i| bsp.tex_data.get(i));
    td.map_or("", |t| &t.name)
}

/// The vertex at surfedge `i`: the sign of the surfedge picks which end of its edge.
pub fn surf_edge_vertex(bsp: &BspFile, i: i64) -> Option<usize> {
    let se = *bsp.surf_edges.get(usize::try_from(i).ok()?)?;
    let at = (se.unsigned_abs() as usize).checked_mul(2)? + usize::from(se < 0);
    bsp.edges.get(at).map(|&v| v as usize)
}

/// The polygon of a face as vertex indices, in winding order (0 for one that points nowhere).
pub fn face_vertex_indices(bsp: &BspFile, face: &BspFace) -> Vec<usize> {
    // A face's edge count is 16 bits in the file.
    let n = face.num_edges.clamp(0, 0x7fff) as i64;
    (0..n).map(|i| surf_edge_vertex(bsp, face.first_edge as i64 + i).unwrap_or(0)).collect()
}

/// The leaf holding a point, walking from `head_node`. 0 (the solid leaf) for a tree that is broken or goes round.
pub fn find_leaf(bsp: &BspFile, p: Vec3, head_node: i32) -> usize {
    let (nodes, planes) = (&bsp.nodes, &bsp.planes);
    let mut n = head_node;
    for _ in 0..=nodes.plane_num.len() {
        if n < 0 {
            return (-1 - n as i64) as usize;
        }
        let Some(&pl) = nodes.plane_num.get(n as usize) else { return 0 };
        let at = pl as usize;
        let normal = at.checked_mul(3).and_then(|i| planes.normal.get(i..i.checked_add(3)?));
        let (Some(normal), Some(&dist)) = (normal, planes.dist.get(at)) else { return 0 };
        let d = normal[0] as f64 * p.x + normal[1] as f64 * p.y + normal[2] as f64 * p.z - dist as f64;
        let Some(&child) = nodes.children.get(n as usize * 2 + usize::from(d < 0.0 || d.is_nan())) else {
            return 0;
        };
        n = child;
    }
    0
}
