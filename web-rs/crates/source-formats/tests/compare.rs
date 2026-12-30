//! What the readers give against what lib/tf2-game/formats gave for the same generated files (tests/record.ts
//! made both the files and the text under tests/data). Lines are compared as sets: `path value`.

use std::path::PathBuf;

use source_formats::binary::BinaryReader;
use source_formats::bsp::*;
use source_formats::displacement::{DisplacementSurface, build_displacements};
use source_formats::keyvalues::*;
use source_formats::math::Vec3;
use source_formats::{mdl, phy, vmt, vtf};

pub fn data(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

enum V {
    N(f64),
    S(String),
    B(bool),
    Nil,
    A(Vec<V>),
    O(Vec<(&'static str, V)>),
}

macro_rules! number {
    ($($t:ty),*) => {$(impl From<$t> for V { fn from(v: $t) -> V { V::N(v as f64) } })*};
}
number!(u8, u16, u32, usize, i16, i32, i64, f32, f64);
impl From<bool> for V {
    fn from(v: bool) -> V {
        V::B(v)
    }
}
impl From<&str> for V {
    fn from(v: &str) -> V {
        V::S(v.to_string())
    }
}
impl From<&String> for V {
    fn from(v: &String) -> V {
        V::S(v.clone())
    }
}
impl From<String> for V {
    fn from(v: String) -> V {
        V::S(v)
    }
}
impl<T: Into<V>> From<Vec<T>> for V {
    fn from(v: Vec<T>) -> V {
        V::A(v.into_iter().map(Into::into).collect())
    }
}
impl<T: Into<V>, const N: usize> From<[T; N]> for V {
    fn from(v: [T; N]) -> V {
        V::A(v.into_iter().map(Into::into).collect())
    }
}
impl<T: Into<V> + Clone> From<&[T]> for V {
    fn from(v: &[T]) -> V {
        V::A(v.iter().cloned().map(Into::into).collect())
    }
}
impl<T: Into<V> + Clone> From<&Vec<T>> for V {
    fn from(v: &Vec<T>) -> V {
        v.as_slice().into()
    }
}
impl<T: Into<V>> From<Option<T>> for V {
    fn from(v: Option<T>) -> V {
        v.map_or(V::Nil, Into::into)
    }
}
impl From<Vec3> for V {
    fn from(v: Vec3) -> V {
        V::O(vec![("x", v.x.into()), ("y", v.y.into()), ("z", v.z.into())])
    }
}

macro_rules! o {
    ($($k:literal: $v:expr),* $(,)?) => { V::O(vec![$(($k, V::from($v))),*]) };
}
macro_rules! a {
    ($($v:expr),* $(,)?) => { V::A(vec![$(V::from($v)),*]) };
}
fn all<I: IntoIterator>(items: I, f: impl Fn(I::Item) -> V) -> V {
    V::A(items.into_iter().map(f).collect())
}

fn num(x: f64) -> String {
    if x.is_nan() {
        "nan".into()
    } else if x == x.trunc() && x.abs() < 1e15 {
        format!("{}", x as i64)
    } else {
        format!("x{:016x}", x.to_bits())
    }
}

/// `JSON.stringify` of a string.
fn quote(s: &str) -> String {
    serde_json::to_string(s).unwrap()
}

fn dump(out: &mut Vec<String>, at: &str, v: &V) {
    match v {
        V::N(x) => out.push(format!("{at} {}", num(*x))),
        V::S(s) => out.push(format!("{at} {}", quote(s))),
        V::B(b) => out.push(format!("{at} {b}")),
        V::Nil => out.push(format!("{at} -")),
        V::A(a) => {
            out.push(format!("{at} [{}]", a.len()));
            for (i, v) in a.iter().enumerate() {
                dump(out, &format!("{at}.{i}"), v);
            }
        }
        V::O(o) => {
            for (k, v) in o {
                dump(out, &format!("{at}.{k}"), v);
            }
        }
    }
}

fn check(name: &str, ours: Vec<String>) {
    let theirs = String::from_utf8(data(name)).unwrap();
    let mut theirs: Vec<&str> = theirs.split('\n').filter(|l| !l.is_empty()).collect();
    let mut ours: Vec<&str> = ours.iter().map(String::as_str).collect();
    theirs.sort_unstable();
    ours.sort_unstable();
    let only = |a: &[&str], b: &[&str]| {
        a.iter().filter(|l| b.binary_search(l).is_err()).take(8).map(|l| l.to_string()).collect::<Vec<_>>()
    };
    let (missing, extra) = (only(&theirs, &ours), only(&ours, &theirs));
    assert!(
        missing.is_empty() && extra.is_empty() && ours.len() == theirs.len(),
        "{name}: {} lines, TypeScript {}\nonly TypeScript: {missing:#?}\nonly Rust: {extra:#?}",
        ours.len(),
        theirs.len()
    );
}

fn face(f: &BspFace) -> V {
    o! {
        "planeNum": f.plane_num, "side": f.side, "onNode": f.on_node, "firstEdge": f.first_edge,
        "numEdges": f.num_edges, "texInfo": f.tex_info, "dispInfo": f.disp_info,
        "surfaceFogVolumeId": f.surface_fog_volume_id, "styles": f.styles, "lightOfs": f.light_ofs, "area": f.area,
        "lightmapTextureMinsInLuxels": f.lightmap_texture_mins_in_luxels,
        "lightmapTextureSizeInLuxels": f.lightmap_texture_size_in_luxels, "origFace": f.orig_face,
        "numPrims": f.num_prims, "firstPrimId": f.first_prim_id, "smoothingGroups": f.smoothing_groups,
        "dynamicShadowsEnabled": f.dynamic_shadows_enabled,
    }
}

fn light(l: &BspWorldLight) -> V {
    o! {
        "origin": l.origin, "intensity": l.intensity, "normal": l.normal, "cluster": l.cluster, "type": l.kind,
        "style": l.style, "stopdot": l.stopdot, "stopdot2": l.stopdot2, "exponent": l.exponent, "radius": l.radius,
        "constantAttn": l.constant_attn, "linearAttn": l.linear_attn, "quadraticAttn": l.quadratic_attn,
        "flags": l.flags, "texInfo": l.tex_info, "owner": l.owner,
    }
}

fn ambient(a: &Option<BspLeafAmbient>) -> V {
    a.as_ref().map_or(V::Nil, |a| {
        o! { "index": &a.index, "cubes": &a.cubes, "positions": &a.positions, "sampleCount": a.sample_count }
    })
}

fn static_props(s: &StaticPropsLump) -> V {
    let prop = |p: &StaticProp| {
        o! {
            "origin": p.origin, "angles": p.angles, "propType": p.prop_type, "model": &p.model,
            "firstLeaf": p.first_leaf, "leafCount": p.leaf_count, "solid": p.solid, "flags": p.flags,
            "skin": p.skin, "fadeMinDist": p.fade_min_dist, "fadeMaxDist": p.fade_max_dist,
            "lightingOrigin": p.lighting_origin, "forcedFadeScale": p.forced_fade_scale,
            "minDxLevel": p.min_dx_level, "maxDxLevel": p.max_dx_level, "minCpuLevel": p.min_cpu_level,
            "maxCpuLevel": p.max_cpu_level, "minGpuLevel": p.min_gpu_level, "maxGpuLevel": p.max_gpu_level,
            "diffuseModulation": p.diffuse_modulation, "lightmapResX": p.lightmap_res_x,
            "lightmapResY": p.lightmap_res_y, "uniformScale": p.uniform_scale,
        }
    };
    o! {
        "version": s.version, "recordSize": s.record_size, "models": &s.models, "leafs": &s.leafs,
        "props": all(&s.props, prop),
    }
}

fn disp(d: &DisplacementSurface) -> V {
    o! {
        "index": d.index, "faceIndex": d.face_index, "power": d.power, "size": d.size, "positions": &d.positions,
        "normals": &d.normals, "alphas": &d.alphas, "texCoords": &d.tex_coords, "indices": &d.indices,
        "triTags": &d.tri_tags, "corners": d.corners, "faceNormal": d.face_normal, "flags": d.flags,
        "contents": d.contents, "texInfo": d.tex_info, "mins": d.mins, "maxs": d.maxs,
    }
}

fn bsp_tree(b: &BspFile) -> V {
    let tex_data = |t: &BspTexData| {
        o! {
            "reflectivity": t.reflectivity, "nameStringTableId": t.name_string_table_id, "name": &t.name,
            "width": t.width, "height": t.height, "viewWidth": t.view_width, "viewHeight": t.view_height,
        }
    };
    let tex_info = |t: &BspTexInfo| {
        o! { "textureVecs": &t.texture_vecs, "lightmapVecs": &t.lightmap_vecs, "flags": t.flags, "texData": t.tex_data }
    };
    let model = |m: &BspModel| {
        o! {
            "mins": m.mins, "maxs": m.maxs, "origin": m.origin, "headNode": m.head_node,
            "firstFace": m.first_face, "numFaces": m.num_faces,
        }
    };
    let disp_info = |d: &BspDispInfo| {
        let sub = |s: &DispSubNeighbor| {
            o! { "neighbor": s.neighbor, "orientation": s.orientation, "span": s.span, "neighborSpan": s.neighbor_span }
        };
        o! {
            "startPosition": d.start_position, "dispVertStart": d.disp_vert_start, "dispTriStart": d.disp_tri_start,
            "power": d.power, "minTess": d.min_tess, "flags": d.flags, "smoothingAngle": d.smoothing_angle,
            "contents": d.contents, "mapFace": d.map_face, "lightmapAlphaStart": d.lightmap_alpha_start,
            "lightmapSamplePositionStart": d.lightmap_sample_position_start,
            "edgeNeighbors": all(&d.edge_neighbors, |e| all(e, sub)), "cornerNeighbors": &d.corner_neighbors,
            "allowedVerts": &d.allowed_verts,
        }
    };
    let cubemap = |c: &BspCubemap| o! { "origin": c.origin, "size": c.size };
    let overlay = |v: &BspOverlay| {
        o! {
            "id": v.id, "texInfo": v.tex_info, "faceCount": v.face_count, "renderOrder": v.render_order,
            "faces": &v.faces, "u": v.u, "v": v.v, "uvPoints": v.uv_points, "origin": v.origin,
            "basisNormal": v.basis_normal,
        }
    };
    let (p, n, l) = (&b.planes, &b.nodes, &b.leafs);
    let (br, bs, dv) = (&b.brushes, &b.brush_sides, &b.disp_verts);
    o! {
        "version": b.version,
        "mapRevision": b.map_revision,
        "entityText": &b.entity_text,
        "planes": o! { "count": p.count, "normal": &p.normal, "dist": &p.dist, "type": &p.kind },
        "texData": all(&b.tex_data, tex_data),
        "texDataStrings": &b.tex_data_strings,
        "vertexes": &b.vertexes,
        "nodes": o! {
            "count": n.count, "planeNum": &n.plane_num, "children": &n.children, "mins": &n.mins,
            "maxs": &n.maxs, "firstFace": &n.first_face, "numFaces": &n.num_faces, "area": &n.area,
        },
        "texInfo": all(&b.tex_info, tex_info),
        "faces": all(&b.faces, face),
        "facesHdr": all(&b.faces_hdr, face),
        "originalFaces": all(&b.original_faces, face),
        "leafs": o! {
            "count": l.count, "version": l.version, "contents": &l.contents, "cluster": &l.cluster,
            "area": &l.area, "flags": &l.flags, "mins": &l.mins, "maxs": &l.maxs,
            "firstLeafFace": &l.first_leaf_face, "numLeafFaces": &l.num_leaf_faces,
            "firstLeafBrush": &l.first_leaf_brush, "numLeafBrushes": &l.num_leaf_brushes,
            "leafWaterDataId": &l.leaf_water_data_id, "ambientLighting": l.ambient_lighting.as_ref(),
        },
        "edges": &b.edges,
        "surfEdges": &b.surf_edges,
        "models": all(&b.models, model),
        "worldLights": all(&b.world_lights, light),
        "worldLightsHdr": all(&b.world_lights_hdr, light),
        "leafFaces": &b.leaf_faces,
        "leafBrushes": &b.leaf_brushes,
        "brushes": o! { "count": br.count, "firstSide": &br.first_side, "numSides": &br.num_sides, "contents": &br.contents },
        "brushSides": o! {
            "count": bs.count, "planeNum": &bs.plane_num, "texInfo": &bs.tex_info, "dispInfo": &bs.disp_info,
            "bevel": &bs.bevel,
        },
        "dispInfos": all(&b.disp_infos, disp_info),
        "dispVerts": o! { "count": dv.count, "vector": &dv.vector, "dist": &dv.dist, "alpha": &dv.alpha },
        "dispTris": &b.disp_tris,
        "leafAmbientLdr": ambient(&b.leaf_ambient_ldr),
        "leafAmbientHdr": ambient(&b.leaf_ambient_hdr),
        "staticProps": b.static_props.as_ref().map_or(V::Nil, static_props),
        "cubemaps": all(&b.cubemaps, cubemap),
        "overlays": all(&b.overlays, overlay),
        "faceMacroTextureInfo": &b.face_macro_texture_info,
        "mapFlags": b.map_flags,
    }
}

#[test]
fn bsp_files() {
    for name in ["random19", "random20", "random21", "disp"] {
        let b = parse_bsp(&data(&format!("{name}.bsp"))).unwrap();
        let mut out = Vec::new();
        dump(&mut out, "bsp", &bsp_tree(&b));
        dump(&mut out, "lighting", &V::from(&b.lighting));
        dump(&mut out, "lightingHdr", &V::from(&b.lighting_hdr));
        dump(&mut out, "pakfile", &V::from(&b.pakfile));
        let lump = |l: &BspLumpInfo| {
            o! { "offset": l.offset, "length": l.length, "version": l.version, "uncompressedSize": l.uncompressed_size }
        };
        dump(&mut out, "lumps", &all(&b.lumps, lump));
        let entity = |e: &BspEntity| all(&e.props, |(k, v)| a![k, v]);
        dump(&mut out, "entities", &all(&b.entities, entity));
        let game = |g: &BspGameLump| o! { "id": &g.id, "flags": g.flags, "version": g.version, "data": &g.data };
        dump(&mut out, "gameLumps", &all(&b.game_lumps, game));
        match &b.visibility {
            Some(v) => {
                let tree = o! { "numClusters": v.num_clusters, "bitOfs": &v.bit_ofs, "data": &v.data };
                dump(&mut out, "visibility", &tree);
                for c in -1..=v.num_clusters {
                    for k in 0..2 {
                        dump(&mut out, &format!("vis.{c}.{k}"), &V::from(decompress_vis(v, c, k)));
                    }
                }
            }
            None => dump(&mut out, "visibility", &V::Nil),
        }
        let disps = build_displacements(&b);
        dump(&mut out, "disps", &all(&disps, |d| d.as_ref().map_or(V::Nil, disp)));
        check(&format!("{name}.bsp.txt"), out);
    }
}

#[test]
fn static_prop_lumps() {
    let blob = data("sprp.bin");
    let mut r = BinaryReader::new(&blob, 0);
    let mut out = Vec::new();
    let mut n = 0;
    while r.remaining() > 0 {
        let version = r.i32().unwrap();
        let len = r.u32().unwrap() as usize;
        let lump = parse_static_props(r.take(len).unwrap(), version).unwrap().unwrap();
        dump(&mut out, &format!("sprp.{n}"), &static_props(&lump));
        n += 1;
    }
    check("sprp.txt", out);
}

#[test]
fn image_formats() {
    let blob = data("images.bin");
    let mut r = BinaryReader::new(&blob, 0);
    let mut out = Vec::new();
    let mut n = 0;
    while r.remaining() > 0 {
        let format = r.i32().unwrap();
        let (w, h) = (r.u32().unwrap(), r.u32().unwrap());
        let len = r.u32().unwrap() as usize;
        let src = r.take(len).unwrap();
        assert_eq!(vtf::image_size(format, w, h), len as u64);
        dump(&mut out, &format!("img.{n}"), &V::from(vtf::decode_image(src, format, w, h).unwrap()));
        n += 1;
    }
    check("images.txt", out);
}

#[test]
fn vtf_files() {
    let blob = data("vtf.bin");
    let mut r = BinaryReader::new(&blob, 0);
    let mut out = Vec::new();
    let mut n = 0;
    while r.remaining() > 0 {
        let len = r.u32().unwrap() as usize;
        let file = r.take(len).unwrap();
        let h = vtf::parse_vtf_header(file).unwrap();
        let resource = |x: &vtf::VtfResource| o! { "type": x.kind, "tag": &x.tag, "flags": x.flags, "data": x.data };
        let header = o! {
            "version": h.version, "headerSize": h.header_size, "width": h.width, "height": h.height,
            "flags": h.flags, "numFrames": h.num_frames, "startFrame": h.start_frame,
            "reflectivity": h.reflectivity, "bumpScale": h.bump_scale, "imageFormat": h.image_format,
            "numMipLevels": h.num_mip_levels, "lowResImageFormat": h.low_res_image_format,
            "lowResImageWidth": h.low_res_image_width, "lowResImageHeight": h.low_res_image_height,
            "depth": h.depth, "resources": all(&h.resources, resource), "faces": h.faces,
            "imageDataOffset": h.image_data_offset,
            "lowResDataOffset": h.low_res_data_offset.map_or(-1, |o| o as i64),
        };
        dump(&mut out, &format!("vtf.{n}.header"), &header);
        let at = |mip, frame, face, slice| vtf::VtfDecodeOptions { mip, frame, face, slice };
        for (label, o) in [("[]", at(0, 0, 0, 0)), ("[1,1,3,1]", at(1, 1, 3, 1)), ("[9,9,9,9]", at(9, 9, 9, 9))] {
            let (img, _) = vtf::decode_vtf(file, o).unwrap();
            dump(&mut out, &format!("vtf.{n}.{label}"), &a![img.width, img.height, img.rgba]);
        }
        n += 1;
    }
    check("vtf.txt", out);
}

fn kv_tree(n: &KvNode) -> V {
    a![&n.key, n.value.as_ref(), n.condition.as_ref(), all(&n.children, kv_tree)]
}

#[test]
fn key_values() {
    let cases: Vec<String> = serde_json::from_slice(&data("kv.json")).unwrap();
    let mut out = Vec::new();
    for (i, text) in cases.iter().enumerate() {
        let pc = KvParseOptions::default();
        let every = KvParseOptions { escapes: true, evaluate: None };
        for (name, options) in [("pc", pc), ("all", every)] {
            let r = parse_key_values(text, &options);
            let tree = a![kv_tree(&r.root), all(&r.directives, |d| a![d.base, &d.path])];
            dump(&mut out, &format!("kv.{i}.{name}"), &tree);
        }
    }
    check("kv.txt", out);
}

#[test]
fn entity_lumps() {
    let cases: Vec<String> = serde_json::from_slice(&data("ent.json")).unwrap();
    let mut out = Vec::new();
    for (i, text) in cases.iter().enumerate() {
        for (j, e) in parse_entity_lump(text).iter().enumerate() {
            let props = all(&e.props, |(k, v)| a![k, v]);
            let tree = a![
                props,
                e.classname(),
                e.origin(),
                e.angles(),
                e.brush_model_index(),
                e.get_number("origin", 7.0)
            ];
            dump(&mut out, &format!("ent.{i}.{j}"), &tree);
            for (k, (_, value)) in e.props.iter().enumerate() {
                let o = parse_entity_output(value);
                let tree = a![o.target, o.input, o.parameter, o.delay, o.times_to_fire];
                dump(&mut out, &format!("ent.{i}.{j}.out.{k}"), &tree);
            }
        }
    }
    check("ent.txt", out);
}

#[test]
fn materials() {
    #[derive(serde::Deserialize)]
    struct Cases {
        files: std::collections::HashMap<String, String>,
        cases: Vec<String>,
    }
    let c: Cases = serde_json::from_slice(&data("vmt.json")).unwrap();
    let resolve = |p: &str| c.files.get(p).cloned();
    let pairs = |m: &std::collections::BTreeMap<String, String>| V::A(m.iter().map(|(k, v)| a![k, v]).collect());
    let mut out = Vec::new();
    for (i, text) in c.cases.iter().enumerate() {
        for (with, resolver) in [(0, None), (1, Some(&resolve as vmt::VmtResolver))] {
            let m = vmt::parse_vmt(text, resolver);
            let at = format!("vmt.{i}.{with}");
            let tree = a![
                &m.shader,
                pairs(&m.params),
                all(&m.proxies, |p| a![&p.name, pairs(&p.params)]),
                V::A(m.blocks.iter().map(|(k, v)| a![k, pairs(v)]).collect()),
                &m.includes
            ];
            dump(&mut out, &at, &tree);
            let s = vmt::summarize_vmt(&m);
            let summary = a![
                &s.shader,
                s.base_texture,
                s.base_texture2,
                s.bump_map,
                s.env_map,
                s.detail,
                s.translucent,
                s.alpha_test,
                s.alpha_test_reference,
                s.additive,
                s.no_cull,
                s.self_illum,
                s.vertex_color,
                s.vertex_alpha,
                s.compile_no_draw,
                s.compile_sky,
                s.compile_clip,
                s.compile_player_clip,
                s.compile_water,
                s.compile_trigger,
                s.compile_non_solid,
                s.compile_ladder,
                s.compile_grate,
                s.surface_prop
            ];
            dump(&mut out, &format!("{at}.s"), &summary);
            let numbers = a![m.number("$color2", 9.0), m.vector("$color2"), m.vector("$alphatest")];
            dump(&mut out, &format!("{at}.n"), &numbers);
        }
    }
    check("vmt.txt", out);
}

#[test]
fn collision_model() {
    let p = phy::parse_phy(&data("model.phy")).unwrap();
    let flat = |v: &[Vec3]| V::A(v.iter().flat_map(|v| [v.x, v.y, v.z]).map(V::N).collect());
    let xyz = |v: Vec3| a![v.x, v.y, v.z];
    let solid = |s: &phy::PhySolid| {
        a![s.model_type, xyz(s.mass_center), all(&s.convexes, |c| a![flat(&c.vertices), &c.indices])]
    };
    let mut out = Vec::new();
    dump(&mut out, "phy", &a![p.checksum, all(&p.solids, solid), &p.key_data, kv_tree(&p.key_values)]);
    let (mins, maxs) = phy::phy_bounds(&p).unwrap();
    dump(&mut out, "bounds", &a![xyz(mins), xyz(maxs)]);
    check("phy.txt", out);
}

#[test]
fn model_header() {
    let h = mdl::parse_mdl_header(&data("model.mdl")).unwrap();
    let tree = o! {
        "version": h.version, "checksum": h.checksum, "name": &h.name, "length": h.length,
        "eyePosition": h.eye_position, "illumPosition": h.illum_position, "hullMin": h.hull_min,
        "hullMax": h.hull_max, "viewBBMin": h.view_bb_min, "viewBBMax": h.view_bb_max, "flags": h.flags,
        "numBones": h.num_bones, "numHitboxSets": h.num_hitbox_sets, "numLocalSequences": h.num_local_sequences,
        "numBodyParts": h.num_body_parts, "numLocalAttachments": h.num_local_attachments, "textures": &h.textures,
        "textureDirs": &h.texture_dirs, "numSkinRef": h.num_skin_ref, "numSkinFamilies": h.num_skin_families,
        "skins": &h.skins, "surfaceProp": &h.surface_prop, "keyValues": &h.key_values, "mass": h.mass,
        "contents": h.contents, "numIncludeModels": h.num_include_models,
    };
    let mut out = Vec::new();
    dump(&mut out, "mdl", &tree);
    for s in 0..3 {
        dump(&mut out, &format!("paths.{s}"), &V::from(mdl::mdl_material_paths(&h, s)));
    }
    check("mdl.txt", out);
}
