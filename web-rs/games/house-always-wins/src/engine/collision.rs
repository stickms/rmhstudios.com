//! `collision.ts`.

use super::Rect;
use super::data::TILE;

pub fn cell_at(grid: &[String], col: i32, row: i32) -> u8 {
    let line = usize::try_from(row).ok().and_then(|row| grid.get(row));
    let cell = line.and_then(|line| usize::try_from(col).ok().and_then(|col| line.as_bytes().get(col)));
    cell.copied().unwrap_or(b'.')
}

fn solid_char(cell: u8) -> bool {
    matches!(cell, b'#' | b'x' | b'%')
}

pub fn is_solid(grid: &[String], col: i32, row: i32) -> bool {
    solid_char(cell_at(grid, col, row))
}

pub fn tile(at: f64) -> i32 {
    (at / TILE).floor() as i32
}

/// `(x, vx, hit)`: hit is -1, 0 or 1.
pub fn resolve_x(grid: &[String], rect: Rect, vx: f64) -> (f64, f64, i8) {
    let new_x = rect.x + vx;
    let top = tile(rect.y);
    let bottom = tile(rect.y + rect.h - 0.01);
    let leading = if vx > 0.0 { tile(new_x + rect.w - 0.01) } else { tile(new_x) };
    for row in top..=bottom {
        if is_solid(grid, leading, row) {
            if vx > 0.0 {
                return (f64::from(leading) * TILE - rect.w, 0.0, 1);
            }
            return (f64::from(leading + 1) * TILE, 0.0, -1);
        }
    }
    (new_x, vx, 0)
}

/// `(y, vy, grounded)`.
pub fn resolve_y(grid: &[String], rect: Rect, vy: f64, drop_through: bool) -> (f64, f64, bool) {
    let prev_bottom = rect.y + rect.h;
    let new_y = rect.y + vy;
    let left = tile(rect.x);
    let right = tile(rect.x + rect.w - 0.01);
    if vy > 0.0 {
        let leading = tile(new_y + rect.h - 0.01);
        for col in left..=right {
            let cell = cell_at(grid, col, leading);
            let top = f64::from(leading) * TILE;
            if solid_char(cell) || cell == b'-' && !drop_through && prev_bottom <= top + 1.0 {
                return (top - rect.h, 0.0, true);
            }
        }
    } else if vy < 0.0 {
        let leading = tile(new_y);
        for col in left..=right {
            if is_solid(grid, col, leading) {
                return (f64::from(leading + 1) * TILE, 0.0, false);
            }
        }
    }
    (new_y, vy, false)
}

pub fn touching_wall(grid: &[String], rect: Rect, way: i8) -> bool {
    let col = if way > 0 { tile(rect.x + rect.w + 0.5) } else { tile(rect.x - 0.5) };
    (tile(rect.y + 1.0)..=tile(rect.y + rect.h - 1.0)).any(|row| is_solid(grid, col, row))
}
