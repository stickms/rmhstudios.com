//! World geometry as plain arrays (render/world-geometry.ts): faces and displacements triangulated, texture and
//! lightmap coordinates computed, and grouped into chunks per (brush model, 3D-skybox area, material) split spatially,
//! each chunk carrying the PVS clusters it touches.
//!
//! Positions and normals are in GL space (metres, Y up); texture coordinates keep Source's orientation (v down).

use crate::coords::SOURCE_UNIT;
use crate::lightmap::LightmapAtlas;
use source_formats::bsp::{BspFace, BspFile, BspTexData, BspTexInfo, face_vertex_indices};
use source_formats::displacement::DisplacementSurface;
use source_formats::math::js;
use std::collections::{BTreeSet, HashMap};

// --- materials ---------------------------------------------------------------------

/// A texdata material name as a manifest key: lower case, forward slashes, without `materials/` or `.vmt`.
pub fn normalize_material_name(name: &str) -> String {
    let n = name.to_lowercase().replace('\\', "/");
    let n = n.strip_prefix("materials/").unwrap_or(&n);
    n.strip_suffix(".vmt").unwrap_or(n).to_owned()
}

/// `s` without a trailing `_<int>`.
fn strip_int(s: &str) -> Option<&str> {
    let (head, tail) = s.rsplit_once('_')?;
    let digits = tail.strip_prefix('-').unwrap_or(tail);
    (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())).then_some(head)
}

/// vbsp's cubemap patching renames a material to `maps/<map>/<orig>_<x>_<y>_<z>`. The original name, or `None` when
/// the name is not a patched one.
pub fn unpatch_material_name(name: &str) -> Option<&str> {
    let (map, rest) = name.strip_prefix("maps/")?.split_once('/')?;
    if map.is_empty() {
        return None;
    }
    let mut head = rest;
    while let Some(h) = strip_int(head).and_then(strip_int).and_then(strip_int) {
        if h.is_empty() {
            break;
        }
        head = h;
    }
    if head.len() < rest.len() {
        return Some(head);
    }
    rest.strip_suffix("_wvt_patch").filter(|h| !h.is_empty())
}

// --- face math ---------------------------------------------------------------------

/// Fan triangulation of an n-gon for a counter-clockwise renderer: Source faces wind clockwise seen from the front.
pub fn fan_indices(n: u32, base: u32, out: &mut Vec<u32>) {
    for i in 1..n.saturating_sub(1) {
        out.extend([base, base + i + 1, base + i]);
    }
}

/// The texture coordinate of a Source point on a face, normalised by the texdata size.
pub fn face_tex_coord(ti: &BspTexInfo, td: Option<&BspTexData>, p: [f64; 3]) -> [f64; 2] {
    let w = td.map_or(1.0, |t| if t.width > 0 { f64::from(t.width) } else { 1.0 });
    let h = td.map_or(1.0, |t| if t.height > 0 { f64::from(t.height) } else { 1.0 });
    let [s, t] = project(&ti.texture_vecs, p);
    [s / w, t / h]
}

fn project(v: &[f32], p: [f64; 3]) -> [f64; 2] {
    let at = |i: usize| v.get(i).map_or(0.0, |&v| f64::from(v));
    [0, 4].map(|k| at(k) * p[0] + at(k + 1) * p[1] + at(k + 2) * p[2] + at(k + 3))
}

/// The luxel coordinate of a Source point on a face, with the half-texel offset to the luxel centre.
pub fn face_luxel_coord(ti: &BspTexInfo, face: &BspFace, p: [f64; 3]) -> [f64; 2] {
    let [s, t] = project(&ti.lightmap_vecs, p);
    [
        s - f64::from(face.lightmap_texture_mins_in_luxels[0]) + 0.5,
        t - f64::from(face.lightmap_texture_mins_in_luxels[1]) + 0.5,
    ]
}

/// The luxel coordinate of displacement vertex (row i, column j) of a `size`-wide grid on a face whose lightmap is
/// (u+1)×(v+1) luxels.
pub fn disp_luxel_coord(i: usize, j: usize, size: usize, u: f64, v: f64) -> [f64; 2] {
    let t = 1.0 / (size as f64 - 1.0);
    [0.5 + u * j as f64 * t, 0.5 + v * i as f64 * t]
}

/// A luxel coordinate → normalised atlas UV for a face's block at (x0, y0).
pub fn atlas_uv(atlas: &LightmapAtlas, x0: i32, y0: i32, lu: [f64; 2]) -> [f64; 2] {
    [(f64::from(x0) + lu[0]) / atlas.width as f64, (f64::from(y0) + lu[1]) / atlas.height as f64]
}

// --- leaves, clusters, areas -------------------------------------------------------

/// Every leaf whose bounds touch the box, walking the tree from `head_node`.
pub fn leaves_in_box(bsp: &BspFile, mins: [f64; 3], maxs: [f64; 3], head_node: i32) -> Vec<usize> {
    let (nodes, planes) = (&bsp.nodes, &bsp.planes);
    let mut out = Vec::new();
    let mut stack = vec![head_node];
    // A broken tree could loop; no map walks more nodes than this.
    let mut steps = nodes.children.len() * 2 + 2;
    while let Some(n) = stack.pop() {
        if steps == 0 {
            break;
        }
        steps -= 1;
        if n < 0 {
            out.push((-1 - n) as usize);
            continue;
        }
        let n = n as usize;
        let Some(&p) = nodes.plane_num.get(n) else { continue };
        let p = p as usize;
        if planes.normal.len() < p * 3 + 3 || nodes.children.len() < n * 2 + 2 {
            continue;
        }
        let normal = [0, 1, 2].map(|a| f64::from(planes.normal[p * 3 + a]));
        let d = f64::from(planes.dist[p]);
        // The box's extremes along the normal.
        let (mut hi, mut lo) = (0.0, 0.0);
        for a in 0..3 {
            hi += if normal[a] > 0.0 { maxs[a] } else { mins[a] } * normal[a];
            lo += if normal[a] > 0.0 { mins[a] } else { maxs[a] } * normal[a];
        }
        if hi >= d {
            stack.push(nodes.children[n * 2]);
        }
        if lo < d {
            stack.push(nodes.children[n * 2 + 1]);
        }
    }
    out
}

/// The leaves referencing each face (via LUMP_LEAFFACES), as ranges into one list.
pub struct FaceLeaves {
    pub start: Vec<usize>,
    pub leaves: Vec<usize>,
}

impl FaceLeaves {
    pub fn of(&self, face: usize) -> &[usize] {
        &self.leaves[self.start[face]..self.start[face + 1]]
    }
}

pub fn face_leaf_lists(bsp: &BspFile) -> FaceLeaves {
    let n_faces = bsp.faces.len();
    let l = &bsp.leafs;
    let faces_of = |leaf: usize| {
        let first = l.first_leaf_face.get(leaf).map_or(0, |&v| usize::from(v));
        let count = l.num_leaf_faces.get(leaf).map_or(0, |&v| usize::from(v));
        bsp.leaf_faces.iter().skip(first).take(count).map(|&f| usize::from(f)).filter(move |&f| f < n_faces)
    };
    let mut start = vec![0usize; n_faces + 1];
    for leaf in 0..l.count {
        for f in faces_of(leaf) {
            start[f + 1] += 1;
        }
    }
    for i in 0..n_faces {
        start[i + 1] += start[i];
    }
    let mut fill = start.clone();
    let mut leaves = vec![0usize; start[n_faces]];
    for leaf in 0..l.count {
        for f in faces_of(leaf) {
            leaves[fill[f]] = leaf;
            fill[f] += 1;
        }
    }
    FaceLeaves { start, leaves }
}

/// The sorted, unique clusters (≥ 0) of a leaf list.
pub fn leaf_clusters(bsp: &BspFile, leaves: &[usize]) -> Vec<u32> {
    let set: BTreeSet<u32> =
        leaves.iter().filter_map(|&l| bsp.leafs.cluster.get(l)).filter(|&&c| c >= 0).map(|&c| c as u32).collect();
    set.into_iter().collect()
}

/// Whether any of the clusters is set in a decompressed PVS row (an empty list: always).
pub fn clusters_visible(row: &[u8], clusters: &[u32]) -> bool {
    clusters.is_empty() || clusters.iter().any(|&c| row.get((c >> 3) as usize).is_some_and(|b| b & (1 << (c & 7)) != 0))
}

// --- chunk building ----------------------------------------------------------------

/// SURF_* flags never drawn as world geometry: SKY2D, SKY, TRIGGER, NODRAW, HINT, SKIP.
pub const SURF_SKIP_MASK: i32 = 0x2 | 0x4 | 0x40 | 0x80 | 0x100 | 0x200;

#[derive(Clone, Debug, Default)]
pub struct ChunkData {
    /// The normalised material name.
    pub material: String,
    /// The brush model (0 = world).
    pub model: usize,
    /// Lies in the 3D skybox's area.
    pub sky3d: bool,
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
    pub uvs: Vec<f32>,
    pub uv2s: Vec<f32>,
    /// RGBA8; alpha = displacement blend (0 on brush faces).
    pub colors: Vec<u8>,
    pub indices: Vec<u32>,
    /// PVS clusters touched (sorted); empty = no cluster information, always potentially visible.
    pub clusters: Vec<u32>,
    /// The bounding sphere (GL space).
    pub center: [f64; 3],
    pub radius: f64,
    pub displacement: bool,
}

pub struct WorldGeometryOptions<'a> {
    pub atlas: &'a LightmapAtlas,
    /// Faces as read for lighting (`faces_hdr` with HDR lighting), parallel to `faces`.
    pub light_faces: &'a [BspFace],
    pub displacements: &'a [Option<DisplacementSurface>],
    /// Whether a material (normalised name) is drawn at all.
    pub draw_material: &'a dyn Fn(&str) -> bool,
    /// The leaf area of the 3D skybox.
    pub sky_area: Option<i32>,
    /// Split a chunk while it has more triangles than this.
    pub max_chunk_tris: usize,
}

/// What a chunk is split by.
pub trait Splittable {
    fn triangles(&self) -> usize;
    fn centre(&self) -> [f64; 3];
}

struct Surface<'a> {
    disp: Option<&'a DisplacementSurface>,
    face: usize,
    nv: usize,
    nt: usize,
    centre: [f64; 3],
    clusters: Vec<u32>,
}

impl Splittable for Surface<'_> {
    fn triangles(&self) -> usize {
        self.nt
    }
    fn centre(&self) -> [f64; 3] {
        self.centre
    }
}

struct Group<'a> {
    material: String,
    model: usize,
    sky3d: bool,
    surfs: Vec<Surface<'a>>,
}

fn vertex(bsp: &BspFile, v: usize) -> [f64; 3] {
    match bsp.vertexes.get(v * 3..v * 3 + 3) {
        Some(p) => [f64::from(p[0]), f64::from(p[1]), f64::from(p[2])],
        None => [0.0; 3],
    }
}

fn tex_info_of(bsp: &BspFile, face: &BspFace) -> Option<usize> {
    usize::try_from(face.tex_info).ok().filter(|&t| t < bsp.tex_info.len())
}

fn tex_data_of<'a>(bsp: &'a BspFile, ti: &BspTexInfo) -> Option<&'a BspTexData> {
    usize::try_from(ti.tex_data).ok().and_then(|t| bsp.tex_data.get(t))
}

fn face_indices(bsp: &BspFile, face: &BspFace, out: &mut Vec<u32>) {
    face_vertex_indices(bsp, face, out);
}

/// Builds every chunk of the world and the brush models.
pub fn build_world_chunks(bsp: &BspFile, opts: &WorldGeometryOptions) -> Vec<ChunkData> {
    let face_leaves = face_leaf_lists(bsp);
    let mut order: HashMap<(usize, bool, String), usize> = HashMap::new();
    let mut groups: Vec<Group> = Vec::new();
    let mut face_model = vec![None; bsp.faces.len()];
    for (m, md) in bsp.models.iter().enumerate() {
        let first = md.first_face.max(0) as usize;
        for f in face_model.iter_mut().skip(first).take(md.num_faces.max(0) as usize) {
            f.get_or_insert(m);
        }
    }
    let disp_by_face: HashMap<usize, &DisplacementSurface> =
        opts.displacements.iter().flatten().map(|d| (d.face_index, d)).collect();
    let mut idx = Vec::new();

    for (fi, face) in bsp.faces.iter().enumerate() {
        let Some(model) = face_model[fi] else { continue };
        let Some(ti) = tex_info_of(bsp, face).map(|t| &bsp.tex_info[t]) else { continue };
        if ti.flags & SURF_SKIP_MASK != 0 {
            continue;
        }
        let material = normalize_material_name(tex_data_of(bsp, ti).map_or("", |t| &t.name));
        if !(opts.draw_material)(&material) {
            continue;
        }
        let surf;
        let leaves: Vec<usize>;
        if face.disp_info >= 0 {
            let Some(&d) = disp_by_face.get(&fi) else { continue };
            let mins = d.mins.map(|v| f64::from(v) - 1.0);
            let maxs = d.maxs.map(|v| f64::from(v) + 1.0);
            let centre = [0, 1, 2].map(|a| (f64::from(d.mins[a]) + f64::from(d.maxs[a])) / 2.0);
            leaves = if model == 0 { leaves_in_box(bsp, mins, maxs, 0) } else { Vec::new() };
            surf = (Some(d), d.size * d.size, d.indices.len() / 3, centre);
        } else {
            if face.num_edges < 3 {
                continue;
            }
            let nv = face.num_edges as usize;
            face_indices(bsp, face, &mut idx);
            let mut centre = [0.0; 3];
            for &v in &idx {
                let p = vertex(bsp, v as usize);
                for a in 0..3 {
                    centre[a] += p[a];
                }
            }
            leaves = if model == 0 { face_leaves.of(fi).to_vec() } else { Vec::new() };
            surf = (None, nv, nv - 2, centre.map(|c| c / nv as f64));
        }
        let sky3d = model == 0
            && opts.sky_area.is_some_and(|sky| {
                leaves.iter().any(|&l| {
                    bsp.leafs.area.get(l).is_some_and(|&a| i32::from(a) == sky)
                        && bsp.leafs.cluster.get(l).is_some_and(|&c| c >= 0)
                })
            });
        let clusters = if model == 0 { leaf_clusters(bsp, &leaves) } else { Vec::new() };
        let g = *order.entry((model, sky3d, material.clone())).or_insert_with(|| {
            groups.push(Group { material, model, sky3d, surfs: Vec::new() });
            groups.len() - 1
        });
        let (disp, nv, nt, centre) = surf;
        groups[g].surfs.push(Surface { disp, face: fi, nv, nt, centre, clusters });
    }

    let mut chunks = Vec::new();
    for g in groups {
        // Brush models are never split: they move as one object.
        let parts = if g.model == 0 { split_surfaces(g.surfs, opts.max_chunk_tris) } else { vec![g.surfs] };
        for part in parts {
            chunks.push(emit_chunk(bsp, opts, &g.material, g.model, g.sky3d, &part));
        }
    }
    chunks
}

/// Recursive median split along the longest centroid extent until each part fits `max_tris`.
pub fn split_surfaces<T: Splittable>(mut surfs: Vec<T>, max_tris: usize) -> Vec<Vec<T>> {
    let tris: usize = surfs.iter().map(T::triangles).sum();
    if tris <= max_tris || surfs.len() < 2 {
        return vec![surfs];
    }
    let mut mn = [f64::INFINITY; 3];
    let mut mx = [f64::NEG_INFINITY; 3];
    for s in &surfs {
        let c = s.centre();
        for a in 0..3 {
            mn[a] = mn[a].min(c[a]);
            mx[a] = mx[a].max(c[a]);
        }
    }
    let e = [0, 1, 2].map(|a| mx[a] - mn[a]);
    let axis = if e[0] >= e[1] && e[0] >= e[2] {
        0
    } else if e[1] >= e[2] {
        1
    } else {
        2
    };
    surfs.sort_by(|a, b| a.centre()[axis].total_cmp(&b.centre()[axis]));
    // Split at the triangle median, so both halves carry similar work.
    let mut acc = 0;
    let mut cut = 1;
    for (i, s) in surfs.iter().enumerate() {
        acc += s.triangles();
        if acc as f64 >= tris as f64 / 2.0 {
            cut = (i + 1).max(1).min(surfs.len() - 1);
            break;
        }
    }
    let back = surfs.split_off(cut);
    let mut out = split_surfaces(surfs, max_tris);
    out.extend(split_surfaces(back, max_tris));
    out
}

struct Builder {
    chunk: ChunkData,
}

impl Builder {
    fn vertex(&mut self, p: [f64; 3], n: [f64; 3], uv: [f64; 2], lm: [f64; 2], alpha: u8) {
        let c = &mut self.chunk;
        // GL (x, y, z) = Source (y, z, x); positions in metres.
        c.positions.extend([(p[1] * SOURCE_UNIT) as f32, (p[2] * SOURCE_UNIT) as f32, (p[0] * SOURCE_UNIT) as f32]);
        c.normals.extend([n[1] as f32, n[2] as f32, n[0] as f32]);
        c.uvs.extend([uv[0] as f32, uv[1] as f32]);
        c.uv2s.extend([lm[0] as f32, lm[1] as f32]);
        c.colors.extend([255, 255, 255, alpha]);
    }

    fn count(&self) -> u32 {
        (self.chunk.positions.len() / 3) as u32
    }

    fn finish(mut self, clusters: BTreeSet<u32>, always: bool) -> ChunkData {
        self.chunk.clusters = if always { Vec::new() } else { clusters.into_iter().collect() };
        (self.chunk.center, self.chunk.radius) = bounding_sphere(&self.chunk.positions);
        self.chunk
    }
}

fn plane_normal(bsp: &BspFile, plane: i32) -> [f64; 3] {
    usize::try_from(plane)
        .ok()
        .and_then(|p| bsp.planes.normal.get(p * 3..p * 3 + 3))
        .map_or([0.0; 3], |n| [f64::from(n[0]), f64::from(n[1]), f64::from(n[2])])
}

fn emit_chunk(
    bsp: &BspFile,
    opts: &WorldGeometryOptions,
    material: &str,
    model: usize,
    sky3d: bool,
    surfs: &[Surface],
) -> ChunkData {
    let atlas = opts.atlas;
    let nv: usize = surfs.iter().map(|s| s.nv).sum();
    let nt: usize = surfs.iter().map(|s| s.nt).sum();
    let mut b = Builder {
        chunk: ChunkData {
            material: material.to_owned(),
            model,
            sky3d,
            positions: Vec::with_capacity(nv * 3),
            indices: Vec::with_capacity(nt * 3),
            displacement: surfs.iter().any(|s| s.disp.is_some()),
            ..ChunkData::default()
        },
    };
    let mut clusters = BTreeSet::new();
    let mut always = false;
    let white = [atlas.white[0] / atlas.width as f64, atlas.white[1] / atlas.height as f64];
    let mut idx = Vec::new();
    for s in surfs {
        always |= s.clusters.is_empty();
        clusters.extend(s.clusters.iter().copied());
        let face = &bsp.faces[s.face];
        let lface = opts.light_faces.get(s.face).unwrap_or(face);
        // Kept by `build_world_chunks`, so the texinfo is there.
        let ti = &bsp.tex_info[face.tex_info as usize];
        let td = tex_data_of(bsp, ti);
        let ax = atlas.face_xy[s.face * 2];
        let ay = atlas.face_xy[s.face * 2 + 1];
        let base = b.count();
        if let Some(d) = s.disp {
            let w = td.map_or(1.0, |t| if t.width > 0 { f64::from(t.width) } else { 1.0 });
            let h = td.map_or(1.0, |t| if t.height > 0 { f64::from(t.height) } else { 1.0 });
            let u = f64::from(lface.lightmap_texture_size_in_luxels[0]);
            let v = f64::from(lface.lightmap_texture_size_in_luxels[1]);
            for i in 0..d.size {
                for j in 0..d.size {
                    let k = i * d.size + j;
                    let at = |a: &[f32], n: usize| f64::from(a[n]);
                    let p = [0, 1, 2].map(|a| at(&d.positions, k * 3 + a));
                    let n = [0, 1, 2].map(|a| at(&d.normals, k * 3 + a));
                    let uv = [at(&d.tex_coords, k * 2) / w, at(&d.tex_coords, k * 2 + 1) / h];
                    let lm = if ax >= 0 { atlas_uv(atlas, ax, ay, disp_luxel_coord(i, j, d.size, u, v)) } else { white };
                    let alpha = js::round(at(&d.alphas, k)).clamp(0.0, 255.0) as u8;
                    b.vertex(p, n, uv, lm, alpha);
                }
            }
            // Displacements wind clockwise (D3D): swap two indices.
            for t in d.indices.chunks_exact(3) {
                b.chunk.indices.extend([t[0], t[2], t[1]].map(|i| base + u32::from(i)));
            }
        } else {
            face_indices(bsp, face, &mut idx);
            let n = plane_normal(bsp, face.plane_num);
            for &vi in &idx {
                let p = vertex(bsp, vi as usize);
                let lm = if ax >= 0 { atlas_uv(atlas, ax, ay, face_luxel_coord(ti, lface, p)) } else { white };
                // Alpha 0: WorldVertexTransition on a brush face shows $basetexture.
                b.vertex(p, n, face_tex_coord(ti, td, p), lm, 0);
            }
            fan_indices(idx.len() as u32, base, &mut b.chunk.indices);
        }
    }
    b.finish(clusters, always)
}

// --- overlays (info_overlay) -------------------------------------------------------

/// Sutherland–Hodgman: the 2D polygon `poly` clipped by the convex polygon `clip`, whichever way that winds.
pub fn clip_polygon_2d(poly: &[[f64; 2]], clip: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut area = 0.0;
    for i in 0..clip.len() {
        let a = clip[i];
        let b = clip[(i + 1) % clip.len()];
        area += a[0] * b[1] - b[0] * a[1];
    }
    let sign = if area >= 0.0 { 1.0 } else { -1.0 };
    let mut out = poly.to_vec();
    for i in 0..clip.len() {
        if out.is_empty() {
            break;
        }
        let a = clip[i];
        let b = clip[(i + 1) % clip.len()];
        let (ex, ey) = (b[0] - a[0], b[1] - a[1]);
        let side = |p: [f64; 2]| sign * (ex * (p[1] - a[1]) - ey * (p[0] - a[0]));
        let input = std::mem::take(&mut out);
        for k in 0..input.len() {
            let p = input[k];
            let q = input[(k + 1) % input.len()];
            let (sp, sq) = (side(p), side(q));
            if sp >= 0.0 {
                out.push(p);
            }
            if (sp >= 0.0) != (sq >= 0.0) {
                let t = sp / (sp - sq);
                out.push([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]);
            }
        }
    }
    out
}

/// The texture coordinate inside an overlay quad whose corners c0..c3 carry (u0,v0) (u0,v1) (u1,v1) (u1,v0), solved as
/// the parallelogram spanned at c0 by c3 − c0 (u) and c1 − c0 (v).
pub fn overlay_tex_coord(corners: &[[f64; 2]; 4], u: [f64; 2], v: [f64; 2], p: [f64; 2]) -> [f64; 2] {
    let a = [corners[3][0] - corners[0][0], corners[3][1] - corners[0][1]];
    let b = [corners[1][0] - corners[0][0], corners[1][1] - corners[0][1]];
    let det = a[0] * b[1] - a[1] * b[0];
    let px = p[0] - corners[0][0];
    let py = p[1] - corners[0][1];
    let s = if det != 0.0 { (px * b[1] - py * b[0]) / det } else { 0.0 };
    let t = if det != 0.0 { (a[0] * py - a[1] * px) / det } else { 0.0 };
    [u[0] + (u[1] - u[0]) * s, v[0] + (v[1] - v[0]) * t]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

struct Poly {
    /// Source points, their texture and lightmap coordinates.
    verts: Vec<([f64; 3], [f64; 2], [f64; 2])>,
    clusters: Vec<u32>,
}

/// info_overlay decals: each overlay quad, in its basis (U packed in the UV points' z, V = ±normal × U), clipped to
/// every face it lists and projected onto that face's plane; lit by that face's lightmap. One chunk per material.
pub fn build_overlay_chunks(bsp: &BspFile, opts: &WorldGeometryOptions) -> Vec<ChunkData> {
    let atlas = opts.atlas;
    let face_leaves = face_leaf_lists(bsp);
    let mut by_material: Vec<(String, Vec<Poly>)> = Vec::new();
    let mut idx = Vec::new();
    for ov in &bsp.overlays {
        let Some(ti) = usize::try_from(ov.tex_info).ok().and_then(|t| bsp.tex_info.get(t)) else { continue };
        let material = normalize_material_name(tex_data_of(bsp, ti).map_or("", |t| &t.name));
        if !(opts.draw_material)(&material) {
            continue;
        }
        let normal = [ov.basis_normal.x, ov.basis_normal.y, ov.basis_normal.z];
        let u = [ov.uv_points[0].z, ov.uv_points[1].z, ov.uv_points[2].z];
        let v = cross(normal, u);
        let vl = js::hypot(&v);
        if vl < 1e-6 || js::hypot(&u) < 1e-6 {
            continue;
        }
        // vbsp sets uvPoints[3].z = 1 when Hammer's BasisV is −(normal × BasisU).
        let flip = if ov.uv_points[3].z == 1.0 { -1.0 } else { 1.0 };
        let v = v.map(|x| (x / vl) * flip);
        let origin = [ov.origin.x, ov.origin.y, ov.origin.z];
        let corners: [[f64; 2]; 4] = std::array::from_fn(|i| [ov.uv_points[i].x, ov.uv_points[i].y]);
        for &fi in &ov.faces {
            let Ok(fi) = usize::try_from(fi) else { continue };
            let Some(face) = bsp.faces.get(fi) else { continue };
            if face.disp_info >= 0 {
                continue;
            }
            let Some(fti) = tex_info_of(bsp, face).map(|t| &bsp.tex_info[t]) else { continue };
            face_indices(bsp, face, &mut idx);
            let fnormal = plane_normal(bsp, face.plane_num);
            let fd = usize::try_from(face.plane_num)
                .ok()
                .and_then(|p| bsp.planes.dist.get(p))
                .map_or(0.0, |&d| f64::from(d));
            let denom = dot(fnormal, normal);
            if denom.abs() < 0.1 {
                continue;
            }
            let face2d: Vec<[f64; 2]> = idx
                .iter()
                .map(|&vi| {
                    let d = sub(vertex(bsp, vi as usize), origin);
                    [dot(d, u), dot(d, v)]
                })
                .collect();
            let clipped = clip_polygon_2d(&corners, &face2d);
            if clipped.len() < 3 {
                continue;
            }
            let lface = opts.light_faces.get(fi).unwrap_or(face);
            let ax = atlas.face_xy[fi * 2];
            let ay = atlas.face_xy[fi * 2 + 1];
            let mut verts = Vec::with_capacity(clipped.len());
            for c in clipped {
                let q = [0, 1, 2].map(|a| origin[a] + u[a] * c[0] + v[a] * c[1]);
                let t = (fd - dot(fnormal, q)) / denom;
                // On the face plane, nudged off it along the face normal (depth offset does the rest).
                let p = [0, 1, 2].map(|a| q[a] + normal[a] * t + fnormal[a] * 0.1);
                let uv = overlay_tex_coord(&corners, ov.u, ov.v, c);
                let lm = if ax >= 0 {
                    atlas_uv(atlas, ax, ay, face_luxel_coord(fti, lface, p))
                } else {
                    [atlas.white[0] / atlas.width as f64, atlas.white[1] / atlas.height as f64]
                };
                verts.push((p, uv, lm));
            }
            // Wind counter-clockwise about the face normal.
            let winding = cross(sub(verts[1].0, verts[0].0), sub(verts[2].0, verts[0].0));
            if dot(winding, fnormal) < 0.0 {
                verts.reverse();
            }
            let poly = Poly { verts, clusters: leaf_clusters(bsp, face_leaves.of(fi)) };
            match by_material.iter_mut().find(|(m, _)| *m == material) {
                Some((_, list)) => list.push(poly),
                None => by_material.push((material.clone(), vec![poly])),
            }
        }
    }
    by_material
        .into_iter()
        .map(|(material, polys)| {
            let mut b = Builder { chunk: ChunkData { material, ..ChunkData::default() } };
            let mut clusters = BTreeSet::new();
            let mut always = false;
            for p in &polys {
                always |= p.clusters.is_empty();
                clusters.extend(p.clusters.iter().copied());
                let base = b.count();
                for i in 1..p.verts.len() as u32 - 1 {
                    b.chunk.indices.extend([base, base + i, base + i + 1]);
                }
                for &(pos, uv, lm) in &p.verts {
                    b.vertex(pos, [0.0; 3], uv, lm, 255);
                }
            }
            b.finish(clusters, always)
        })
        .collect()
}

/// The sphere about the middle of the points' box.
pub fn bounding_sphere(positions: &[f32]) -> ([f64; 3], f64) {
    let mut mn = [f64::INFINITY; 3];
    let mut mx = [f64::NEG_INFINITY; 3];
    for p in positions.chunks_exact(3) {
        for k in 0..3 {
            mn[k] = mn[k].min(f64::from(p[k]));
            mx[k] = mx[k].max(f64::from(p[k]));
        }
    }
    if positions.len() < 3 {
        return ([0.0; 3], 0.0);
    }
    let center = [0, 1, 2].map(|k| (mn[k] + mx[k]) / 2.0);
    let mut r2 = 0f64;
    for p in positions.chunks_exact(3) {
        let d = [0, 1, 2].map(|k| f64::from(p[k]) - center[k]);
        r2 = r2.max(dot(d, d));
    }
    (center, r2.sqrt())
}
