//! `bots/nav/serialize.ts`: `nav.bin`, the mesh as a map's package holds it. Little-endian:
//!
//! ```text
//! magic "TFNV", u16 version, u16 cell size
//! u32 areas, u32 connections, u32 sectors, u16 pois, u16 blockers
//! areas:       i16 gx0 gy0 gx1 gy1, f32 cz dzdx dzdy, u32 attrs, i16 blocker, u16 sector, 4 of nothing
//! connections: u16 an area (how many), then each u32 to, u8 type, i16 ax ay bx by z
//! vis:         a row of bits a sector
//! blockers:    u16 model, u8 kind, u8 trigger controlled, u8 owner team
//! pois:        u8 kind, u8 team, i16 index, i32 area, f32 x y z, u8 length, name
//! ```
//!
//! Portals are rounded to whole units: they are on the half of a cell, and who follows a path is not that exact.

use std::fmt;

use source_formats::math::{Vec3, js};

use super::mesh::{BlockerKind, NavBlocker, NavMesh, NavMeshData, NavPoi};

/// "TFNV".
pub const NAV_MAGIC: u32 = 0x564e_4654;
pub const NAV_VERSION: u16 = 1;
/// The lookup of a mesh has a cell for every place between its ends. A map is 256 cells across.
const WIDEST: f64 = 262_144.0;

pub fn encode_nav_mesh(m: &NavMesh) -> Vec<u8> {
    let d = &m.data;
    let n = m.len();
    let mut out = Vec::new();
    out.extend(NAV_MAGIC.to_le_bytes());
    for v in [NAV_VERSION, d.cell_size as u16] {
        out.extend(v.to_le_bytes());
    }
    for v in [n, d.conn_to.len(), d.sector_count] {
        out.extend((v as u32).to_le_bytes());
    }
    for v in [d.pois.len(), d.blockers.len()] {
        out.extend((v as u16).to_le_bytes());
    }
    for a in 0..n {
        for v in [d.gx0[a], d.gy0[a], d.gx1[a], d.gy1[a]] {
            out.extend(v.to_le_bytes());
        }
        for v in [d.cz[a], d.dzdx[a], d.dzdy[a]] {
            out.extend(v.to_le_bytes());
        }
        out.extend(d.attrs[a].to_le_bytes());
        out.extend(d.blocker[a].to_le_bytes());
        out.extend(d.sector[a].to_le_bytes());
        out.extend([0; 4]);
    }
    for a in 0..n {
        out.extend((m.connections(a).len() as u16).to_le_bytes());
    }
    for (c, to) in d.conn_to.iter().enumerate() {
        out.extend(to.to_le_bytes());
        out.push(d.conn_type[c]);
        for v in m.portal(c) {
            out.extend((js::round(v).clamp(-32768.0, 32767.0) as i16).to_le_bytes());
        }
    }
    out.extend(&d.vis);
    for b in &d.blockers {
        out.extend((b.model as u16).to_le_bytes());
        out.extend([u8::from(b.kind == BlockerKind::Brush), u8::from(b.trigger_controlled), b.owner_team as u8]);
    }
    for p in &d.pois {
        // The name is cut in UTF-16 units there, and half a letter becomes U+FFFD.
        let units: Vec<u16> = p.name.encode_utf16().take(64).collect();
        let name = String::from_utf16_lossy(&units);
        out.extend([p.kind, p.team as u8]);
        out.extend((p.index as i16).to_le_bytes());
        out.extend(p.area.map_or(-1, |a| a as i32).to_le_bytes());
        for v in [p.pos.x, p.pos.y, p.pos.z] {
            out.extend((v as f32).to_le_bytes());
        }
        out.push(name.len() as u8);
        out.extend(name.as_bytes());
    }
    out
}

/// Why a `nav.bin` cannot be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavError {
    Truncated,
    BadMagic,
    Version(u16),
    ConnectionCount,
    BadConnection,
    /// It is wider than any map.
    TooWide,
}

impl fmt::Display for NavError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => f.write_str("nav.bin: truncated"),
            Self::BadMagic => f.write_str("nav.bin: bad magic"),
            Self::Version(v) => write!(f, "nav.bin: unsupported version {v}"),
            Self::ConnectionCount => f.write_str("nav.bin: connection count mismatch"),
            Self::BadConnection => f.write_str("nav.bin: bad connection"),
            Self::TooWide => f.write_str("nav.bin: larger than a map"),
        }
    }
}
impl std::error::Error for NavError {}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn bytes(&mut self, len: usize) -> Result<&'a [u8], NavError> {
        let (head, rest) = self.0.split_at_checked(len).ok_or(NavError::Truncated)?;
        self.0 = rest;
        Ok(head)
    }
    fn take<const N: usize>(&mut self) -> Result<[u8; N], NavError> {
        let (head, rest) = self.0.split_first_chunk().ok_or(NavError::Truncated)?;
        self.0 = rest;
        Ok(*head)
    }
    fn u8(&mut self) -> Result<u8, NavError> {
        self.take().map(u8::from_le_bytes)
    }
    fn u16(&mut self) -> Result<u16, NavError> {
        self.take().map(u16::from_le_bytes)
    }
    fn i16(&mut self) -> Result<i16, NavError> {
        self.take().map(i16::from_le_bytes)
    }
    fn u32(&mut self) -> Result<u32, NavError> {
        self.take().map(u32::from_le_bytes)
    }
    fn f32(&mut self) -> Result<f32, NavError> {
        self.take().map(f32::from_le_bytes)
    }
}

pub fn decode_nav_mesh(bytes: &[u8]) -> Result<NavMesh, NavError> {
    let mut r = Reader(bytes);
    if bytes.len() < 24 {
        return Err(NavError::Truncated);
    }
    if r.u32()? != NAV_MAGIC {
        return Err(NavError::BadMagic);
    }
    let version = r.u16()?;
    if version != NAV_VERSION {
        return Err(NavError::Version(version));
    }
    let mut d = NavMeshData { cell_size: r.u16()?.into(), ..NavMeshData::default() };
    let (areas, connections) = (r.u32()? as usize, r.u32()? as usize);
    d.sector_count = r.u32()? as usize;
    let (pois, blockers) = (r.u16()?, r.u16()?);
    for _ in 0..areas {
        for to in [&mut d.gx0, &mut d.gy0, &mut d.gx1, &mut d.gy1] {
            to.push(r.i16()?);
        }
        for to in [&mut d.cz, &mut d.dzdx, &mut d.dzdy] {
            to.push(r.f32()?);
        }
        d.attrs.push(r.u32()?);
        d.blocker.push(r.i16()?);
        d.sector.push(r.u16()?);
        r.bytes(4)?;
    }
    let ends = |g: &[i16]| g.iter().fold((0.0_f64, 0.0_f64), |(lo, hi), &g| (lo.min(g.into()), hi.max(g.into())));
    for (lo, hi) in [(&d.gx0, &d.gx1), (&d.gy0, &d.gy1)] {
        if (ends(hi).1 - ends(lo).0) * d.cell_size > WIDEST {
            return Err(NavError::TooWide);
        }
    }
    let mut start = 0;
    d.conn_start.push(0);
    for _ in 0..areas {
        start += u32::from(r.u16()?);
        d.conn_start.push(start);
    }
    if start as usize != connections {
        return Err(NavError::ConnectionCount);
    }
    for _ in 0..connections {
        let to = r.u32()?;
        if to as usize >= areas {
            return Err(NavError::BadConnection);
        }
        d.conn_to.push(to);
        d.conn_type.push(r.u8()?);
        for _ in 0..5 {
            d.portal.push(r.i16()?.into());
        }
    }
    let vis = d.sector_count.checked_mul(d.sector_count.div_ceil(8)).ok_or(NavError::Truncated)?;
    d.vis = r.bytes(vis)?.to_vec();
    for _ in 0..blockers {
        d.blockers.push(NavBlocker {
            model: r.u16()?.into(),
            kind: if r.u8()? == 0 { BlockerKind::Door } else { BlockerKind::Brush },
            trigger_controlled: r.u8()? != 0,
            owner_team: r.u8()?.into(),
        });
    }
    for _ in 0..pois {
        let (kind, team, index) = (r.u8()?, r.u8()?.into(), r.i16()?.into());
        let area = r.u32()? as usize;
        let pos = Vec3::new(r.f32()?.into(), r.f32()?.into(), r.f32()?.into());
        let len = r.u8()?;
        let name = String::from_utf8_lossy(r.bytes(len.into())?).into_owned();
        d.pois.push(NavPoi { kind, team, name, index, pos, area: Some(area).filter(|a| *a < areas) });
    }
    Ok(NavMesh::new(d))
}
