//! world/map-collision.maps.test.ts: MapCollision on real maps. Needs a Steam install of Team Fortress 2 in
//! `TF2_ROOT`, and passes without looking when there is none.

use source_formats::bsp::{BspFile, DISP_SURF_NORAY_COLL, parse_bsp, tex_info_material};
use source_formats::fs::{DirSource, SearchPaths};
use source_formats::keyvalues::BspEntity;
use source_formats::math::js;
use source_formats::vpk::VpkSource;
use source_sim::collision::CollisionWorld;
use source_sim::collision::map::{MapCollision, MapCollisionOptions, angle_matrix};
use source_sim::collision::prop::{PropResolver, add_bsp_static_props};
use source_sim::constants::*;
use source_sim::math::{Vec3, vec3 as v};
use source_sim::types::TraceResult;
use std::path::PathBuf;

const MAPS: [&str; 5] = ["ctf_2fort", "cp_dustbowl", "pl_badwater", "koth_viaduct", "cp_granary"];

fn root() -> Option<PathBuf> {
    let root = std::env::var_os("TF2_ROOT").filter(|r| !r.is_empty()).map(PathBuf::from);
    if root.is_none() {
        eprintln!("skipped: TF2_ROOT is not set");
    }
    root
}

/// tf (loose, then tf2_misc) then hl2 (hl2_misc), like gameinfo.txt's search paths.
fn game_files(root: &std::path::Path) -> SearchPaths {
    let mut paths = SearchPaths::default();
    paths.0.push(Box::new(DirSource(root.join("tf"))));
    for pack in ["tf/tf2_misc_dir.vpk", "hl2/hl2_misc_dir.vpk"] {
        if let Ok(vpk) = VpkSource::open(&root.join(pack)) {
            paths.0.push(Box::new(vpk));
        }
    }
    paths.0.push(Box::new(DirSource(root.join("hl2"))));
    paths
}

fn read_map(root: &std::path::Path, map: &str) -> BspFile {
    let bytes = std::fs::read(root.join(format!("tf/maps/{map}.bsp"))).expect("the map");
    parse_bsp(&bytes).expect("a BSP")
}

fn load(root: &std::path::Path, bsp: &BspFile, displacements: bool) -> (MapCollision, usize) {
    let options = MapCollisionOptions { displacements: (!displacements).then(Vec::new), ..Default::default() };
    let mut col = MapCollision::new(bsp, options);
    let files = game_files(root);
    let mut resolver = PropResolver::new(&files);
    let props = add_bsp_static_props(&mut col, bsp, |m| resolver.resolve(m));
    (col, props)
}

fn spawns(bsp: &BspFile) -> Vec<(&BspEntity, Vec3)> {
    bsp.entities
        .iter()
        .filter(|e| e.classname().eq_ignore_ascii_case("info_player_teamspawn"))
        .map(|e| {
            let mut words = e.get("origin").unwrap_or("").split_whitespace().map(|w| w.parse().unwrap_or(0.0));
            let mut next = || words.next().unwrap_or(0.0);
            (e, v(next(), next(), next()))
        })
        .collect()
}

fn lcg(seed: u64) -> impl FnMut() -> f64 {
    let mut s = seed;
    move || {
        s = s * 16807 % 2_147_483_647;
        s as f64 / 2_147_483_647.0
    }
}

#[test]
fn every_spawn_has_a_floor_below_and_room_for_a_player() {
    let Some(root) = root() else { return };
    let mut tr = TraceResult::default();
    for map in MAPS {
        let bsp = read_map(&root, map);
        let (col, props) = load(&root, &bsp, true);
        let lump = bsp.static_props.as_ref().expect("static props");
        assert_eq!(props, lump.props.iter().filter(|p| p.solid != 0).count(), "{map}");
        let spawns = spawns(&bsp);
        assert!(spawns.len() > 8, "{map}");
        for (s, o) in spawns {
            // Disabled spawns can be leftovers buried in geometry; the game never uses them.
            if s.get("StartDisabled") == Some("1") {
                continue;
            }
            let start = v(o.x, o.y, o.z + 8.0);
            col.trace_line(start, v(o.x, o.y, o.z - 200.0), MASK_PLAYERSOLID, None, &mut tr);
            assert!(!tr.start_solid && tr.fraction < 1.0, "{map} {o:?}");
            assert!(start.z - tr.end_pos.z < 100.0, "{map} {o:?}");
            assert!(tr.plane.normal.z > 0.7, "{map} {o:?}");
            col.trace_hull(o, o, VEC_HULL_MIN, VEC_HULL_MAX, MASK_PLAYERSOLID, None, &mut tr);
            assert!(!tr.start_solid, "{map} spawn at {o:?}");
        }
    }
}

#[test]
fn line_traces_are_symmetric_through_brushes_and_props() {
    let Some(root) = root() else { return };
    let mut tr = TraceResult::default();
    for map in MAPS {
        let bsp = read_map(&root, map);
        // Displacements are one-sided in Source, so symmetry only holds without them.
        let (col, _) = load(&root, &bsp, false);
        let spawns = spawns(&bsp);
        let mut rnd = lcg(11);
        let (mut blocked, mut asymmetric) = (0, 0);
        for i in 0..2000 {
            let s = spawns[i % spawns.len()].1;
            let a = v(s.x + (rnd() - 0.5) * 400.0, s.y + (rnd() - 0.5) * 400.0, s.z + 20.0 + rnd() * 60.0);
            let b = v(s.x + (rnd() - 0.5) * 3000.0, s.y + (rnd() - 0.5) * 3000.0, s.z + (rnd() - 0.5) * 600.0);
            col.trace_line(a, b, MASK_SHOT, None, &mut tr);
            let ab = tr.fraction < 1.0 || tr.start_solid;
            col.trace_line(b, a, MASK_SHOT, None, &mut tr);
            let ba = tr.fraction < 1.0 || tr.start_solid;
            asymmetric += usize::from(ab != ba);
            blocked += usize::from(ab);
        }
        assert!(blocked > 500, "{map}: {blocked}");
        // DIST_EPSILON widens a brush on the entering side only, so a line grazing an edge within 1/32 unit can hit
        // one way and not the other, as in Source.
        assert!(asymmetric <= 4, "{map}: {asymmetric}");
    }
}

#[test]
fn rays_hit_displacements_from_the_front_with_the_face_material() {
    let Some(root) = root() else { return };
    let mut tr = TraceResult::default();
    for map in MAPS {
        let bsp = read_map(&root, map);
        let (col, _) = load(&root, &bsp, true);
        let (mut tested, mut material, mut on_surface) = (0, 0, 0);
        for d in col.displacements().iter().flatten() {
            if d.flags & DISP_SURF_NORAY_COLL != 0 {
                continue;
            }
            let mid = ((d.size * d.size) >> 1) * 3;
            let p = v(d.positions[mid] as f64, d.positions[mid + 1] as f64, d.positions[mid + 2] as f64);
            let n = v(d.normals[mid] as f64, d.normals[mid + 1] as f64, d.normals[mid + 2] as f64);
            let a = p.ma(4.0, n);
            let b = p.ma(-4.0, n);
            // Displacements often tuck under brushes and props; only test where the ray starts in the open.
            col.trace_line(a, a, MASK_SOLID, None, &mut tr);
            if tr.start_solid {
                continue;
            }
            col.trace_line(a, b, MASK_SOLID, None, &mut tr);
            assert!(!tr.start_solid && tr.fraction < 1.0, "{map}");
            tested += 1;
            let off = tr.end_pos - p;
            on_surface += usize::from(js::hypot(&[off.x, off.y, off.z]) < 1.0);
            let name = tr.surface_name.as_deref().unwrap_or("");
            material += usize::from(name == tex_info_material(&bsp, d.tex_info));
        }
        assert!(tested > 50, "{map}");
        assert!(on_surface as f64 / tested as f64 > 0.9, "{map}");
        assert!(material as f64 / tested as f64 > 0.75, "{map}");
    }
}

#[test]
fn a_point_inside_each_prop_convex_is_solid() {
    let Some(root) = root() else { return };
    let mut tr = TraceResult::default();
    for map in MAPS {
        let bsp = read_map(&root, map);
        let (col, _) = load(&root, &bsp, true);
        let files = game_files(&root);
        let mut resolver = PropResolver::new(&files);
        let (mut tested, mut solid) = (0, 0);
        for p in &bsp.static_props.as_ref().expect("static props").props {
            if p.solid != 6 {
                continue;
            }
            let Some(m) = resolver.resolve(&p.model) else { continue };
            let Some(h) = m.hulls.first() else { continue };
            let n = (h.len() / 3) as f64;
            let c = h.as_chunks::<3>().0.iter().fold(Vec3::ZERO, |sum, q| sum + v(q[0], q[1], q[2]));
            let c = v(c.x / n, c.y / n, c.z / n);
            let r = angle_matrix(p.angles);
            let w = v(
                r[0] * c.x + r[1] * c.y + r[2] * c.z + p.origin.x,
                r[3] * c.x + r[4] * c.y + r[5] * c.z + p.origin.y,
                r[6] * c.x + r[7] * c.y + r[8] * c.z + p.origin.z,
            );
            col.trace_hull(w, w, v(-0.5, -0.5, -0.5), v(0.5, 0.5, 0.5), MASK_SOLID, None, &mut tr);
            tested += 1;
            solid += usize::from(tr.start_solid);
        }
        assert!(tested > 100, "{map}");
        assert!(solid as f64 / tested as f64 > 0.97, "{map}");
    }
}

#[test]
fn ten_thousand_player_hull_traces_of_ctf_2fort_run_well_under_a_second() {
    let Some(root) = root() else { return };
    let bsp = read_map(&root, "ctf_2fort");
    let (col, _) = load(&root, &bsp, true);
    let spawns = spawns(&bsp);
    let mut rnd = lcg(5);
    let rays: Vec<(Vec3, Vec3)> = (0..10_000)
        .map(|i| {
            let s = spawns[i % spawns.len()].1;
            let a = v(s.x + (rnd() - 0.5) * 200.0, s.y + (rnd() - 0.5) * 200.0, s.z + 10.0 + rnd() * 50.0);
            let b = v(s.x + (rnd() - 0.5) * 2000.0, s.y + (rnd() - 0.5) * 2000.0, s.z + (rnd() - 0.5) * 500.0);
            (a, b)
        })
        .collect();
    let mut tr = TraceResult::default();
    let started = std::time::Instant::now();
    let mut hits = 0;
    for &(a, b) in &rays {
        col.trace_hull(a, b, VEC_HULL_MIN, VEC_HULL_MAX, MASK_PLAYERSOLID, None, &mut tr);
        hits += usize::from(tr.fraction < 1.0);
    }
    let spent = started.elapsed();
    eprintln!("ctf_2fort: 10k player-hull traces in {spent:?} ({hits} hit)");
    assert!(hits > 5000);
    // Only an optimized build is held to the time.
    assert!(cfg!(debug_assertions) || spent.as_millis() < 1000);
}
