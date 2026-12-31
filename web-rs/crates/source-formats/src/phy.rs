//! .phy collision models (formats/phy.ts): phyheader_t, then per solid an `int size` and a VPHY compact surface
//! blob (a 28-byte compactsurfaceheader_t, then an IVP ledge tree whose leaves are convex "ledges"), then
//! KeyValues text. IVP stores metres with Y down and Z/Y swapped: hl = (x, z, -y) / 0.0254.

use std::collections::HashMap;

use crate::binary::{Result, err, f32_at, i16_at, i32_at, latin1, subarray, u32_at};
use crate::keyvalues::{KvNode, parse_key_values};
use crate::math::{Vec3, vec3};

pub const PHY_VPHY_ID: u32 = 0x5948_5056; // 'VPHY'
const IVP_SURFACE_HEADER: i64 = 48;
const IVP_LEDGE_HEADER: i64 = 16;
const IVP_TRIANGLE_SIZE: i64 = 16;
const IVP_POINT_SIZE: i64 = 16;
const IVP_NODE_SIZE: i64 = 28;
/// 1 / METERS_PER_INCH
const METERS_TO_INCHES: f64 = 1.0 / 0.0254;
/// The most triangles one file may give: many tree nodes may name one ledge.
const MAX_TRIANGLES: usize = 1 << 20;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PhyConvex {
    /// The piece's distinct points, model space, Source units and axes (rounded to `f32`, as stored).
    pub vertices: Vec<Vec3>,
    /// Triangles over `vertices`, 3 indices each, as stored (IVP winding).
    pub indices: Vec<u32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PhySolid {
    /// Convex pieces (a ledge each).
    pub convexes: Vec<PhyConvex>,
    /// 0 is an IVP compact surface.
    pub model_type: i32,
    pub mass_center: Vec3,
}

#[derive(Clone, Debug, Default)]
pub struct PhyFile {
    pub checksum: i32,
    pub solids: Vec<PhySolid>,
    /// The text block after the solids.
    pub key_data: String,
    /// The same, parsed ("solid", "editparams", "ragdollconstraint", ...).
    pub key_values: KvNode,
}

fn ivp_to_source(bytes: &[u8], at: i64) -> Result<Vec3> {
    let x = f32_at(bytes, at)? as f64;
    let y = f32_at(bytes, at + 4)? as f64;
    let z = f32_at(bytes, at + 8)? as f64;
    let f = |v: f64| v as f32 as f64;
    Ok(vec3(f(x * METERS_TO_INCHES), f(z * METERS_TO_INCHES), f(-y * METERS_TO_INCHES)))
}

/// One IVP compact ledge as a convex piece.
fn read_ledge(bytes: &[u8], ledge: i64, triangles_left: &mut usize) -> Result<Option<PhyConvex>> {
    let point_offset = i32_at(bytes, ledge)? as i64;
    let n_triangles = i16_at(bytes, ledge + 12)?;
    if n_triangles <= 0 {
        return Ok(None);
    }
    let Some(left) = triangles_left.checked_sub(n_triangles as usize) else {
        return err("phy: too many triangles");
    };
    *triangles_left = left;
    let point_base = ledge + point_offset;
    let mut remap = HashMap::new();
    let mut indices = Vec::new();
    let mut points = Vec::new();
    for t in 0..n_triangles as i64 {
        let tri = ledge + IVP_LEDGE_HEADER + t * IVP_TRIANGLE_SIZE;
        for e in 0..3 {
            let pi = u32_at(bytes, tri + 4 + e * 4)? & 0xffff; // start_point_index:16
            let idx = *remap.entry(pi).or_insert_with(|| {
                points.push(pi);
                points.len() as u32 - 1
            });
            // The TypeScript holds these in 16 bits.
            indices.push(idx & 0xffff);
        }
    }
    let mut vertices = Vec::with_capacity(points.len());
    for &pi in &points {
        let p = point_base + pi as i64 * IVP_POINT_SIZE;
        if p + 12 > bytes.len() as i64 {
            return Ok(None);
        }
        vertices.push(ivp_to_source(bytes, p)?);
    }
    Ok(Some(PhyConvex { vertices, indices }))
}

/// Walks the ledge tree and collects the leaf ledges.
fn read_compact_surface(bytes: &[u8], surface: i64, end: i64, left: &mut usize) -> Result<Vec<PhyConvex>> {
    let mut out = Vec::new();
    let root_offset = i32_at(bytes, surface + 32)? as i64;
    if root_offset <= 0 || surface + root_offset >= end {
        return Ok(out);
    }
    let mut stack = vec![surface + root_offset];
    let mut guard = 0;
    while let Some(node) = stack.pop() {
        guard += 1;
        if guard > 100_000 {
            break;
        }
        if node < surface || node + IVP_NODE_SIZE > end {
            continue;
        }
        let right = i32_at(bytes, node)? as i64;
        if right == 0 {
            let ledge_offset = i32_at(bytes, node + 4)? as i64;
            if let Some(ledge) = read_ledge(bytes, node + ledge_offset, left)? {
                out.push(ledge);
            }
        } else {
            stack.push(node + right);
            stack.push(node + IVP_NODE_SIZE);
        }
    }
    Ok(out)
}

pub fn parse_phy(bytes: &[u8]) -> Result<PhyFile> {
    if bytes.len() < 16 {
        return err("phy: too short");
    }
    let len = bytes.len() as i64;
    let header_size = i32_at(bytes, 0)? as i64;
    let solid_count = i32_at(bytes, 8)?;
    let checksum = i32_at(bytes, 12)?;
    let mut p = header_size;
    let mut solids = Vec::new();
    let mut triangles_left = MAX_TRIANGLES;
    for _ in 0..solid_count {
        if p + 4 > len {
            break;
        }
        let size = i32_at(bytes, p)? as i64;
        if size < 0 {
            return err("phy: a solid of negative size");
        }
        let start = p + 4;
        let end = len.min(start + size);
        p = start + size;
        let mut surface = start;
        let mut model_type = 0;
        if u32_at(bytes, start)? == PHY_VPHY_ID {
            model_type = i16_at(bytes, start + 6)? as i32;
            surface = start + 28; // compactsurfaceheader_t
        }
        if model_type != 0 || surface + IVP_SURFACE_HEADER > end {
            solids.push(PhySolid { model_type, ..PhySolid::default() });
            continue;
        }
        let mass_center = ivp_to_source(bytes, surface)?;
        let convexes = read_compact_surface(bytes, surface, end, &mut triangles_left)?;
        solids.push(PhySolid { convexes, model_type, mass_center });
    }
    let rest = subarray(bytes, p.clamp(0, len) as usize, bytes.len());
    let text = latin1(rest).trim_end_matches('\0').to_string();
    let key_values = parse_key_values(&text, &Default::default()).root;
    Ok(PhyFile { checksum, solids, key_data: text, key_values })
}

/// Axis-aligned bounds of every convex (Source units), or `None` if there are none.
pub fn phy_bounds(phy: &PhyFile) -> Option<(Vec3, Vec3)> {
    let mut mins = [f64::INFINITY; 3];
    let mut maxs = [f64::NEG_INFINITY; 3];
    let mut any = false;
    for v in phy.solids.iter().flat_map(|s| &s.convexes).flat_map(|c| &c.vertices) {
        any = true;
        for (k, v) in [v.x, v.y, v.z].into_iter().enumerate() {
            if v < mins[k] {
                mins[k] = v;
            }
            if v > maxs[k] {
                maxs[k] = v;
            }
        }
    }
    any.then(|| (vec3(mins[0], mins[1], mins[2]), vec3(maxs[0], maxs[1], maxs[2])))
}
