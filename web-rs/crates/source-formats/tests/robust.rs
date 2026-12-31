//! Damaged files: every reader takes every damaged copy of the test files and gives an answer or an error, with
//! no panic (a test build checks arithmetic too).

use std::path::PathBuf;

use source_formats::bsp::*;
use source_formats::displacement::build_displacements;
use source_formats::model::Model;
use source_formats::{keyvalues, lzma, mdl, phy, vmt, vpk, vtf, zip};

fn data(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

struct Rand(u64);

impl Rand {
    fn next(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
}

/// `count` damaged copies: cut short, bytes changed, and 32-bit fields set to awkward numbers.
fn damaged(original: &[u8], count: usize, mut with: impl FnMut(Vec<u8>)) {
    const AWKWARD: [u32; 9] = [0, 1, 0xffff, 0x7fff_ffff, 0x8000_0000, 0xffff_ffff, 0xffff_fff0, 0x1000_0000, 64];
    let mut r = Rand(0x9e37_79b9_7f4a_7c15);
    with(Vec::new());
    for i in 0..count {
        let mut b = original.to_vec();
        for _ in 0..1 + r.next(4) {
            let at = r.next(b.len());
            // Headers are where the offsets are: half the damage goes to the first bytes.
            let at = if r.next(2) == 0 { at % b.len().min(1200) } else { at };
            match r.next(3) {
                0 => b[at] ^= 1 << r.next(8),
                1 => b[at] = r.next(256) as u8,
                _ => {
                    let v = AWKWARD[r.next(AWKWARD.len())].to_le_bytes();
                    let at = at & !(r.next(2) * 3);
                    for (j, v) in v.into_iter().enumerate() {
                        if let Some(x) = b.get_mut(at + j) {
                            *x = v;
                        }
                    }
                }
            }
        }
        if i % 5 == 0 {
            b.truncate(r.next(b.len()));
        }
        with(b);
    }
}

fn walk(b: &BspFile) {
    build_displacements(b);
    for f in b.faces.iter().take(64) {
        face_vertex_indices(b, f);
        tex_info_material(b, f.tex_info);
    }
    for head in [0, 1, -3, i32::MAX, i32::MIN] {
        find_leaf(b, source_formats::Vec3::new(1.0, 2.0, 3.0), head);
    }
    if let Some(v) = &b.visibility {
        for c in [-1, 0, 1, v.num_clusters - 1] {
            let row = decompress_vis(v, c, 1);
            vis_test(&row, i32::MAX);
        }
    }
    if let Ok(pak) = open_pakfile(b) {
        for e in pak.entries.iter().take(4) {
            let _ = pak.get(&e.path);
        }
    }
}

#[test]
fn damaged_maps() {
    for name in ["random20", "random19", "random21", "disp"] {
        damaged(&data(&format!("{name}.bsp")), 1500, |b| {
            if let Ok(b) = parse_bsp(&b) {
                walk(&b);
            }
        });
    }
}

#[test]
fn damaged_prop_lumps() {
    damaged(&data("sprp.bin"), 3000, |b| {
        let lump = b.get(8..).unwrap_or(&[]);
        for version in [4, 7, 10, 11] {
            let _ = parse_static_props(lump, version);
        }
    });
}

#[test]
fn damaged_textures() {
    let blob = data("vtf.bin");
    for i in [0, 6, 12, 15, 17] {
        let mut at = 0;
        let mut file = &blob[0..0];
        for _ in 0..=i {
            let len = u32::from_le_bytes(blob[at..at + 4].try_into().unwrap()) as usize;
            file = &blob[at + 4..at + 4 + len];
            at += 4 + len;
        }
        damaged(&file[..600], 600, |b| {
            let options = vtf::VtfDecodeOptions { mip: 1, frame: 7, face: 6, slice: 3 };
            let _ = vtf::decode_vtf(&b, Default::default());
            let _ = vtf::decode_vtf(&b, options);
            let _ = vtf::decode_vtf_low_res(&b);
        });
    }
}

#[test]
fn damaged_models() {
    damaged(&data("model.mdl"), 3000, |b| {
        if let Ok(h) = mdl::parse_mdl_header(&b) {
            mdl::mdl_material_paths(&h, 1);
        }
    });
    damaged(&data("model.phy"), 6000, |b| {
        if let Ok(p) = phy::parse_phy(&b) {
            phy::phy_bounds(&p);
        }
    });
    let pack = data("pack.glb");
    damaged(&data("model.glb"), 4000, |b| {
        if let Ok(mut m) = Model::from_glb(&b) {
            let _ = m.add_anim_pack(&pack);
            m.body_from_groups(&m.bodygroups_from_body(i64::MIN));
        }
    });
    let model = Model::from_glb(&data("model.glb")).unwrap();
    damaged(&pack, 3000, |b| {
        let _ = model.clone().add_anim_pack(&b);
    });
}

#[test]
fn damaged_archives() {
    damaged(&data("pak.zip"), 1500, |b| {
        if let Ok(z) = zip::parse_zip(b) {
            for e in z.entries.iter().filter(|e| e.size < 1 << 20) {
                let _ = z.get(&e.path);
            }
        }
    });
    damaged(&data("lzma.0.bin"), 600, |mut b| {
        // Keep the size the header claims small enough to be quick.
        if let Some(high) = b.get_mut(7) {
            *high = 0;
        }
        let _ = lzma::decode_valve_lzma(&b);
    });
    // A directory of one file in the pack's own data.
    let mut dir = Vec::new();
    for v in [vpk::VPK_SIGNATURE, 1, 40] {
        dir.extend(v.to_le_bytes());
    }
    dir.extend(b"txt\0a\0b\0\x01\0\0\0\x02\0\xff\x7f\0\0\0\0\x03\0\0\0\xff\xffhi\0\0\0xyz");
    damaged(&dir, 6000, |b| {
        if let Ok(index) = vpk::parse_vpk_dir(b) {
            for e in &index.entries {
                let _ = index.get(&e.path, |_, _, _| None);
            }
        }
    });
}

#[test]
fn any_text() {
    let words = [
        "{", "}", "\"", " ", "\n", "//", "/*", "*/", "[", "]", "\\", "é", "€", "\u{feff}", "#base", "patch", "include",
        "a", "1e999", "$", "!", "||", "\x1b", ",", "*", "-",
    ];
    let mut r = Rand(77);
    for _ in 0..20_000 {
        let text: String = (0..r.next(30)).map(|_| words[r.next(words.len())]).collect();
        let options = keyvalues::KvParseOptions { escapes: true, ..Default::default() };
        keyvalues::parse_key_values(&text, &options);
        for e in keyvalues::parse_entity_lump(&text) {
            e.origin();
            e.angles();
            e.brush_model_index();
        }
        keyvalues::parse_entity_output(&text);
        let m = vmt::parse_vmt(&text, Some(&|_| Some(text.clone())));
        m.number("a", 0.0);
        m.vector("a");
        keyvalues::js_number(&text);
        keyvalues::js_parse_float(&text);
    }
}
