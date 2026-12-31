//! The TypeScript's tests of the readers (lib/tf2-game/formats/*.test.ts), and the GLB reader on files from the
//! model channel's writer (tests/record-glb.py). What tests/compare.rs checks against the TypeScript's own output
//! is not repeated. Tests that need game files read a Steam install from `TF2_ROOT` and pass without one.

use std::path::PathBuf;

use source_formats::binary::decode_text;
use source_formats::bsp::*;
use source_formats::fs::{AssetSource, DirSource, MemorySource, SearchPaths, normalize_game_path};
use source_formats::keyvalues::*;
use source_formats::lzma::*;
use source_formats::math::vec3;
use source_formats::model::Model;
use source_formats::vpk::*;
use source_formats::vtf::*;
use source_formats::zip::*;
use source_formats::{mdl, phy, vmt};

fn data(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn set(b: &mut [u8], at: usize, v: &[u8]) {
    b[at..at + v.len()].copy_from_slice(v);
}
fn f(b: &mut [u8], at: usize, v: f32) {
    set(b, at, &v.to_le_bytes());
}
fn int(b: &mut [u8], at: usize, v: i32) {
    set(b, at, &v.to_le_bytes());
}

// --- BSP ---------------------------------------------------------------------

#[test]
fn bsp_rejects_other_data_and_decodes_color_rgb_exp32() {
    assert!(parse_bsp(&[0; 2048]).is_err());
    let out = rgb_exp32_to_linear(&[255, 128, 0, 0xff], 0); // exponent -1
    assert_eq!(out, vec3(0.5, 128.0 / 255.0 / 2.0, 0.0));
}

#[test]
fn a_v10_sdk_2013_static_prop_lump() {
    let name = "models/props_farm/wooden_barrel.mdl";
    let mut b = vec![0; 4 + 128 + 4 + 2 + 4 + 72];
    int(&mut b, 0, 1);
    set(&mut b, 4, name.as_bytes());
    int(&mut b, 132, 1);
    set(&mut b, 136, &7u16.to_le_bytes());
    int(&mut b, 138, 1);
    let o = 142;
    f(&mut b, o, 10.0);
    f(&mut b, o + 4, 20.0);
    f(&mut b, o + 8, 30.0);
    f(&mut b, o + 16, 90.0); // yaw
    b[o + 30] = 6; // solid
    int(&mut b, o + 32, 2); // skin
    f(&mut b, o + 40, 1500.0); // fade max
    int(&mut b, o + 64, 0x110); // flags
    let lump = parse_static_props(&b, 10).unwrap().unwrap();
    assert_eq!((lump.record_size, lump.leafs.as_slice()), (72, &[7u16][..]));
    let p = &lump.props[0];
    assert_eq!((p.model.as_str(), p.origin, p.angles.y), (name, vec3(10.0, 20.0, 30.0), 90.0));
    assert_eq!((p.solid, p.skin, p.fade_max_dist, p.flags), (6, 2, 1500.0, 0x110));
}

#[test]
fn csgo_static_prop_lumps() {
    for version in [10, 11] {
        let size = if version == 10 { 76 } else { 80 };
        let mut b = vec![0; 4 + 128 + 4 + 4 + size];
        int(&mut b, 0, 1);
        set(&mut b, 4, b"models/props/dust_crate.mdl");
        int(&mut b, 136, 1);
        let o = 140;
        f(&mut b, o, -100.0);
        f(&mut b, o + 4, 200.0);
        f(&mut b, o + 8, 8.0);
        b[o + 30] = 6;
        b[o + 31] = 0x04; // flags (u8 in CS:GO's layout)
        int(&mut b, o + 32, 1);
        f(&mut b, o + 56, 1.0);
        set(&mut b, o + 60, &[1, 2, 3, 4]); // cpu and gpu levels
        set(&mut b, o + 64, &[200, 150, 100, 255]);
        int(&mut b, o + 72, 0x2); // FlagsEx
        if version == 11 {
            f(&mut b, o + 76, 1.5);
        }
        let lump = parse_static_props(&b, version).unwrap().unwrap();
        assert_eq!(lump.record_size, size);
        let p = &lump.props[0];
        assert_eq!((p.origin, p.solid, p.skin), (vec3(-100.0, 200.0, 8.0), 6, 1));
        assert_eq!([p.min_cpu_level, p.max_cpu_level, p.min_gpu_level, p.max_gpu_level], [1, 2, 3, 4]);
        assert_eq!(p.diffuse_modulation, [200, 150, 100, 255]);
        assert_eq!((p.flags, p.uniform_scale), (0x04 | (0x2 << 8), if version == 11 { 1.5 } else { 1.0 }));
    }
}

#[test]
fn a_v21_brush_side_bevel_is_one_byte() {
    let mut b = [0u8; 16];
    b[0] = 5;
    b[7] = 1; // thin
    b[8] = 6;
    b[14] = 1; // bevel
    assert_eq!(read_brush_sides(&b, 21).unwrap().bevel, [0, 1]);
    assert_eq!(read_brush_sides(&b, 20).unwrap().bevel, [256, 1]);
}

#[test]
fn world_lights_of_both_sizes() {
    for (version, size) in [(0, 88), (1, 100)] {
        let mut b = vec![0; size * 2];
        for i in 0..2 {
            let o = i * size;
            f(&mut b, o, 10.0 + i as f32);
            f(&mut b, o + 24, 1.0);
            let after = o + if size == 100 { 48 } else { 36 };
            int(&mut b, after, 7); // cluster
            int(&mut b, after + 4, 2); // spotlight
            f(&mut b, after + 24, 512.0); // radius
        }
        let lights = read_world_lights(&b, version).unwrap();
        assert_eq!(lights.iter().map(|l| l.origin.x).collect::<Vec<_>>(), [10.0, 11.0]);
        assert!(lights.iter().all(|l| l.cluster == 7 && l.kind == 2 && l.radius == 512.0));
    }
}

// --- KeyValues and the entity lump --------------------------------------------

fn block(text: &str) -> KvNode {
    parse_key_values_block(text, &Default::default()).unwrap()
}

#[test]
fn key_values_tokens_blocks_and_comments() {
    let root = parse_key_values(
        "// a comment\n\"Root\"\n{\n key1 value1 // trailing\n \"key 2\" \"value with spaces\"\n Nested{inner \"1\"}\n \
         \"url\" \"http://example.com/a//b\"\n bare http://x.y/z\n }",
        &Default::default(),
    )
    .root;
    let r = root.get("root").unwrap();
    assert!(r.is_block());
    assert_eq!(r.get_string("KEY1", ""), "value1");
    assert_eq!(r.get_string("key 2", ""), "value with spaces");
    assert_eq!(r.get("nested").unwrap().get_number("inner", 0.0), 1.0);
    assert_eq!(r.get_string("url", ""), "http://example.com/a//b");
    assert_eq!(r.get_string("bare", ""), "http://x.y/z");
}

#[test]
fn key_values_repeats_directives_and_conditions() {
    let b = block(r#""x" { "OnTrigger" "a" "ontrigger" "b" "Other" "c" "ONTRIGGER" "d" }"#);
    let values: Vec<_> = b.get_all("onTrigger").map(|n| n.value.as_deref().unwrap()).collect();
    assert_eq!(values, ["a", "b", "d"]);

    let r = parse_key_values("#base \"base.res\"\n#include \"inc.txt\"\n\"a\" { \"b\" \"c\" }", &Default::default());
    let directives: Vec<_> = r.directives.iter().map(|d| (d.base, d.path.as_str())).collect();
    assert_eq!(directives, [(true, "base.res"), (false, "inc.txt")]);
    assert_eq!(r.root.get("a").unwrap().get_string("b", ""), "c");

    let text = r#""s" { "k" "pc" [$WIN32] "k" "console" [$X360] "j" "notx" [!$X360] "blk" [$X360] { "a" "1" } }"#;
    let pc = block(text);
    assert_eq!(pc.get_all("k").map(|n| n.value.clone().unwrap()).collect::<Vec<_>>(), ["pc"]);
    assert_eq!(pc.get_string("j", ""), "notx");
    assert!(pc.get("blk").is_none());
    let all = parse_key_values_block(text, &KvParseOptions { escapes: false, evaluate: None }).unwrap();
    let conditions: Vec<_> = all.get_all("k").map(|n| n.condition.as_deref().unwrap()).collect();
    assert_eq!(conditions, ["$WIN32", "$X360"]);
    assert_eq!(all.get("blk").unwrap().condition.as_deref(), Some("$X360"));
    assert!(evaluate_kv_condition("$X360||$WIN32", &|n| n == "WIN32"));
    assert!(!evaluate_kv_condition("!$WIN32&&$POSIX", &|n| n == "WIN32"));
}

#[test]
fn key_values_escapes_and_malformed_text() {
    assert_eq!(block(r#""a" { "p" "c:\new\tab" }"#).get_string("p", ""), r"c:\new\tab");
    let options = KvParseOptions { escapes: true, ..Default::default() };
    let e = parse_key_values_block(r#""a" { "p" "say \"hi\"\n" }"#, &options).unwrap();
    assert_eq!(e.get_string("p", ""), "say \"hi\"\n");
    let r = parse_key_values(r#""a" { "b" "c" "d""#, &Default::default()).root;
    assert_eq!(r.get("a").unwrap().get_string("b", ""), "c");
    assert_eq!(r.get("a").unwrap().get_string("d", "?"), "");
    assert_eq!(parse_key_values("}}} \"x\" \"y\"", &Default::default()).root.get_string("x", ""), "y");
    let g = block(r#""g" { "FileSystem" { "SearchPaths" { "game" "tf" "game" "hl2" } } }"#);
    let paths = g.find("filesystem/searchpaths").unwrap();
    assert_eq!(paths.get_all("game").map(|n| n.value.clone().unwrap()).collect::<Vec<_>>(), ["tf", "hl2"]);
}

#[test]
fn key_values_nested_past_all_reason() {
    let text = "a {".repeat(100_000);
    assert_eq!(parse_key_values(&text, &Default::default()).root.children.len(), 1);
    assert_eq!(parse_key_values(&"{".repeat(100_000), &Default::default()).root.children.len(), 1);
}

#[test]
fn the_entity_lump() {
    let lump = "{\n\"world_maxs\" \"1 2 3\"\n\"classname\" \"worldspawn\"\n}\n{\n\"origin\" \"-10 20.5 30\"\n\
        \"angles\" \"0 90 0\"\n\"targetname\" \"spawn_red_1\"\n\"classname\" \"info_player_teamspawn\"\n\
        \"TeamNum\" \"2\"\n}\n{\n\"model\" \"*3\"\n\"classname\" \"trigger_multiple\"\n\
        \"OnStartTouch\" \"door,Open,,0,-1\"\n\"OnStartTouch\" \"relay\x1bTrigger\x1b\x1b1.5\x1b1\"\n}\n\
        {\n\"angle\" \"-1\"\n\"classname\" \"info_target\"\n}\n\0";
    let ents = parse_entity_lump(lump);
    let names: Vec<_> = ents.iter().map(BspEntity::classname).collect();
    assert_eq!(names, ["worldspawn", "info_player_teamspawn", "trigger_multiple", "info_target"]);
    let spawn = find_entities(&ents, "INFO_PLAYER_TEAMSPAWN")[0];
    assert_eq!(spawn.origin(), vec3(-10.0, 20.5, 30.0));
    assert_eq!(spawn.angles(), vec3(0.0, 90.0, 0.0));
    assert_eq!(spawn.get_number("teamnum", 0.0), 2.0);
    assert_eq!(ents[2].brush_model_index(), 3);
    let outs: Vec<_> = ents[2].get_all("onstarttouch").map(parse_entity_output).collect();
    let out = |target: &str, input: &str, delay, times_to_fire| EntityOutput {
        target: target.into(),
        input: input.into(),
        parameter: String::new(),
        delay,
        times_to_fire,
    };
    assert_eq!(outs, [out("door", "Open", 0.0, -1.0), out("relay", "Trigger", 1.5, 1.0)]);
    assert_eq!(ents[3].angles(), vec3(-90.0, 0.0, 0.0)); // ANGLE_UP
    assert_eq!(find_entities_by_name(&ents, "spawn_red*").len(), 1);
    let special = parse_entity_lump(r#"{ "classname" "logic_auto" "message" "a { b } // c" }"#);
    assert_eq!(special[0].get("message"), Some("a { b } // c"));
    // A brace where a key should be: the TypeScript never comes back from it.
    assert_eq!(parse_entity_lump("{ { \"a\" \"b\" }").len(), 1);
}

#[test]
fn text_encodings() {
    assert_eq!(decode_text(&[0xef, 0xbb, 0xbf, 0xc3, 0xa9]), "é");
    assert_eq!(decode_text(&[0xff, 0xfe, 0xe9, 0]), "é");
    assert_eq!(decode_text(&[0x80, 0xe9]), "€é");
}

// --- LZMA and zip --------------------------------------------------------------

#[test]
fn lzma_streams_with_different_properties() {
    let raw = data("lzma.raw");
    for i in 0..4 {
        let packed = data(&format!("lzma.{i}.bin"));
        assert!(is_valve_lzma(&packed));
        assert_eq!(decode_valve_lzma(&packed).unwrap(), raw, "stream {i}");
        // Cut short, it gives an error or the right length, never a panic.
        for cut in [17, 20, 100, packed.len() / 2] {
            if let Ok(out) = decode_valve_lzma(&packed[..cut]) {
                assert_eq!(out.len(), raw.len());
            }
        }
    }
    assert!(lzma_decode_raw(&[1, 0, 0, 0, 0], 0, &[93, 0, 0, 1, 0], 10).is_err());
    assert!(lzma_decode_raw(&[0; 8], 0, &[255, 0, 0, 1, 0], 10).is_err());
    assert!(lzma_decode_raw(&[0; 8], 0, &[93, 0, 0, 1, 0], usize::MAX).is_err());
}

#[test]
fn a_pakfile_python_wrote() {
    let raw = data("lzma.raw");
    let zip = parse_zip(data("pak.zip")).unwrap();
    assert_eq!(zip.list("", ""), ["materials/maps/foo.vmt", "readme.txt", "maps/bad.bin"]);
    assert_eq!(zip.list("materials", "vmt"), ["materials/maps/foo.vmt"]);
    assert_eq!(zip.get("MATERIALS\\maps\\foo.vmt").unwrap().unwrap(), raw);
    assert_eq!(zip.get("readme.txt").unwrap().unwrap(), b"hello pakfile");
    assert!(zip.get("nope").unwrap().is_none());
    assert!(zip.get("maps/bad.bin").is_err()); // deflate
    assert!(zip.read("maps/bad.bin").is_none() && zip.exists("maps/bad.bin"));
    assert_eq!(parse_zip(Vec::new()).unwrap().entries.len(), 0);
    assert!(parse_zip(vec![0; 100]).is_err());
}

// --- VPK and the search paths ---------------------------------------------------

struct Fake {
    ext: &'static str,
    dir: &'static str,
    name: &'static str,
    preload: &'static [u8],
    archive: u16,
    offset: u32,
    length: u32,
}

fn build_vpk(version: u32, files: &[&Fake], embedded: &[u8]) -> Vec<u8> {
    let mut tree = Vec::new();
    let string = |t: &mut Vec<u8>, s: &str| {
        t.extend_from_slice(s.as_bytes());
        t.push(0);
    };
    for f in files {
        string(&mut tree, f.ext);
        string(&mut tree, f.dir);
        string(&mut tree, f.name);
        tree.extend(0xdead_beefu32.to_le_bytes());
        tree.extend((f.preload.len() as u16).to_le_bytes());
        tree.extend(f.archive.to_le_bytes());
        tree.extend(f.offset.to_le_bytes());
        tree.extend(f.length.to_le_bytes());
        tree.extend([0xff, 0xff]);
        tree.extend(f.preload);
        string(&mut tree, "");
        string(&mut tree, "");
    }
    string(&mut tree, "");
    let mut out = vec![0; if version == 1 { 12 } else { 28 }];
    int(&mut out, 0, VPK_SIGNATURE as i32);
    int(&mut out, 4, version as i32);
    int(&mut out, 8, tree.len() as i32);
    out.extend(tree);
    out.extend(embedded);
    out
}

const BAR: Fake =
    Fake { ext: "vmt", dir: "materials/Foo", name: "Bar", preload: &[1, 2, 3], archive: 0, offset: 10, length: 4 };
const README: Fake = Fake { ext: "txt", dir: " ", name: "readme", preload: b"AB", archive: 0, offset: 0, length: 0 };
const EMBEDDED: Fake =
    Fake { ext: "res", dir: "resource", name: "embedded", preload: &[], archive: 0x7fff, offset: 2, length: 3 };
const NOEXT: Fake = Fake { ext: " ", dir: "scripts", name: "noext", preload: &[], archive: 1, offset: 0, length: 2 };

#[test]
fn vpk_directories_of_both_versions() {
    for version in [1, 2] {
        let dir = build_vpk(version, &[&BAR, &README, &EMBEDDED, &NOEXT], &[9, 9, 7, 8, 9, 9]);
        let index = parse_vpk_dir(dir).unwrap();
        assert_eq!((index.version, index.len()), (version, 4));
        let zero: Vec<u8> = (100..132).collect();
        let read = |path: &str| {
            let archive = |a: u16, o: u32, l: u32| {
                let data: &[u8] = if a == 0 { &zero } else { &[42, 43] };
                Some(data[o as usize..(o + l) as usize].to_vec())
            };
            index.get(path, archive).unwrap()
        };
        assert_eq!(read("MATERIALS\\foo\\bar.VMT").unwrap(), [1, 2, 3, 110, 111, 112, 113]);
        assert_eq!(read("readme.txt").unwrap(), b"AB");
        assert_eq!(read("resource/embedded.res").unwrap(), [7, 8, 9]);
        assert_eq!(read("scripts/noext").unwrap(), [42, 43]);
        assert!(read("missing.txt").is_none());
        assert_eq!(index.list("materials", "vmt"), ["materials/foo/bar.vmt"]);
        assert_eq!(index.list("", ".txt"), ["readme.txt"]);
        assert_eq!(index.archive_indices(), [0, 1]);
    }
    assert!(parse_vpk_dir(vec![0; 16]).is_err());
    assert_eq!(normalize_game_path(".\\Models//Props\\A.MDL"), "models/props/a.mdl");
}

#[test]
fn search_paths_in_order_past_a_missing_archive() {
    let pack = |version, files: &[&Fake], there: bool| {
        let archive: ArchiveReader = Box::new(move |_, o, l| there.then(|| vec![o as u8; l as usize]));
        Box::new(VpkSource { index: parse_vpk_dir(build_vpk(version, files, &[])).unwrap(), archive })
    };
    let mut loose = MemorySource::default();
    loose.insert("loose.txt", vec![5]);
    let mut paths = SearchPaths(vec![pack(2, &[&BAR], false), pack(1, &[&BAR, &README], true), Box::new(loose)]);
    assert_eq!(&*paths.read("materials/foo/bar.vmt").unwrap(), [1, 2, 3, 10, 10, 10, 10]);
    assert_eq!(&*paths.read("readme.txt").unwrap(), b"AB");
    assert!(paths.exists("loose.txt"));
    assert!(paths.read("nope").is_none());
    let mut front = MemorySource::default();
    front.insert("Readme.TXT", vec![90]);
    paths.0.insert(0, Box::new(front));
    assert_eq!(&*paths.read("readme.txt").unwrap(), b"Z");
}

#[test]
fn a_folder_reads_nothing_outside_it() {
    let dir = DirSource(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests"));
    assert!(dir.read("data/pak.zip").is_some());
    assert!(dir.read("../Cargo.toml").is_none());
    assert!(dir.read(&format!("{}/Cargo.toml", env!("CARGO_MANIFEST_DIR"))).is_none());
}

// --- VMT -----------------------------------------------------------------------

#[test]
fn vmt_shader_params_and_proxies() {
    let m = vmt::parse_vmt(
        r#""VertexLitGeneric" { "$baseTexture" "models/props_farm/wooden_barrel"
        "$BumpMap" "models/props_farm/wooden_barrel_normal" "$translucent" 1 "$alphatestreference" ".7"
        "$color2" "[1 0.5 0.25]" "$selfillumtint" "{255 0 0}" "%compilenodraw" "1" ">=dx90" { "$phong" "1" }
        "Proxies" { "AnimatedTexture" { "animatedtexturevar" "$basetexture" "animatedtextureframerate" 15 }
        "Sine" { "resultVar" "$alpha" } } }"#,
        None,
    );
    assert_eq!(m.shader, "vertexlitgeneric");
    assert_eq!(m.params["$basetexture"], "models/props_farm/wooden_barrel");
    assert_eq!(m.proxies.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["animatedtexture", "sine"]);
    assert_eq!(m.proxies[0].params["animatedtextureframerate"], "15");
    assert_eq!(m.blocks[">=dx90"]["$phong"], "1");
    assert!(m.flag("$TRANSLUCENT") && !m.flag("$additive"));
    assert_eq!(m.number("$alphatestreference", 0.0), 0.7);
    assert_eq!(m.vector("$color2").unwrap(), [1.0, 0.5, 0.25]);
    assert_eq!(m.vector("$selfillumtint").unwrap(), [1.0, 0.0, 0.0]);
    let s = vmt::summarize_vmt(&m);
    assert!(s.translucent && s.compile_no_draw);
    assert_eq!(s.bump_map.as_deref(), Some("models/props_farm/wooden_barrel_normal"));
}

#[test]
fn vmt_patches_and_paths() {
    let resolve = |p: &str| {
        (p == "materials/base/rock.vmt").then(|| {
            r#""LightmappedGeneric" { "$basetexture" "nature/rock" "$surfaceprop" "Rock" "$envmaptint" "[1 1 1]" }"#
                .to_string()
        })
    };
    let m = vmt::parse_vmt(
        r#""patch" { "include" "materials\Base\Rock.vmt" "insert" { "$envmap" "env_cubemap" }
        "replace" { "$surfaceprop" "dirt" "$notthere" "x" } }"#,
        Some(&resolve),
    );
    assert_eq!(m.shader, "lightmappedgeneric");
    assert_eq!(m.params["$basetexture"], "nature/rock");
    assert_eq!(m.params["$envmap"], "env_cubemap");
    assert_eq!(m.params["$surfaceprop"], "dirt");
    assert!(!m.params.contains_key("$notthere"));
    assert_eq!(m.includes, ["materials/base/rock.vmt"]);
    assert_eq!(vmt::parse_vmt(r#""patch" { "include" "x" }"#, None).shader, "patch");
    assert_eq!(vmt::material_path("Maps\\ctf_2fort\\Foo"), "materials/maps/ctf_2fort/foo.vmt");
    assert_eq!(vmt::texture_path("materials/foo/bar.vtf"), "materials/foo/bar.vtf");
    assert_eq!(vmt::texture_path("foo/bar"), "materials/foo/bar.vtf");
}

// --- MDL, PHY and VTF guards ----------------------------------------------------

#[test]
fn other_data_is_refused() {
    assert!(mdl::parse_mdl_header(&[0; 512]).is_err());
    assert!(phy::parse_phy(&[0; 4]).is_err());
    assert!(parse_vtf_header(&[0; 128]).is_err());
}

#[test]
fn dxt_blocks_and_image_sizes() {
    let px = |img: &[u8], x: usize, y: usize| img[(y * 4 + x) * 4..][..4].to_vec();
    // c0 red, c1 blue, c0 > c1: four colours. Row 0 takes 0, 1, 2, 3.
    let dxt1 = [0x00, 0xf8, 0x1f, 0x00, 0b1110_0100, 0, 0, 0];
    let a = decode_image(&dxt1, IMAGE_FORMAT_DXT1, 4, 4).unwrap();
    assert_eq!(px(&a, 2, 0), [170, 0, 85, 255]);
    assert_eq!(px(&a, 3, 0), [85, 0, 170, 255]);
    // c0 <= c1: three colours, and 3 is transparent black.
    let b = decode_image(&[0x1f, 0x00, 0x00, 0xf8, 0b1100_0000, 0, 0, 0], IMAGE_FORMAT_DXT1_ONEBITALPHA, 4, 4);
    assert_eq!(px(&b.unwrap(), 3, 0), [0, 0, 0, 0]);
    let dxt5: Vec<u8> = [255, 0, 0b10_001_000, 0, 0, 0, 0, 0].into_iter().chain(dxt1).collect();
    let d = decode_image(&dxt5, IMAGE_FORMAT_DXT5, 4, 4).unwrap();
    assert_eq!([px(&d, 0, 0)[3], px(&d, 1, 0)[3], px(&d, 2, 0)[3]], [255, 0, 219]);
    assert_eq!(decode_image(&dxt1, IMAGE_FORMAT_DXT1, 2, 1).unwrap().len(), 8);
    assert_eq!(image_size(IMAGE_FORMAT_DXT1, 1, 1), 8);
    assert_eq!(image_size(IMAGE_FORMAT_DXT5, 8, 4), 32);
    assert_eq!(image_size(IMAGE_FORMAT_BGR888, 4, 4), 48);
    assert!(decode_image(&[], IMAGE_FORMAT_RGBA8888, 65535, 65535).is_err());
    assert!(decode_image(&[], IMAGE_FORMAT_DXT1, 65535, 65535).is_err());
}

// --- GLB -------------------------------------------------------------------------

#[test]
fn a_model_from_the_channel_writer() {
    let mut m = Model::from_glb(&data("model.glb")).unwrap();
    assert_eq!(m.name, "models/crate.mdl");
    assert!(m.skinned);
    let bones: Vec<_> = m.bones.iter().map(|b| (b.name.as_str(), b.parent)).collect();
    // As three names nodes: spaces to "_", dots gone.
    assert_eq!(bones, [("bip_pelvis", None), ("bip_handR", Some(0))]);
    assert_eq!(m.bones[1].translation, [0.0, 0.5, 0.0]);

    let mesh = &m.meshes[0];
    assert_eq!(
        (mesh.slot, mesh.bodygroup.as_deref(), mesh.sub, mesh.material),
        (Some(0), Some("hat"), Some(1), Some(0))
    );
    assert_eq!(mesh.indices, [0, 1, 2]);
    assert_eq!(mesh.positions[1], [1.0, 0.0, 0.0]);
    assert_eq!(mesh.uvs[2], [0.0, 1.0]);
    assert_eq!(mesh.joints[1], [1, 0, 0, 0]);
    assert_eq!(mesh.weights[2], [0.5, 0.5, 0.0, 0.0]);

    let mat = &m.materials[0];
    assert_eq!((mat.name.as_str(), mat.alpha_mode.as_str(), mat.alpha_cutoff), ("crate", "MASK", 0.25));
    assert_eq!((mat.double_sided, mat.base_color, mat.emissive), (true, Some(0), Some(1)));
    assert_eq!(mat.extras["shader"], "vertexlitgeneric");
    assert_eq!(m.images[0].uri.as_deref(), Some("../tex/abc.webp"));
    assert_eq!(m.images[1].data.as_deref(), Some(&b"webp-bytes"[..]));

    assert_eq!(m.skins, [vec![0, -1], vec![0, 0]]);
    assert_eq!(m.skin_count(), 2);
    let groups = m.bodygroups_from_body(2);
    assert_eq!((groups["body"], groups["hat"]), (0, 2));
    assert_eq!(m.body_from_groups(&groups), 2);

    assert_eq!((m.attachments[0].bone, m.attachments[0].flags, m.attachments[0].local[15]), (None, 1, 15.0));
    assert_eq!(m.attachments[1].bone, Some(0));
    let hit = &m.hitbox_sets[0].hitboxes[0];
    assert_eq!((hit.bone, hit.group, hit.max), (Some(0), 1, vec3(1.0, 1.0, 1.0)));
    assert_eq!(m.source.eye_position, Some(vec3(0.0, 0.0, 64.0)));
    assert_eq!(m.hull(), (vec3(-1.0, -2.0, 0.0), vec3(1.0, 2.0, 3.0)));
    assert!(m.source.clip_frame.is_none());

    assert_eq!(m.pose_parameters[0].name, "move_x");
    let seq = &m.sequences[0];
    assert_eq!((seq.name.as_str(), seq.looping, seq.activity.as_deref()), ("Idle", true, Some("ACT_IDLE")));
    let blend = seq.blend.as_ref().unwrap();
    assert_eq!(blend.params, [Some("move_x".to_string()), None]);
    assert_eq!(blend.end, [Some(1.0), None]);
    assert_eq!((seq.layers[0].flags, seq.layers[0].start, seq.events[0].event), (16.0, 0.0, 7.0));
    assert_eq!(m.activities["ACT_IDLE"][0].seq, "Idle");
    assert_eq!(m.weightlists[0]["bip_pelvis"], 0.5);

    let clip = &m.clips[0];
    assert_eq!((clip.name.as_str(), clip.fps, clip.frames, clip.ground_speed), ("idle", 2.0, 3.0, 4.5));
    assert_eq!(clip.duration, 1.0);
    assert_eq!(clip.channels.len(), 3);
    assert_eq!(clip.channels[0].translations[1], [0.0, 0.0, 2.0]);
    assert_eq!((clip.channels[1].bone, clip.channels[1].times.len()), (1, 1));
    // Rotations are normalized shorts in the file.
    assert_eq!(clip.channels[2].rotations, [[0.0, 0.0, 0.0, 1.0], [1.0, 0.0, 0.0, 0.0]]);

    m.add_anim_pack(&data("pack.glb")).unwrap();
    assert_eq!(m.clips.len(), 1);
    assert_eq!(m.sequences[0].name, "run");
    // By name: the pack's "bip hand.R" is the model's second bone; its "extra" is nobody's.
    let channels = &m.clips[0].channels;
    assert_eq!((channels.len(), channels[0].bone), (1, 1));
    assert_eq!((m.clips[0].fps, m.clips[0].frames), (30.0, 1.0));
    assert_eq!(m.pose_parameters[0].name, "move_x");
    assert_eq!(m.source.clip_frame, Some([0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0]));
    assert!(Model::from_glb(b"glTF").is_err());
}

// --- a Steam install --------------------------------------------------------------

/// tf loose, tf2_misc, hl2_misc, hl2 loose: gameinfo.txt's "game" search paths.
fn game() -> Option<(PathBuf, SearchPaths)> {
    let root = PathBuf::from(std::env::var_os("TF2_ROOT")?);
    let mut paths = SearchPaths(vec![Box::new(DirSource(root.join("tf")))]);
    for v in ["tf/tf2_misc_dir.vpk", "hl2/hl2_misc_dir.vpk"] {
        if let Ok(source) = VpkSource::open(&root.join(v)) {
            paths.0.push(Box::new(source));
        }
    }
    paths.0.push(Box::new(DirSource(root.join("hl2"))));
    Some((root, paths))
}

fn map(root: &std::path::Path, name: &str) -> BspFile {
    parse_bsp(&std::fs::read(root.join(format!("tf/maps/{name}.bsp"))).unwrap()).unwrap()
}

const MAPS: [&str; 5] = ["ctf_2fort", "cp_dustbowl", "pl_badwater", "koth_viaduct", "cp_granary"];

#[test]
fn tf2_maps() {
    let Some((root, _)) = game() else { return };
    for name in MAPS {
        let b = map(&root, name);
        assert_eq!(b.version, 20, "{name}");
        assert!(b.planes.count > 1000 && b.nodes.count > 1000 && b.brushes.count > 500);
        assert!(b.models.len() > 5 && b.faces.len() > 1000 && b.tex_info.len() > 100);
        for n in 0..b.nodes.count {
            assert!((b.nodes.plane_num[n] as usize) < b.planes.count);
            for &c in &b.nodes.children[n * 2..n * 2 + 2] {
                let (at, limit) = if c >= 0 { (c, b.nodes.count) } else { (-1 - c, b.leafs.count) };
                assert!((at as usize) < limit);
            }
        }
        assert!(b.tex_data.iter().any(|t| t.name.to_lowercase().starts_with("tools/")));
        assert!(!tex_info_material(&b, b.faces[0].tex_info).is_empty());
        assert!(b.leaf_ambient_hdr.as_ref().or(b.leaf_ambient_ldr.as_ref()).unwrap().sample_count > 100);
        assert_eq!(b.entities[0].classname(), "worldspawn");
        let spawns = find_entities(&b.entities, "info_player_teamspawn");
        assert!(spawns.len() > 8);
        assert!(["2", "3"].iter().all(|t| spawns.iter().any(|s| s.get("TeamNum") == Some(t))));
        let props = b.static_props.as_ref().unwrap();
        assert!(props.version == 10 && props.props.len() > 100);
        assert!(props.props.iter().all(|p| [0, 2, 6].contains(&p.solid) && p.origin.x.abs() < 32768.0));
        let vis = b.visibility.as_ref().unwrap();
        let cluster = b.leafs.cluster[find_leaf(&b, spawns[0].origin(), 0)] as i32;
        let row = decompress_vis(vis, cluster, 0);
        let visible = (0..vis.num_clusters).filter(|&c| vis_test(&row, c)).count();
        assert!(vis_test(&row, cluster) && visible > 1 && visible < vis.num_clusters as usize);
        let disps = source_formats::displacement::build_displacements(&b);
        assert!(disps.len() > 50 && disps.iter().all(Option::is_some));
        let pak = open_pakfile(&b).unwrap();
        assert!(pak.entries.len() > 20 && pak.list("materials", "vmt").len() > 5);
        for p in pak.list("", "vtf") {
            decode_vtf(&pak.get(&p).unwrap().unwrap(), Default::default()).unwrap();
        }
    }
}

#[test]
fn tf2_models_and_packs() {
    let Some((root, fs)) = game() else { return };
    let dir = std::fs::read(root.join("tf/tf2_misc_dir.vpk")).unwrap();
    let index = parse_vpk_dir(dir).unwrap();
    assert!(index.version == 2 && index.len() > 50_000);
    let h = mdl::parse_mdl_header(&fs.read("models/props_gameplay/resupply_locker.mdl").unwrap()).unwrap();
    assert_eq!(h.surface_prop, "metal");
    assert_eq!(mdl::mdl_material_paths(&h, 0)[0][0], "materials/models/props_gameplay/resupply_locker.vmt");
    let car = phy::parse_phy(&fs.read("models/props_vehicles/mining_car_metal.phy").unwrap()).unwrap();
    assert!(car.solids[0].convexes.len() > 1);
    assert_eq!(car.key_values.get("solid").unwrap().get_string("surfaceprop", ""), "metal");
    let mut phys = index.list("models/props_", "phy");
    phys.retain(|p| !p.contains("/gibs/"));
    phys.sort();
    let (mut compared, mut matched) = (0, 0);
    for path in phys.iter().take(400) {
        let (Some(mdl), Some(phy)) = (fs.read(&path.replace(".phy", ".mdl")), fs.read(path)) else { continue };
        let h = mdl::parse_mdl_header(&mdl).unwrap();
        let phy = phy::parse_phy(&phy).unwrap();
        let Some((lo, hi)) = phy::phy_bounds(&phy) else { continue };
        if phy.solids.len() != 1 {
            continue;
        }
        compared += 1;
        let close = |a: f64, b: f64, size: f64| (a - b).abs() <= (size * 0.15).max(3.0);
        let (min, max) = (h.hull_min, h.hull_max);
        let ok = close(lo.x, min.x, max.x - min.x)
            && close(lo.y, min.y, max.y - min.y)
            && close(lo.z, min.z, max.z - min.z)
            && close(hi.x, max.x, max.x - min.x)
            && close(hi.y, max.y, max.y - min.y)
            && close(hi.z, max.z, max.z - min.z);
        matched += usize::from(ok);
    }
    assert!(compared > 80 && matched as f64 / compared as f64 > 0.85, "{matched} of {compared}");
}
