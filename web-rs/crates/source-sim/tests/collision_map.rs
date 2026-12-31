//! world/map-collision.test.ts: MapCollision over a hand-built BSP.

use source_formats::bsp::*;
use source_formats::fs::MemorySource;
use source_formats::keyvalues::BspEntity;
use source_sim::collision::convex::box_points;
use source_sim::collision::map::*;
use source_sim::collision::prop::{PropResolver, add_bsp_static_props};
use source_sim::collision::{CollisionWorld, MapWorld, TraceFilter};
use source_sim::constants::*;
use source_sim::math::{Vec3, vec3 as v};
use source_sim::types::{NO_ENTITY, TraceResult, WORLD_ENTITY};

struct BoxBrush {
    mins: Vec3,
    maxs: Vec3,
    contents: u32,
    tex_info: i16,
}

fn brush(mins: Vec3, maxs: Vec3, contents: u32, tex_info: i16) -> BoxBrush {
    BoxBrush { mins, maxs, contents, tex_info }
}

#[derive(Default)]
struct Builder(BspFile);

impl Builder {
    fn plane(&mut self, n: [f64; 3], d: f64) -> u16 {
        let p = &mut self.0.planes;
        let axial = n.iter().position(|c| c.abs() == 1.0);
        p.normal.extend(n.map(|c| c as f32));
        p.dist.push(d as f32);
        p.kind.push(axial.map_or(3, |a| a as i32));
        p.count += 1;
        (p.count - 1) as u16
    }

    /// Sides of `(normal, dist, tex_info, bevel)`; returns the brush.
    fn brush(&mut self, sides: &[([f64; 3], f64, i16, i16)], contents: u32) -> u16 {
        let first = self.0.brush_sides.count as i32;
        for &(n, d, tex_info, bevel) in sides {
            let p = self.plane(n, d);
            let s = &mut self.0.brush_sides;
            s.plane_num.push(p);
            s.tex_info.push(tex_info);
            s.disp_info.push(-1);
            s.bevel.push(bevel);
            s.count += 1;
        }
        let b = &mut self.0.brushes;
        b.first_side.push(first);
        b.num_sides.push(sides.len() as i32);
        b.contents.push(contents as i32);
        b.count += 1;
        (b.count - 1) as u16
    }

    fn boxed(&mut self, b: &BoxBrush) -> u16 {
        let t = b.tex_info;
        self.brush(
            &[
                ([1.0, 0.0, 0.0], b.maxs.x, t, 0),
                ([-1.0, 0.0, 0.0], -b.mins.x, t, 0),
                ([0.0, 1.0, 0.0], b.maxs.y, t, 0),
                ([0.0, -1.0, 0.0], -b.mins.y, t, 0),
                ([0.0, 0.0, 1.0], b.maxs.z, t, 0),
                ([0.0, 0.0, -1.0], -b.mins.z, t, 0),
            ],
            b.contents,
        )
    }

    fn leaf(&mut self, brushes: &[u16]) {
        let l = &mut self.0.leafs;
        l.first_leaf_brush.push(self.0.leaf_brushes.len() as u16);
        l.num_leaf_brushes.push(brushes.len() as u16);
        l.count += 1;
        self.0.leaf_brushes.extend_from_slice(brushes);
    }
}

fn entity(props: &[(&str, &str)]) -> BspEntity {
    BspEntity { props: props.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect() }
}

/// The world is one node splitting at x = 0 with every world brush in both leaves (the split and the per-trace brush
/// dedupe); model 1 is a door, model 2 a trigger; and a 45° ramp brush, a plane off the axes with its bevels.
fn synthetic_bsp(world: &[BoxBrush], door: &BoxBrush, trigger: &BoxBrush) -> BspFile {
    let mut b = Builder::default();
    let mut brushes: Vec<u16> = world.iter().map(|w| b.boxed(w)).collect();
    // The ramp: x in 600..800, y in −100..100, z from 0 up the slope z = x − 600.
    let s = std::f64::consts::FRAC_1_SQRT_2;
    brushes.push(b.brush(
        &[
            ([-s, 0.0, s], -600.0 * s, 0, 0),
            ([0.0, 0.0, -1.0], 0.0, 0, 0),
            ([1.0, 0.0, 0.0], 800.0, 0, 0),
            ([0.0, 1.0, 0.0], 100.0, 0, 0),
            ([0.0, -1.0, 0.0], 100.0, 0, 0),
            // Bevels: the axial planes not already there.
            ([-1.0, 0.0, 0.0], -600.0, 0, 1),
            ([0.0, 0.0, 1.0], 200.0, 0, 1),
        ],
        CONTENTS_SOLID,
    ));
    let door_brush = b.boxed(door);
    let trigger_brush = b.boxed(trigger);
    let node = b.plane([1.0, 0.0, 0.0], 0.0);
    b.0.nodes.count = 1;
    b.0.nodes.plane_num = vec![node as i32];
    b.0.nodes.children = vec![-1, -2];
    b.leaf(&brushes);
    b.leaf(&brushes);
    b.leaf(&[door_brush]);
    b.leaf(&[trigger_brush]);
    b.0.tex_info = vec![
        BspTexInfo { flags: 0, tex_data: 0, ..Default::default() },
        BspTexInfo { flags: SURF_NODRAW as i32, tex_data: 1, ..Default::default() },
    ];
    b.0.tex_data = ["DEV/DEV_MEASUREGENERIC01", "TOOLS/TOOLSPLAYERCLIP"]
        .map(|name| BspTexData { name: name.into(), ..Default::default() })
        .into();
    let model = |mins, maxs, head_node| BspModel { mins, maxs, head_node, ..Default::default() };
    b.0.models = vec![
        model(v(-2048.0, -2048.0, -2048.0), v(2048.0, 2048.0, 2048.0), 0),
        model(door.mins, door.maxs, -3),
        model(trigger.mins, trigger.maxs, -4),
    ];
    b.0.entities = vec![
        entity(&[("classname", "worldspawn")]),
        entity(&[("classname", "func_door"), ("model", "*1")]),
        entity(&[("classname", "trigger_multiple"), ("model", "*2")]),
    ];
    b.0
}

fn make_world() -> MapCollision {
    let world = [
        // The floor.
        brush(v(-1024.0, -1024.0, -16.0), v(1024.0, 1024.0, 0.0), CONTENTS_SOLID, 0),
        // A wall at x 100..116, for y < 0 only.
        brush(v(100.0, -512.0, 0.0), v(116.0, 0.0, 256.0), CONTENTS_SOLID, 0),
        // Player clip.
        brush(v(-216.0, -512.0, 0.0), v(-200.0, 512.0, 256.0), CONTENTS_PLAYERCLIP, 1),
        // Grate and window.
        brush(v(300.0, 200.0, 0.0), v(400.0, 216.0, 128.0), CONTENTS_GRATE, 0),
        brush(v(400.0, 200.0, 0.0), v(500.0, 216.0, 128.0), CONTENTS_WINDOW, 0),
        // Water.
        brush(v(-600.0, -600.0, 0.0), v(-400.0, -400.0, 64.0), CONTENTS_WATER, 0),
    ];
    // A slab in model space, placed at (0, 300, 0).
    let door = brush(v(-4.0, -32.0, 0.0), v(4.0, 32.0, 96.0), CONTENTS_SOLID, 0);
    let trigger = brush(v(-64.0, -64.0, 0.0), v(64.0, 64.0, 64.0), CONTENTS_SOLID, 0);
    let bsp = synthetic_bsp(&world, &door, &trigger);
    let mut col =
        MapCollision::new(&bsp, MapCollisionOptions { displacements: Some(Vec::new()), ..Default::default() });
    col.set_model_transform(1, v(0.0, 300.0, 0.0), Vec3::ZERO);
    col.set_model_transform(2, v(-300.0, 300.0, 0.0), Vec3::ZERO);
    col
}

fn line(col: &MapCollision, a: Vec3, b: Vec3, mask: u32) -> TraceResult {
    let mut tr = TraceResult::default();
    col.trace_line(a, b, mask, None, &mut tr);
    tr
}

fn hull(col: &MapCollision, a: Vec3, b: Vec3, mask: u32) -> TraceResult {
    let mut tr = TraceResult::default();
    col.trace_hull(a, b, VEC_HULL_MIN, VEC_HULL_MAX, mask, None, &mut tr);
    tr
}

#[track_caller]
fn close(got: f64, want: f64, digits: i32) {
    assert!((got - want).abs() < 0.5 * 10f64.powi(-digits), "{got} is not {want}");
}

fn name(tr: &TraceResult) -> &str {
    tr.surface_name.as_deref().unwrap_or("")
}

#[test]
fn a_line_stops_dist_epsilon_above_the_floor() {
    let col = make_world();
    let tr = line(&col, v(0.0, 0.0, 100.0), v(0.0, 0.0, -100.0), MASK_SOLID);
    close(tr.fraction, (100.0 - DIST_EPSILON) / 200.0, 6);
    close(tr.end_pos.z, DIST_EPSILON, 4);
    assert_eq!(tr.plane.normal, v(0.0, 0.0, 1.0));
    assert_eq!(tr.plane.dist, 0.0);
    assert_eq!(tr.contents, CONTENTS_SOLID);
    assert_eq!(name(&tr), "DEV/DEV_MEASUREGENERIC01");
    assert_eq!(tr.entity, WORLD_ENTITY);
    assert!(!tr.start_solid);
}

#[test]
fn a_player_hull_meets_the_floor_and_a_wall() {
    let col = make_world();
    let tr = hull(&col, v(50.0, -100.0, 100.0), v(50.0, -100.0, -100.0), MASK_PLAYERSOLID);
    close(tr.end_pos.z, DIST_EPSILON, 4);
    let tr = hull(&col, v(0.0, -100.0, 10.0), v(300.0, -100.0, 10.0), MASK_PLAYERSOLID);
    close(tr.end_pos.x, 100.0 - 24.0 - DIST_EPSILON, 4);
    assert_eq!(tr.plane.normal, v(-1.0, 0.0, 0.0));
    // The wall stops at y = 0, so a hull wholly past it is clear.
    let tr = hull(&col, v(0.0, 30.0, 10.0), v(300.0, 30.0, 10.0), MASK_PLAYERSOLID);
    assert_eq!(tr.fraction, 1.0);
    assert_eq!(tr.entity, NO_ENTITY);
    // One overlapping it by a unit is not.
    let tr = hull(&col, v(0.0, 23.0, 10.0), v(300.0, 23.0, 10.0), MASK_PLAYERSOLID);
    assert!(tr.fraction < 1.0);
}

#[test]
fn startsolid_and_allsolid() {
    let col = make_world();
    let tr = line(&col, v(0.0, 0.0, -8.0), v(0.0, 0.0, -8.0), MASK_SOLID);
    assert!(tr.start_solid && tr.all_solid);
    assert_eq!(tr.fraction, 0.0);
    let tr = line(&col, v(0.0, 0.0, -8.0), v(0.0, 0.0, 50.0), MASK_SOLID);
    assert!(tr.start_solid && !tr.all_solid);
    assert!(hull(&col, v(0.0, 0.0, -1.0), v(0.0, 0.0, -1.0), MASK_SOLID).start_solid);
    assert!(!hull(&col, v(0.0, 0.0, 1.0), v(0.0, 0.0, 1.0), MASK_SOLID).start_solid);
}

#[test]
fn contents_masks_are_honoured() {
    let col = make_world();
    let tr = line(&col, v(0.0, 100.0, 50.0), v(-400.0, 100.0, 50.0), MASK_PLAYERSOLID);
    assert!(tr.fraction < 1.0);
    assert_eq!(tr.contents, CONTENTS_PLAYERCLIP);
    assert!(tr.surface_flags & SURF_NODRAW != 0);
    assert_eq!(name(&tr), "TOOLS/TOOLSPLAYERCLIP");
    assert_eq!(line(&col, v(0.0, 100.0, 50.0), v(-400.0, 100.0, 50.0), MASK_SHOT).fraction, 1.0);
    // Grates stop players but not bullets; windows stop both.
    assert_eq!(line(&col, v(350.0, 100.0, 50.0), v(350.0, 300.0, 50.0), MASK_SHOT).fraction, 1.0);
    let tr = line(&col, v(350.0, 100.0, 50.0), v(350.0, 300.0, 50.0), MASK_PLAYERSOLID);
    assert_eq!(tr.contents, CONTENTS_GRATE);
    let tr = line(&col, v(450.0, 100.0, 50.0), v(450.0, 300.0, 50.0), MASK_SHOT);
    assert_eq!(tr.contents, CONTENTS_WINDOW);
}

#[test]
fn a_hull_stands_on_a_ramp_by_its_slope_and_rays_skip_bevels() {
    let col = make_world();
    let tr = hull(&col, v(700.0, 0.0, 300.0), v(700.0, 0.0, 0.0), MASK_SOLID);
    close(tr.plane.normal.z, std::f64::consts::FRAC_1_SQRT_2, 5);
    close(tr.end_pos.z, 700.0 + 24.0 - 600.0 + DIST_EPSILON * std::f64::consts::SQRT_2, 3);
    let tr = line(&col, v(650.0, 0.0, 300.0), v(650.0, 0.0, 0.0), MASK_SOLID);
    close(tr.end_pos.z, 50.0, 1);
}

#[test]
fn brush_models_are_traced_where_they_are() {
    let mut col = make_world();
    let (a, b) = (v(0.0, 0.0, 50.0), v(0.0, 600.0, 50.0));
    let tr = line(&col, a, b, MASK_SOLID);
    close(tr.end_pos.y, 268.0 - DIST_EPSILON, 4);
    assert_eq!(tr.plane.normal.y, -1.0);
    close(tr.plane.dist, -268.0, 4);
    col.set_model_transform(1, v(0.0, 400.0, 0.0), Vec3::ZERO);
    close(line(&col, a, b, MASK_SOLID).end_pos.y, 368.0 - DIST_EPSILON, 4);
    // Turned 90° in yaw it spans x −32..32 and y 396..404.
    col.set_model_transform(1, v(0.0, 400.0, 0.0), v(0.0, 90.0, 0.0));
    let tr = line(&col, a, b, MASK_SOLID);
    close(tr.end_pos.y, 396.0 - DIST_EPSILON, 3);
    close(tr.plane.normal.y, -1.0, 6);
    close(tr.plane.dist, -396.0, 3);
    assert!(line(&col, v(30.0, 0.0, 50.0), v(30.0, 600.0, 50.0), MASK_SOLID).fraction < 1.0);
    // Entity id and filter.
    col.set_model_entity(1, 42);
    assert_eq!(line(&col, a, b, MASK_SOLID).entity, 42);
    let not_42 = |id: i32, _: u32| id != 42;
    let filter: Option<TraceFilter<'_>> = Some(&not_42);
    let mut tr = TraceResult::default();
    col.trace_line(a, b, MASK_SOLID, filter, &mut tr);
    assert_eq!(tr.fraction, 1.0);
    // Not solid.
    col.set_model_solid(1, false);
    assert_eq!(line(&col, a, b, MASK_SOLID).fraction, 1.0);
    // As a respawn room: solid only to masks that carry the team's bit.
    col.set_model_solid(1, true);
    col.set_model_contents(1, Some(CONTENTS_BLUETEAM));
    assert_eq!(line(&col, a, b, MASK_PLAYERSOLID).fraction, 1.0);
    let tr = line(&col, a, b, MASK_PLAYERSOLID | CONTENTS_BLUETEAM);
    assert!(tr.fraction < 1.0);
    assert_eq!(tr.contents, CONTENTS_BLUETEAM);
    assert_eq!(line(&col, a, b, MASK_PLAYERSOLID | CONTENTS_REDTEAM).fraction, 1.0);
    col.set_model_contents(1, None);
    assert_eq!(line(&col, a, b, MASK_PLAYERSOLID).contents, CONTENTS_SOLID);
}

#[test]
fn brush_entities_are_placed_and_triggers_are_not_solid() {
    let col = make_world();
    assert!(col.is_model_solid(1));
    assert!(!col.is_model_solid(2));
    assert_eq!(line(&col, v(-300.0, 200.0, 30.0), v(-300.0, 400.0, 30.0), MASK_SOLID).fraction, 1.0);
}

#[test]
fn triggers_answer_touches_and_points_at_their_transform() {
    let mut col = make_world();
    assert!(col.point_in_model(2, v(-300.0, 300.0, 32.0)));
    assert!(!col.point_in_model(2, v(-300.0, 300.0, 80.0)));
    assert!(col.box_touches_model(2, v(-400.0, 300.0, 0.0), v(-360.0, 340.0, 82.0)));
    assert!(!col.box_touches_model(2, v(-420.0, 300.0, 0.0), v(-370.0, 340.0, 82.0)));
    col.set_model_transform(2, v(-300.0, 300.0, 0.0), v(0.0, 45.0, 0.0));
    assert!(col.point_in_model(2, v(-385.0, 300.0, 32.0)));
    assert!(!col.point_in_model(2, v(-360.0, 240.0, 32.0)));
}

#[test]
fn point_contents_of_world_and_models() {
    let mut col = make_world();
    assert_eq!(col.point_contents(v(-500.0, -500.0, 32.0)), CONTENTS_WATER);
    assert_eq!(col.point_contents(v(0.0, 0.0, -8.0)), CONTENTS_SOLID);
    assert_eq!(col.point_contents(v(0.0, 0.0, 8.0)), 0);
    assert_eq!(col.point_contents(v(0.0, 300.0, 50.0)), CONTENTS_SOLID);
    col.set_model_contents(1, Some(CONTENTS_REDTEAM));
    assert_eq!(col.point_contents(v(0.0, 300.0, 50.0)), CONTENTS_REDTEAM);
    let (a, b) = (v(-500.0, -500.0, 100.0), v(-500.0, -500.0, 10.0));
    assert_eq!(line(&col, a, b, MASK_SOLID).fraction, 1.0);
    close(line(&col, a, b, MASK_WATER).end_pos.z, 64.0 + DIST_EPSILON, 4);
}

#[test]
fn static_props_turned_hulls_bbox_props_and_the_broad_phase() {
    let mut col = make_world();
    let cube = [box_points(v(-16.0, -16.0, 0.0), v(16.0, 16.0, 32.0))];
    let wood = StaticPropOptions { surface_name: Some("wood".into()), ..Default::default() };
    col.add_static_prop(Some(&cube), v(0.0, -600.0, 0.0), v(0.0, 45.0, 0.0), SOLID_VPHYSICS, &wood);
    let tr = line(&col, v(100.0, -600.0, 16.0), v(0.0, -600.0, 16.0), MASK_SOLID);
    let corner = 16.0 * std::f64::consts::SQRT_2;
    close(tr.end_pos.x, corner + DIST_EPSILON * std::f64::consts::SQRT_2, 3);
    assert_eq!(name(&tr), "wood");
    assert_eq!(tr.entity, WORLD_ENTITY);
    // The box bevels keep a hull off the diagonal faces.
    let tr = hull(&col, v(100.0, -600.0, 1.0), v(0.0, -600.0, 1.0), MASK_PLAYERSOLID);
    close(tr.end_pos.x, corner + 24.0 + DIST_EPSILON, 3);
    // SOLID_BBOX uses mins and maxs as an oriented box; SOLID_NONE adds nothing.
    let small =
        StaticPropOptions { mins: Some(v(-8.0, -8.0, 0.0)), maxs: Some(v(8.0, 8.0, 8.0)), ..Default::default() };
    assert_eq!(col.add_static_prop(None, v(0.0, -800.0, 0.0), Vec3::ZERO, SOLID_BBOX, &small), Some(1));
    let none = StaticPropOptions::default();
    assert_eq!(col.add_static_prop(Some(&cube), v(0.0, -900.0, 0.0), Vec3::ZERO, SOLID_NONE, &none), None);
    close(line(&col, v(0.0, -800.0, 50.0), v(0.0, -800.0, 0.0), MASK_SOLID).end_pos.z, 8.0 + DIST_EPSILON, 4);
    close(line(&col, v(0.0, -900.0, 50.0), v(0.0, -900.0, 0.0), MASK_SOLID).end_pos.z, DIST_EPSILON, 4);
    assert_eq!(col.static_prop_count(), 2);
    let mut tr = TraceResult::default();
    let p = v(0.0, -600.0, 1.0);
    col.trace_hull(p, p, v(-1.0, -1.0, 0.0), v(1.0, 1.0, 1.0), MASK_SOLID, None, &mut tr);
    assert!(tr.start_solid);
}

#[test]
fn lines_are_symmetric_through_brushes() {
    let col = make_world();
    let mut s: u64 = 3;
    let mut rnd = move || {
        s = s * 16807 % 2_147_483_647;
        s as f64 / 2_147_483_647.0 * 2.0 - 1.0
    };
    for _ in 0..500 {
        let a = v(rnd() * 900.0, rnd() * 900.0, 1.0 + rnd().abs() * 300.0);
        let b = v(rnd() * 900.0, rnd() * 900.0, 1.0 + rnd().abs() * 300.0);
        let tr = line(&col, a, b, MASK_PLAYERSOLID);
        let ab = tr.fraction < 1.0 || tr.start_solid;
        let tr = line(&col, b, a, MASK_PLAYERSOLID);
        assert_eq!(ab, tr.fraction < 1.0 || tr.start_solid);
    }
}

#[test]
fn a_filter_may_trace_inside_a_trace() {
    let mut col = make_world();
    col.set_model_entity(1, 42);
    let col = col;
    let inner = |_: i32, _: u32| line(&col, v(0.0, 0.0, 100.0), v(0.0, 0.0, -100.0), MASK_SOLID).fraction < 1.0;
    let mut tr = TraceResult::default();
    col.trace_line(v(0.0, 0.0, 50.0), v(0.0, 600.0, 50.0), MASK_SOLID, Some(&inner), &mut tr);
    assert_eq!(tr.entity, 42);
}

/// prop-collision.ts over a model made here: a .mdl header alone, so SOLID_VPHYSICS falls back to the hull box.
#[test]
fn a_maps_static_props_are_added_from_their_models() {
    let mut mdl = vec![0u8; 408];
    mdl[..4].copy_from_slice(b"IDST");
    mdl[4..8].copy_from_slice(&48i32.to_le_bytes());
    for (i, v) in [-8.0f32, -8.0, 0.0, 8.0, 8.0, 40.0].iter().enumerate() {
        mdl[104 + i * 4..108 + i * 4].copy_from_slice(&v.to_le_bytes());
    }
    let mut files = MemorySource::default();
    files.insert("models/props/box.mdl", mdl);
    let prop = |solid, model: &str| StaticProp {
        origin: v(0.0, -800.0, 0.0),
        solid,
        model: model.into(),
        ..Default::default()
    };
    let bsp = BspFile {
        static_props: Some(StaticPropsLump {
            props: vec![
                prop(SOLID_VPHYSICS, "models/Props/Box.mdl"),
                prop(SOLID_NONE, "models/props/box.mdl"),
                prop(SOLID_BBOX, "models/props/missing.mdl"),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut col = make_world();
    let mut resolver = PropResolver::new(&files);
    assert_eq!(add_bsp_static_props(&mut col, &bsp, |m| resolver.resolve(m)), 1);
    let tr = line(&col, v(0.0, -800.0, 100.0), v(0.0, -800.0, 0.0), MASK_SOLID);
    close(tr.end_pos.z, 40.0 + DIST_EPSILON, 4);
}
