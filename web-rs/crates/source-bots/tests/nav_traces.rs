//! The mesh, its file and the paths over it against the TypeScript's (`traces/nav.ts`).

mod support;

use std::sync::Arc;

use source_bots::nav::generate::{NAV_HULL_CS, NAV_HULL_TF, NavGenOptions, NavGenerator};
use source_bots::nav::{BlockerKind, NavError, NavMesh, decode_nav_mesh, encode_nav_mesh};
use source_bots::path::{NavPath, PathCost, Pathfinder};
use source_formats::math::{Vec3, vec3};
use source_sim::collision::MapWorld;
use support::*;

fn area(a: Option<usize>) -> f64 {
    a.map_or(-1.0, |a| a as f64)
}

fn mesh_hash(m: &NavMesh) -> f64 {
    let d = &m.data;
    let mut all = vec![d.cell_size, m.len() as f64, d.sector_count as f64];
    let mut add = |more: Vec<f64>| all.extend(more);
    let i16s = |v: &[i16]| v.iter().map(|&v| v.into()).collect();
    let f32s = |v: &[f32]| v.iter().map(|&v| v.into()).collect();
    let u32s = |v: &[u32]| v.iter().map(|&v| v.into()).collect();
    let u8s = |v: &[u8]| v.iter().map(|&v| v.into()).collect();
    for v in [&d.gx0, &d.gy0, &d.gx1, &d.gy1] {
        add(i16s(v));
    }
    for v in [&d.cz, &d.dzdx, &d.dzdy] {
        add(f32s(v));
    }
    add(u32s(&d.attrs));
    add(i16s(&d.blocker));
    add(d.sector.iter().map(|&v| v.into()).collect());
    add(u32s(&d.conn_start));
    add(u32s(&d.conn_to));
    add(u8s(&d.conn_type));
    add(f32s(&d.portal));
    add(u8s(&d.vis));
    for v in [&m.min_x, &m.min_y, &m.max_x, &m.max_y, &m.cx, &m.cy] {
        add(f32s(v));
    }
    for p in &d.pois {
        add(vec![p.kind.into(), p.team.into(), hash_string(&p.name), p.index.into()]);
        add(vec![p.pos.x, p.pos.y, p.pos.z, area(p.area)]);
    }
    for b in &d.blockers {
        let flag = |on: bool| f64::from(u8::from(on));
        add(vec![b.model as f64, flag(b.kind == BlockerKind::Brush), flag(b.trigger_controlled), b.owner_team.into()]);
    }
    hash(&all)
}

fn lookups(mesh: &NavMesh, r: &mut dyn FnMut() -> f64) -> f64 {
    let mut out = Vec::new();
    for i in 0..2000 {
        let p = spot(r);
        let a = mesh.area_at(p);
        let near = mesh.nearest_area(p, 50.0 + r() * 400.0);
        out.extend([area(a), area(near), area(mesh.area_within(p, 80.0, 40.0))]);
        if let Some(near) = near {
            out.extend([mesh.z_at(near, p.x, p.y), mesh.area_size(near)]);
        }
        if i % 20 == 0 {
            let q = spot(r);
            let (mins, maxs) = (vec3(p.x.min(q.x), p.y.min(q.y), -50.0), vec3(p.x.max(q.x), p.y.max(q.y), p.z));
            out.extend(mesh.areas_in_box(mins, maxs).into_iter().map(|a| a as f64));
            if let (Some(a), Some(near)) = (a, near) {
                out.push(f64::from(u8::from(mesh.is_potentially_visible(a, near))));
                out.push(area(mesh.connection_between(a, near)));
            }
        }
    }
    hash(&out)
}

fn spot(r: &mut dyn FnMut() -> f64) -> Vec3 {
    vec3((r() - 0.5) * 3200.0, (r() - 0.5) * 1900.0, r() * 300.0 - 100.0)
}

fn paths(mesh: Arc<NavMesh>, world: &mut Still, r: &mut dyn FnMut() -> f64) -> f64 {
    let mut out = Vec::new();
    let mut find = Pathfinder::new(mesh.clone(), true);
    let mut path = NavPath::default();
    let count = mesh.len() as f64;
    for i in 0..600 {
        world.curtime += r() * 3.0;
        let any = |r: &mut dyn FnMut() -> f64| (r() * count).floor() as usize;
        if r() < 0.3 {
            let team = 2 + (r() * 2.0).floor() as i32;
            let a = any(r);
            find.danger.add(team, a, 1.0 + r(), world.curtime);
        }
        if r() < 0.1 {
            let blocker = mesh.data.blockers[(r() * mesh.data.blockers.len() as f64).floor() as usize];
            world.map.set_model_solid(blocker.model, r() < 0.6);
        }
        let start = any(r);
        let goal = if r() < 0.05 { None } else { Some(any(r)) };
        // The other side draws the numbers of the spot too.
        let to = match goal {
            Some(goal) if r() < 0.5 => {
                spot(r);
                mesh.center(goal)
            }
            _ => spot(r),
        };
        let cost = PathCost {
            team: (r() * 4.0).floor() as i32,
            danger_weight: if r() < 0.5 { 0.0 } else { r() * 2.0 },
            avoid: if r() < 0.3 { Some(any(r)) } else { None },
            max_expansions: if r() < 0.2 { 40 } else { 4000 },
        };
        let ok = find.find(world, start, goal, to, cost, &mut path);
        out.extend([f64::from(u8::from(ok)), find.last_expansions as f64, path.areas.len() as f64]);
        for k in 0..path.areas.len() {
            out.extend([path.areas[k] as f64, if k == 0 { -1.0 } else { path.conns[k] as f64 }]);
        }
        if let Some(goal) = goal.filter(|_| i % 5 == 0) {
            out.push(find.travel_distance(world, start, goal, cost.team, 4000).unwrap_or(-1.0));
        }
    }
    hash(&out)
}

#[test]
fn meshes_and_paths_are_the_typescripts() {
    for run in list(&fixture("nav")["runs"]) {
        let name = &run["map"];
        let (bsp, mut map) = read_map(name);
        let hull = if run["cs"] == true { NAV_HULL_CS } else { NAV_HULL_TF };
        let max_nodes = num(&run["maxNodes"]) as usize;
        let mut g = NavGenerator::new(bsp, NavGenOptions { hull, max_nodes, ..NavGenOptions::default() });
        let mut steps = Vec::new();
        while !g.step(&mut map, num(&run["budget"]) as u64) {
            steps.push(g.stats.traces as f64);
        }
        let s = g.stats;
        let stats =
            [s.seeds, s.seeds_failed, s.nodes, s.areas, s.connections, s.sectors, s.vis_pairs, s.traces as usize];
        assert_eq!(stats.map(|v| v as f64).to_vec(), nums(&run["stats"]), "{name}");
        assert_eq!(hash(&steps), num(&run["steps"]), "{name}: where it stopped");
        let mesh = g.result().unwrap();
        assert_eq!(mesh_hash(&mesh), num(&run["mesh"]), "{name}: the mesh");
        let file = encode_nav_mesh(&mesh);
        assert_eq!(file.len() as f64, num(&run["size"]), "{name}");
        assert_eq!(hash(&file.iter().map(|&b| b.into()).collect::<Vec<_>>()), num(&run["file"]), "{name}: its file");
        assert_eq!(mesh_hash(&decode_nav_mesh(&file).unwrap()), num(&run["back"]), "{name}: read again");
        let mut r = rng(num(&run["seed"]) as u32);
        assert_eq!(lookups(&mesh, &mut r), num(&run["lookups"]), "{name}: lookups");
        let mut world = Still { map, curtime: 0.0 };
        assert_eq!(paths(Arc::new(mesh), &mut world, &mut r), num(&run["paths"]), "{name}: paths");
    }
}

#[test]
fn a_file_that_is_broken_is_refused() {
    let (bsp, mut map) = read_map(&fixture("nav")["runs"][0]["map"]);
    let (mesh, _) = source_bots::nav::generate::generate_nav_mesh(bsp, &mut map, NavGenOptions::default());
    let file = encode_nav_mesh(&mesh);
    assert_eq!(decode_nav_mesh(&file[..40]).err(), Some(NavError::Truncated));
    let mut wrong = file.clone();
    wrong[0] ^= 0xff;
    assert_eq!(decode_nav_mesh(&wrong).err(), Some(NavError::BadMagic));
    // Whatever stands in it, it is read or refused.
    let mut r = rng(9);
    for _ in 0..400 {
        let mut wrong = file.clone();
        for _ in 0..3 {
            let at = 6 + (r() * r() * (file.len() - 6) as f64) as usize;
            wrong[at] = (r() * 256.0) as u8;
        }
        if let Ok(mesh) = decode_nav_mesh(&wrong) {
            mesh.nearest_area(spot(&mut r), 300.0);
        }
    }
}
