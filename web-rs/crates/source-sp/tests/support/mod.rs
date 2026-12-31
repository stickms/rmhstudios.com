//! The reader of what `traces/*.ts` records.

#![allow(dead_code)]

use serde_json::Value;
use source_formats::bsp::{BspFile, BspModel, BspTexData, BspTexInfo};
use source_formats::keyvalues::BspEntity;
use source_formats::math::{Vec3, vec3};

/// FNV-1a over the little-endian bytes of each number; -0 counts as 0 and every NaN as one NaN.
pub fn hash(values: &[f64]) -> u32 {
    let mut h = 0x811c_9dc5u32;
    for &v in values {
        let v = if v.is_nan() { f64::from_bits(0x7ff8_0000_0000_0000) } else { v + 0.0 };
        for b in v.to_le_bytes() {
            h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
        }
    }
    h
}

pub fn hash_string(s: &str) -> f64 {
    let codes: Vec<f64> = s.chars().map(|c| f64::from(u16::try_from(c as u32).unwrap_or(0))).collect();
    f64::from(hash(&codes))
}

/// The recording `name`, or the longer one `SP_FIXTURE` names.
pub fn fixture(name: &str) -> Value {
    let path = std::env::var(format!("SP_FIXTURE_{}", name.to_uppercase()))
        .unwrap_or_else(|_| format!("{}/tests/fixtures/{name}.json", env!("CARGO_MANIFEST_DIR")));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    serde_json::from_str(&text).unwrap()
}

pub fn list(v: &Value) -> &[Value] {
    v.as_array().unwrap_or_else(|| panic!("a list, not {v}"))
}

/// JSON has no NaN: null is one.
pub fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(f64::NAN)
}

pub fn nums(v: &Value) -> Vec<f64> {
    list(v).iter().map(num).collect()
}

pub fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_else(|| panic!("a string, not {v}"))
}

pub fn vec_of(v: &Value) -> Vec3 {
    if v.is_array() { vec3(num(&v[0]), num(&v[1]), num(&v[2])) } else { vec3(num(&v["x"]), num(&v["y"]), num(&v["z"])) }
}

/// mulberry32, as `rng` of the recorder.
pub struct Rng(pub u32);

impl Rng {
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + self.next() * (hi - lo)
    }
}

/// `buildBsp` of traces/map.ts.
pub fn build_bsp(spec: &Value) -> BspFile {
    let mut b = BspFile::default();
    for (i, m) in list(&spec["materials"]).iter().enumerate() {
        b.tex_info.push(BspTexInfo { flags: num(&m[1]) as i32, tex_data: i as i32, ..BspTexInfo::default() });
        b.tex_data.push(BspTexData { name: text(&m[0]).into(), ..BspTexData::default() });
    }
    for (m, brushes) in list(&spec["models"]).iter().enumerate() {
        b.leafs.first_leaf_brush.push(b.leaf_brushes.len() as _);
        b.leafs.num_leaf_brushes.push(list(brushes).len() as _);
        b.leafs.count += 1;
        let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for br in list(brushes) {
            b.leaf_brushes.push(b.brushes.count as u16);
            b.brushes.count += 1;
            b.brushes.first_side.push(b.brush_sides.count as i32);
            b.brushes.num_sides.push(list(&br["planes"]).len() as i32);
            b.brushes.contents.push(num(&br["contents"]) as i32);
            for p in list(&br["planes"]) {
                let p = nums(p);
                b.brush_sides.plane_num.push(b.planes.count as u16);
                b.brush_sides.tex_info.push(num(&br["tex"]) as i16);
                b.brush_sides.disp_info.push(0);
                b.brush_sides.bevel.push(0);
                b.brush_sides.count += 1;
                b.planes.normal.extend(p[..3].iter().map(|&c| c as f32));
                b.planes.dist.push(p[3] as f32);
                b.planes.kind.push((0..3).find(|&k| p[k as usize] == 1.0).unwrap_or(3));
                b.planes.count += 1;
            }
            let (mins, maxs) = (nums(&br["mins"]), nums(&br["maxs"]));
            for k in 0..3 {
                lo[k] = lo[k].min(mins[k]);
                hi[k] = hi[k].max(maxs[k]);
            }
        }
        if list(brushes).is_empty() {
            (lo, hi) = ([0.0; 3], [0.0; 3]);
        }
        b.models.push(BspModel {
            mins: vec3(lo[0], lo[1], lo[2]),
            maxs: vec3(hi[0], hi[1], hi[2]),
            head_node: -1 - m as i32,
            ..BspModel::default()
        });
    }
    b.entities = list(&spec["entities"]).iter().map(entity).collect();
    b
}

pub fn entity(props: &Value) -> BspEntity {
    BspEntity { props: list(props).iter().map(|p| (text(&p[0]).into(), text(&p[1]).into())).collect() }
}

pub mod browser_math;
pub mod driver;
pub mod game;
pub mod state;
