use source_formats::bsp::parse_bsp;
use source_formats::math::vec3;
use source_render::manifest::{MapManifest, MapMaterial, MapTexture};
use source_render::map_view::{MODEL_INDEX, MapView};
use std::sync::Arc;

#[test]
fn a_map_asks_for_its_textures_and_takes_them() {
    let bsp = parse_bsp(include_bytes!("../../source-formats/tests/data/random20.bsp")).unwrap();
    let mut manifest = MapManifest::default();
    let file = format!("tex/{}.webp", "a".repeat(40));
    manifest.textures.insert("t".into(), MapTexture { file: file.clone(), w: 4, h: 4, alpha: false });
    for data in &bsp.tex_data {
        let name = source_render::geometry::normalize_material_name(&data.name);
        let material =
            MapMaterial { shader: "lightmappedgeneric".into(), base: Some("t".into()), ..MapMaterial::default() };
        manifest.materials.insert(name, material);
    }
    let mut view = MapView::new(Arc::new(bsp), Some(Arc::new(manifest)));
    let wanted = view.wanted();
    assert!(wanted.iter().all(|f| *f == file || f == MODEL_INDEX), "{wanted:?}");
    for f in &wanted {
        view.give(f, if f == MODEL_INDEX { Some(b"{}".as_slice()) } else { Some(b"RIFF".as_slice()) });
    }
    assert!(view.wanted().is_empty());
    assert_eq!(view.waiting(), 0);
    view.set_camera(vec3(0.0, 0.0, 64.0), vec3(0.0, 0.0, 0.0), 90.0);
    assert!(!view.frame(0.0).views.is_empty());
}
