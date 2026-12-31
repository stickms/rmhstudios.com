//! The pure parts of the renderer (lib/tf2-game/render/render.test.ts, the model-axes part of
//! entities/entities.test.ts and model-textures.test.ts), and a small map built into a scene.

use source_formats::bsp::{BspFace, BspFile, BspModel, BspTexData, BspTexInfo};
use source_formats::keyvalues::BspEntity;
use source_formats::math::{Vec3, vec3};
use source_render::camera::{SourceCamera, scale_fov_by_width_ratio, source_fov_to_vertical, source_horizontal_fov};
use source_render::coords::{SOURCE_UNIT, camera_rotation, src_to_gl, transform_matrix, transform_matrix_src_axes};
use source_render::geometry::{
    Splittable, atlas_uv, clip_polygon_2d, clusters_visible, disp_luxel_coord, face_leaf_lists, face_luxel_coord,
    face_tex_coord, fan_indices, leaf_clusters, leaves_in_box, normalize_material_name, overlay_tex_coord,
    split_surfaces, unpatch_material_name,
};
use source_render::lighting::{
    AMBIENT_CUBE_SCALE, AmbientOptions, eval_ambient_cube, light_normal_from_props, parse_light_string,
    sample_ambient_cube,
};
use source_render::lightmap::{
    LightmapAtlas, LightmapAtlasOptions, build_lightmap_atlas, decode_rgbe, face_style0_offset,
    lightmap_texel_to_linear, linear_to_lightmap, measure_hdr_scale, pack_rects,
};
use source_render::manifest::MapManifest;
use source_render::matrix::Mat4;
use source_render::model_axes::{
    Bounds3, IDENTITY_ROTATION, PERM_SOURCE_TO_GL, animated_frame, check_posed_frame, detect_axis_rotation,
    frame_matrix_for, implied_bind_rotation, nearest_axis_rotation, rotation_f64,
};
use source_render::sky::SKY_FACE_AXES;
use source_render::textures::{TextureCache, fit_within};
use source_render::world::{WorldOptions, WorldRenderer};
use std::sync::Arc;

fn close(a: f64, b: f64, eps: f64) {
    assert!((a - b).abs() < eps, "{a} is not {b}");
}

fn close3(a: [f64; 3], b: [f64; 3], eps: f64) {
    for k in 0..3 {
        close(a[k], b[k], eps);
    }
}

fn face() -> BspFace {
    BspFace {
        num_edges: 4,
        disp_info: -1,
        styles: [0, 255, 255, 255],
        lightmap_texture_size_in_luxels: [1, 1],
        ..BspFace::default()
    }
}

/// s = x / 2 + 1, t = y / 4 texels; luxels x / 16, y / 16.
fn tex_info(flags: i32) -> BspTexInfo {
    BspTexInfo {
        texture_vecs: vec![0.5, 0.0, 0.0, 1.0, 0.0, 0.25, 0.0, 0.0],
        lightmap_vecs: vec![1.0 / 16.0, 0.0, 0.0, 0.0, 0.0, 1.0 / 16.0, 0.0, 0.0],
        flags,
        tex_data: 0,
    }
}

/// RGBE bytes for a linear value.
fn rgbe(v: f64) -> [u8; 4] {
    if v <= 0.0 {
        return [0; 4];
    }
    let mut e = v.log2().ceil() as i32;
    let mut m = (v * 255.0 / 2f64.powi(e)).round();
    while m > 255.0 {
        e += 1;
        m = (v * 255.0 / 2f64.powi(e)).round();
    }
    [m as u8, m as u8, m as u8, e as u8]
}

#[test]
fn lightmap_encoding_is_the_sdk_table() {
    assert_eq!(linear_to_lightmap(0.0), 0);
    assert_eq!(linear_to_lightmap(1.0), 128);
    assert_eq!(linear_to_lightmap(4.0), (((4095.0 / 1024.0f64).powf(1.0 / 2.2)) * 127.5).round() as u8);
    assert_eq!(linear_to_lightmap(100.0), linear_to_lightmap(4.0));
    assert_eq!(linear_to_lightmap(-1.0), 0);
    assert_eq!(linear_to_lightmap(f64::NAN), 0);
    for l in [0.05, 0.2, 0.5, 1.0, 1.5, 2.5, 3.9] {
        let back = lightmap_texel_to_linear(linear_to_lightmap(l));
        assert!((back - l).abs() / l < 0.03);
    }
    let mut out = [0.0f32; 3];
    decode_rgbe(&[255, 128, 0, 0], 0, &mut out);
    close(out[0].into(), 1.0, 1e-6);
    close(out[1].into(), 128.0 / 255.0, 1e-6);
    decode_rgbe(&[255, 255, 255, 0xff], 0, &mut out);
    close(out[0].into(), 0.5, 1e-6);
    decode_rgbe(&[255, 255, 255, 2], 0, &mut out);
    close(out[0].into(), 4.0, 1e-6);
}

#[test]
fn hdr_calibration_is_the_median_ratio() {
    let f = BspFace { lightmap_texture_size_in_luxels: [3, 3], ..face() };
    let mut bsp = BspFile {
        faces: vec![f.clone(); 4],
        faces_hdr: vec![f.clone(); 4],
        lighting: (0..16).flat_map(|_| rgbe(0.4)).collect(),
        lighting_hdr: (0..16).flat_map(|_| rgbe(0.2)).collect(),
        ..BspFile::default()
    };
    close(measure_hdr_scale(&bsp, 1).unwrap(), 2.0, 0.05);
    bsp.faces = vec![f];
    bsp.lighting.clear();
    assert!(measure_hdr_scale(&bsp, 1).is_none());
}

#[test]
fn packed_rectangles_do_not_overlap() {
    let mut sizes = Vec::new();
    for i in 0..200usize {
        sizes.extend([1 + (i * 7) % 17, 1 + (i * 13) % 11]);
    }
    sizes.extend([0, 0]);
    let p = pack_rects(&sizes, 1024, 1).unwrap();
    let n = sizes.len() / 2;
    assert_eq!(p.xy[(n - 1) * 2], -1);
    let mut rects = Vec::new();
    for i in 0..n - 1 {
        let (x, y) = (p.xy[i * 2] as usize, p.xy[i * 2 + 1] as usize);
        let (w, h) = (sizes[i * 2], sizes[i * 2 + 1]);
        assert!(x >= 1 && y >= 1 && x + w < p.width && y + h < p.height);
        rects.push([x - 1, y - 1, x + w + 1, y + h + 1]);
    }
    for (a, r) in rects.iter().enumerate() {
        for s in &rects[a + 1..] {
            assert!(!(r[0] < s[2] && s[0] < r[2] && r[1] < s[3] && s[1] < r[3]));
        }
    }
    assert!(p.width.is_power_of_two() && p.height.is_power_of_two());
    assert!(pack_rects(&[5000, 10], 4096, 1).is_none());
}

#[test]
fn atlas_blocks_borders_and_white() {
    let f0 = BspFace { styles: [5, 0, 255, 255], light_ofs: 0, ..face() };
    let f1 = BspFace { tex_info: 1, light_ofs: 32, ..face() };
    let mut bytes = Vec::new();
    for v in [0.1, 1.0, 2.0] {
        bytes.extend((0..4).flat_map(|_| rgbe(v)));
    }
    bytes.extend((0..12).flat_map(|_| rgbe(0.01)));
    assert_eq!(face_style0_offset(&f0, false), Some(16));
    assert_eq!(face_style0_offset(&f1, true), Some(32));
    let mut bsp = BspFile {
        faces: vec![f0, f1, BspFace { light_ofs: -1, ..face() }],
        tex_info: vec![tex_info(0), tex_info(0x800)],
        lighting: bytes,
        ..BspFile::default()
    };
    let atlas = build_lightmap_atlas(&bsp, LightmapAtlasOptions::default());
    assert_eq!(atlas.luxels, 8);
    assert_eq!(atlas.face_xy[4], -1);
    let px = |a: &LightmapAtlas, x: i32, y: i32| a.data[(y as usize * a.width + x as usize) * 4];
    let (x0, y0, x1, y1) = (atlas.face_xy[0], atlas.face_xy[1], atlas.face_xy[2], atlas.face_xy[3]);
    assert_eq!(px(&atlas, x0, y0), linear_to_lightmap(1.0));
    assert_eq!(px(&atlas, x0 - 1, y0 - 1), linear_to_lightmap(1.0));
    assert_eq!(px(&atlas, x0 + 2, y0 + 1), linear_to_lightmap(1.0));
    assert_eq!(px(&atlas, x1 + 1, y1 + 1), linear_to_lightmap(2.0));
    assert_eq!(px(&atlas, atlas.white[0] as i32, atlas.white[1] as i32), linear_to_lightmap(1.0));
    bsp.lighting_hdr = bsp.lighting.clone();
    bsp.faces_hdr = bsp.faces.clone();
    let scaled = build_lightmap_atlas(&bsp, LightmapAtlasOptions { hdr: true, scale: 2.0, max_size: 4096 });
    assert_eq!(px(&scaled, scaled.face_xy[0], scaled.face_xy[1]), linear_to_lightmap(2.0));
}

#[test]
fn face_math() {
    let mut out = Vec::new();
    fan_indices(3, 0, &mut out);
    assert_eq!(out, [0, 2, 1]);
    out.clear();
    fan_indices(4, 10, &mut out);
    assert_eq!(out, [10, 12, 11, 10, 13, 12]);
    let ti = tex_info(0);
    let td = BspTexData { width: 64, height: 32, ..BspTexData::default() };
    assert_eq!(face_tex_coord(&ti, Some(&td), [10.0, 8.0, 0.0]), [6.0 / 64.0, 2.0 / 32.0]);
    let f = BspFace { lightmap_texture_mins_in_luxels: [2, -1], ..face() };
    assert_eq!(face_luxel_coord(&ti, &f, [64.0, 32.0, 0.0]), [2.5, 3.5]);
    let atlas = LightmapAtlas { width: 256, height: 128, ..LightmapAtlas::default() };
    assert_eq!(atlas_uv(&atlas, 10, 20, [2.5, 3.5]), [12.5 / 256.0, 23.5 / 128.0]);
    assert_eq!(disp_luxel_coord(0, 0, 5, 7.0, 3.0), [0.5, 0.5]);
    assert_eq!(disp_luxel_coord(4, 0, 5, 7.0, 3.0), [0.5, 3.5]);
    assert_eq!(disp_luxel_coord(4, 4, 5, 7.0, 3.0), [7.5, 3.5]);
    assert_eq!(disp_luxel_coord(0, 4, 5, 7.0, 3.0), [7.5, 0.5]);
    assert_eq!(disp_luxel_coord(2, 2, 5, 7.0, 3.0), [4.0, 2.0]);
}

struct S(f64);
impl Splittable for S {
    fn triangles(&self) -> usize {
        10
    }
    fn centre(&self) -> [f64; 3] {
        [self.0, 0.0, 0.0]
    }
}

#[test]
fn splits_at_the_triangle_median() {
    let parts = split_surfaces((0..10).map(|i| S(f64::from(i) * 100.0)).collect(), 30);
    assert_eq!(parts.iter().map(Vec::len).sum::<usize>(), 10);
    for p in &parts {
        assert!(p.len() * 10 <= 30);
        assert_eq!(p[p.len() - 1].0 - p[0].0, (p.len() - 1) as f64 * 100.0);
    }
    assert_eq!(split_surfaces((0..10).map(|i| S(f64::from(i))).collect(), 1000).len(), 1);
}

#[test]
fn material_names() {
    assert_eq!(normalize_material_name("Materials\\Concrete\\Wall.vmt"), "concrete/wall");
    assert_eq!(unpatch_material_name("maps/ctf_2fort/concrete/wall_c_-123_456_78"), Some("concrete/wall_c"));
    assert_eq!(unpatch_material_name("maps/ctf_2fort/nature/blend_wvt_patch"), Some("nature/blend"));
    assert_eq!(unpatch_material_name("concrete/wall"), None);
}

/// One node splitting on x = 0: front (x ≥ 0) leaf 0, back leaf 1.
fn two_leaves() -> BspFile {
    let mut bsp = BspFile { leaf_faces: vec![0, 0, 1], faces: vec![face(), face()], ..BspFile::default() };
    bsp.nodes.plane_num = vec![0];
    bsp.nodes.children = vec![-1, -2];
    bsp.planes.normal = vec![1.0, 0.0, 0.0];
    bsp.planes.dist = vec![0.0];
    bsp.leafs.count = 2;
    bsp.leafs.cluster = vec![3, 9];
    bsp.leafs.area = vec![1, 1];
    bsp.leafs.first_leaf_face = vec![0, 1];
    bsp.leafs.num_leaf_faces = vec![1, 2];
    bsp
}

#[test]
fn leaves_and_the_pvs() {
    let bsp = two_leaves();
    let sorted = |mn: [f64; 3], mx: [f64; 3]| {
        let mut l = leaves_in_box(&bsp, mn, mx, 0);
        l.sort_unstable();
        l
    };
    assert_eq!(sorted([1.0, 0.0, 0.0], [2.0, 1.0, 1.0]), [0]);
    assert_eq!(sorted([-2.0, 0.0, 0.0], [-1.0, 1.0, 1.0]), [1]);
    assert_eq!(sorted([-1.0, 0.0, 0.0], [1.0, 1.0, 1.0]), [0, 1]);
    let fl = face_leaf_lists(&bsp);
    let mut first = fl.of(0).to_vec();
    first.sort_unstable();
    assert_eq!(first, [0, 1]);
    assert_eq!(fl.of(1), [1]);
    assert_eq!(leaf_clusters(&bsp, &[1, 0, 1]), [3, 9]);
    let row = [0u8, 1 << 1];
    assert!(clusters_visible(&row, &[3, 9]));
    assert!(!clusters_visible(&row, &[3]));
    assert!(clusters_visible(&row, &[]));
}

#[test]
fn camera_and_transforms() {
    close(scale_fov_by_width_ratio(90.0, 1.0), 90.0, 1e-9);
    close(source_horizontal_fov(90.0, 4.0 / 3.0), 90.0, 1e-9);
    close(source_horizontal_fov(90.0, 16.0 / 9.0), 106.26, 0.05);
    close(source_horizontal_fov(90.0, 1.6), 100.39, 0.05);
    close(source_fov_to_vertical(90.0), 73.74, 0.05);
    let h = source_horizontal_fov(75.0, 21.0 / 9.0);
    let v = 2.0 * ((h.to_radians() / 2.0).tan() / (21.0 / 9.0)).atan().to_degrees();
    close(v, source_fov_to_vertical(75.0), 1e-6);

    let look = |p: f64, y: f64| camera_rotation(vec3(p, y, 0.0)).transform_vector([0.0, 0.0, -1.0]);
    close3(look(0.0, 0.0), [0.0, 0.0, 1.0], 1e-9);
    close3(look(0.0, 90.0), [1.0, 0.0, 0.0], 1e-9);
    close3(look(90.0, 0.0), [0.0, -1.0, 0.0], 1e-9);
    close(camera_rotation(vec3(0.0, 37.0, 0.0)).transform_vector([0.0, 1.0, 0.0])[1], 1.0, 1e-9);

    let origin = vec3(100.0, -50.0, 20.0);
    let angles = vec3(10.0, 70.0, -5.0);
    let a = transform_matrix(origin, angles, 1.5);
    let b = transform_matrix_src_axes(origin, angles, 1.5);
    let p = vec3(3.0, -7.0, 11.0);
    let gl = src_to_gl(p).map(|v| v / SOURCE_UNIT);
    close3(a.transform_point(gl), b.transform_point([p.x, p.y, p.z]), 1e-9);
    let yaw = transform_matrix_src_axes(Vec3::ZERO, vec3(0.0, 90.0, 0.0), 1.0);
    close(yaw.transform_point([1.0, 0.0, 0.0])[0], 1.0, 1e-9);

    // The view matrix undoes the camera's place.
    let mut cam = SourceCamera::default();
    cam.set(origin, angles, 0.0);
    close3(cam.view().transform_point(cam.position()), [0.0; 3], 1e-9);

    // Sky faces seen from inside: right × up = −forward.
    for [c, u, v] in SKY_FACE_AXES {
        let cross = vec3(u[0], u[1], u[2]).cross(vec3(v[0], v[1], v[2]));
        close(cross.dot(vec3(c[0], c[1], c[2])), -1.0, 1e-9);
    }
}

#[test]
fn ambient_cubes_and_the_sun() {
    let cube = |v: f64| (0..6).flat_map(move |_| rgbe(v));
    let mut bsp = two_leaves();
    bsp.leafs.mins = vec![0, 0, 0, -100, 0, 0];
    bsp.leafs.maxs = vec![255, 255, 255, 0, 100, 100];
    bsp.leaf_ambient_ldr = Some(source_formats::bsp::BspLeafAmbient {
        index: vec![2, 0, 0, 0],
        cubes: cube(0.001).chain(cube(0.003)).collect(),
        positions: vec![0, 0, 0, 255, 0, 0],
        sample_count: 2,
    });
    let at = |x: f64| {
        let opts = AmbientOptions { leaf: Some(0), ..AmbientOptions::default() };
        sample_ambient_cube(&bsp, vec3(x, 0.0, 0.0), opts).unwrap()
    };
    let decoded = |v: f64| {
        let mut q = [0.0f32; 3];
        decode_rgbe(&rgbe(v), 0, &mut q);
        f64::from(q[0]) * AMBIENT_CUBE_SCALE
    };
    let (near, far) = (decoded(0.001), decoded(0.003));
    let (w0, w1) = (0.5, 1.0 / (254.0 * 254.0 + 1.0));
    close(at(1.0)[0].into(), (near * w0 + far * w1) / (w0 + w1), 1e-5);
    close(at(127.5)[4].into(), (near + far) / 2.0, 1e-5);

    let c: [f32; 18] = std::array::from_fn(|i| (i / 3 + 1) as f32);
    close(eval_ambient_cube(&c, [1.0, 0.0, 0.0])[0], 1.0, 1e-9);
    close(eval_ambient_cube(&c, [0.0, -1.0, 0.0])[0], 4.0, 1e-9);
    let s = std::f64::consts::FRAC_1_SQRT_2;
    close(eval_ambient_cube(&c, [0.0, s, -s])[0], 4.5, 1e-9);

    close(parse_light_string("255 255 255 200").unwrap()[0], 200.0 / 255.0, 1e-9);
    let g = parse_light_string("128 64 0").unwrap();
    close(g[0], (128.0 / 255.0f64).powf(2.2), 1e-9);
    assert_eq!(g[2], 0.0);
    assert!(parse_light_string("").is_none());
    close(light_normal_from_props([0.0; 3], 0.0, -90.0)[2], -1.0, 1e-9);
    let n = light_normal_from_props([-45.0, 90.0, 0.0], 0.0, 0.0);
    close(n[1], s, 1e-9);
    close(n[2], -s, 1e-9);
}

#[test]
fn overlays() {
    let quad = [[-2.0, -2.0], [-2.0, 2.0], [2.0, 2.0], [2.0, -2.0]];
    let face_cw = [[0.0, 0.0], [0.0, 4.0], [4.0, 4.0], [4.0, 0.0]];
    let area = |p: &[[f64; 2]]| {
        let n = p.len();
        (0..n).map(|i| p[i][0] * p[(i + 1) % n][1] - p[(i + 1) % n][0] * p[i][1]).sum::<f64>().abs() / 2.0
    };
    close(area(&clip_polygon_2d(&quad, &face_cw)), 4.0, 1e-9);
    let mut back = face_cw;
    back.reverse();
    close(area(&clip_polygon_2d(&quad, &back)), 4.0, 1e-9);
    assert!(clip_polygon_2d(&quad, &face_cw.map(|[x, y]| [x + 10.0, y])).is_empty());
    let corners = [[-2.0, -1.0], [-2.0, 1.0], [2.0, 1.0], [2.0, -1.0]];
    let at = |p| overlay_tex_coord(&corners, [0.0, 1.0], [0.0, 1.0], p);
    assert_eq!(at([-2.0, -1.0]), [0.0, 0.0]);
    assert_eq!(at([2.0, 1.0]), [1.0, 1.0]);
    assert_eq!(at([0.0, 0.0]), [0.5, 0.5]);
}

fn bounds(min: [f64; 3], max: [f64; 3]) -> Bounds3 {
    Bounds3 { min, max }
}

fn units(min: [f64; 3], max: [f64; 3]) -> Bounds3 {
    bounds(min.map(|v| v * SOURCE_UNIT), max.map(|v| v * SOURCE_UNIT))
}

#[test]
fn model_axes() {
    let hull = units([-19.0, -16.0, -3.0], [6.0, 16.0, 83.0]);
    let body = bounds([-0.29, 0.27, -0.3], [0.29, 1.34, 0.08]);
    assert_eq!(detect_axis_rotation(&hull, &body, None), PERM_SOURCE_TO_GL);
    let kit = units([-15.0, -15.0, 0.0], [15.0, 15.0, 26.0]);
    let glb = bounds([-0.17, -0.23, 0.04], [0.16, 0.23, 0.49]);
    assert_eq!(detect_axis_rotation(&kit, &glb, None), IDENTITY_ROTATION);
    let rocket = units([-18.6, -3.7, -3.7], [18.6, 3.7, 3.7]);
    let glb = bounds([-0.065, -0.349, -0.065], [0.065, 0.349, 0.065]);
    assert_eq!(detect_axis_rotation(&rocket, &glb, None)[3].abs(), 1);

    let identity = |m: Mat4| m.0.iter().zip(Mat4::IDENTITY.0).for_each(|(a, b)| close(*a, b, 1e-9));
    identity(frame_matrix_for(&rotation_f64(PERM_SOURCE_TO_GL)));
    let source = frame_matrix_for(&rotation_f64(IDENTITY_ROTATION));
    close(source.transform_point([0.0, 0.0, 10.0])[1], 10.0, 1e-9);

    let s = std::f64::consts::FRAC_1_SQRT_2;
    assert_eq!(nearest_axis_rotation(&[0.9, 0.1, 0.0, -0.1, 0.9, 0.0, 0.0, 0.0, 1.0]), Some(IDENTITY_ROTATION));
    assert_eq!(nearest_axis_rotation(&[0.7, 0.7, 0.0, -0.7, 0.7, 0.0, 0.0, 0.0, 1.0]), None);

    // Portal's round elevator: the root bound 90° about X, the idle at identity.
    let rest = [s, 0.0, 0.0, s];
    let idle = [0.0, 0.0, 0.0, 1.0];
    let implied = implied_bind_rotation(rest, idle).unwrap();
    assert_eq!(implied, [0, 1, 0, -1, 0, 0, 0, 0, 1]);
    let lift = units([-98.5858, -100.309, -1.7223], [103.4078, 99.6862, 142.9492]);
    let lift_glb = bounds([-1.84785, -1.84785, -0.0328], [1.854201, 1.854207, 2.68238]);
    let doors = units([-109.4765, -45.6795, -0.4456], [45.6795, 109.4765, 161.9556]);
    let doors_glb = bounds([0.0, 0.0, -0.00366], [1.77927, 1.77927, 1.98573]);
    assert_eq!(detect_axis_rotation(&lift, &lift_glb, None), IDENTITY_ROTATION);
    assert_ne!(detect_axis_rotation(&doors, &doors_glb, None), implied);
    assert_eq!(detect_axis_rotation(&lift, &lift_glb, Some(implied)), implied);
    assert_eq!(detect_axis_rotation(&doors, &doors_glb, Some(implied)), implied);
    assert_eq!(detect_axis_rotation(&hull, &body, Some(implied)), PERM_SOURCE_TO_GL);
    identity(animated_frame(frame_matrix_for(&rotation_f64(implied)), rest, idle));
    assert_eq!(implied_bind_rotation(rest, rest), None);

    // v_portalgun: the guess turns the idle out of the hull, so the bind frame stays.
    let guess =
        Mat4::from_rows([[1.0, 0.0, 0.0, 0.0], [0.0, 0.0, -1.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0]]);
    let gun =
        [[0.0, -16.4, 11.5], [-8.2, -11.3, 7.3], [-6.3, -9.4, 29.5]].map(|p: [f64; 3]| p.map(|v| v * SOURCE_UNIT));
    let frame = check_posed_frame(Mat4::IDENTITY, guess, &gun, [-2.4, -12.5, -16.4], [37.4, 1.0, 5.3]);
    assert_eq!(frame, Mat4::IDENTITY);
}

#[test]
fn textures_are_shared_and_counted() {
    assert_eq!(fit_within(256, 512, 256), (128, 256));
    assert_eq!(fit_within(100, 40, 256), (100, 40));
    assert_eq!(fit_within(4096, 1, 512), (512, 1));
    let mut scene = gl::Scene::new();
    let mut cache = TextureCache::new("/assets/");
    let a = cache.acquire(&mut scene, None, "tex/a.webp");
    assert!(cache.acquire(&mut scene, None, "tex/a.webp") == a);
    cache.release(&mut scene, "tex/a.webp");
    assert!(scene.get_texture(a).is_some());
    cache.release(&mut scene, "tex/a.webp");
    assert!(scene.get_texture(a).is_none() && cache.is_empty());
}

#[test]
fn a_manifest_is_checked() {
    let sha = "a".repeat(64);
    let tex = "b".repeat(40);
    let json = |bsp: &str| {
        format!(
            r#"{{"v":1,"game":"tf2","map":"m","bsp":"{bsp}","bspBytes":1,"lighting":"ldr",
            "materials":{{"a/b":{{"shader":"lightmappedgeneric","base":"a/b","color":[0.5,0.5,0.5],"blendModulate":"x"}}}},
            "textures":{{"a/b":{{"file":"tex/{tex}.webp","w":4,"h":2,"alpha":false}}}},
            "sky":null,"props":{{}},"hulls":null,"nav":null}}"#
        )
    };
    let m = MapManifest::parse(json(&format!("maps/{sha}.bsp")).as_bytes()).unwrap();
    assert_eq!(m.materials["a/b"].blend_modulate.as_deref(), Some("x"));
    assert!(MapManifest::parse(json("../x.bsp").as_bytes()).is_err());
}

/// A floor face in front of the camera, in a map of two leaves: built, culled, moved and taken out again.
#[test]
fn a_small_map_becomes_a_scene() {
    let mut bsp = two_leaves();
    bsp.faces = vec![BspFace { first_edge: 0, num_edges: 4, ..face() }];
    bsp.faces[0].light_ofs = 0;
    bsp.lighting = (0..4).flat_map(|_| rgbe(1.0)).collect();
    bsp.tex_info = vec![tex_info(0)];
    bsp.tex_data = vec![BspTexData { name: "CONCRETE/FLOOR".into(), width: 64, height: 64, ..BspTexData::default() }];
    bsp.vertexes = vec![1.0, 0.0, 0.0, 1.0, 64.0, 0.0, 64.0, 64.0, 0.0, 64.0, 0.0, 0.0];
    bsp.edges = vec![0, 1, 1, 2, 2, 3, 3, 0];
    bsp.surf_edges = vec![0, 1, 2, 3];
    bsp.leaf_faces = vec![0];
    bsp.leafs.first_leaf_face = vec![0, 0];
    bsp.leafs.num_leaf_faces = vec![1, 0];
    bsp.models = vec![BspModel { num_faces: 1, ..BspModel::default() }];
    bsp.entities = vec![BspEntity { props: vec![("classname".into(), "worldspawn".into())] }];
    let mut scene = gl::Scene::new();
    let mut world = WorldRenderer::new(&mut scene, Arc::new(bsp), None, None, "/assets/", &WorldOptions::default());
    assert_eq!((world.stats.chunks, world.stats.vertices, world.stats.triangles), (1, 4, 2));
    let mut camera = SourceCamera::default();
    camera.set(vec3(8.0, 8.0, 32.0), Vec3::ZERO, 90.0);
    world.update(&mut scene, &camera, 1.0);
    assert_eq!(world.stats.leaf, Some(0));
    // The sky and the world.
    assert_eq!(world.frame(&scene, &camera, 54.0).views.len(), 2);
    assert_eq!(scene[world.root].children().len(), 1);
    world.dispose(&mut scene);
}
