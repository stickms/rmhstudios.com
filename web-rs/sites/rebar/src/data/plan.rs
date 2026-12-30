//! `lib/rebar-rutabaga/plan.ts`: the ground floor in metres. It stands alone, so the script reads the same file.

#[derive(Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

const fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect { x, y, w, h }
}

pub const WEIGHBRIDGE: Rect = rect(-8.0, 3.5, 8.0, 7.0);
pub const HALL: Rect = rect(0.0, 0.0, 31.0, 14.0);
pub const BATH: Rect = rect(6.0, 0.0, 9.6, 2.4);
pub const PATTERNS: Rect = rect(31.0, 2.0, 8.4, 10.0);

/// `ROOM_ORDER`.
pub const ROOM_ORDER: [&str; 4] = ["weighbridge", "hall", "bath", "patterns"];

/// `ROOMS[id]`.
pub fn room(id: &str) -> Rect {
    match id {
        "weighbridge" => WEIGHBRIDGE,
        "hall" => HALL,
        "bath" => BATH,
        _ => PATTERNS,
    }
}

pub const SHEET: Rect = rect(-9.0, -3.0, 50.4, 20.0);
pub const PLATFORM: Rect = rect(-7.0, 5.0, 3.0, 4.8);
pub const PASS: Rect = rect(17.0, 0.2, 4.8, 1.0);
pub const SHOP_TABLE: Rect = rect(32.5, 6.5, 5.4, 1.0);

/// Six tables, with the seats at each.
pub const TABLES: [(Rect, usize); 6] = [
    (rect(6.0, 4.5, 3.0, 1.0), 4),
    (rect(14.0, 4.5, 3.0, 1.0), 4),
    (rect(22.0, 4.5, 3.0, 1.0), 3),
    (rect(6.0, 9.0, 3.0, 1.0), 4),
    (rect(14.0, 9.0, 3.0, 1.0), 4),
    (rect(22.0, 9.0, 3.0, 1.0), 3),
];

pub fn hall_chairs() -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for (t, seats) in TABLES {
        let cx = t.x + t.w / 2.0;
        let along = [cx - 0.75, cx + 0.75];
        out.extend(along.map(|x| (x, t.y - 0.55)));
        out.extend(along.iter().take(seats - 2).map(|&x| (x, t.y + t.h + 0.55)));
    }
    out
}

pub fn shop_chairs() -> Vec<(f64, f64)> {
    (0..5)
        .flat_map(|i| {
            let x = SHOP_TABLE.x + 0.55 + f64::from(i) * 1.07;
            [(x, SHOP_TABLE.y - 0.55), (x, SHOP_TABLE.y + SHOP_TABLE.h + 0.55)]
        })
        .collect()
}

pub fn bulbs() -> Vec<(f64, f64)> {
    (0..4)
        .flat_map(|r| (0..6).map(move |c| (3.5 + f64::from(c) * 4.8, 2.6 + f64::from(r) * 3.0)))
        .collect()
}

/// `viewFor`: the view that frames a room, or the whole sheet.
pub fn view_for(id: Option<&str>) -> Rect {
    let Some(id) = id else { return SHEET };
    let pad = 2.2;
    let r = room(id);
    let aspect = SHEET.w / SHEET.h;
    let (mut w, mut h) = (r.w + pad * 2.0, r.h + pad * 2.0);
    if w / h < aspect {
        w = h * aspect;
    } else {
        h = w / aspect;
    }
    rect(r.x + r.w / 2.0 - w / 2.0, r.y + r.h / 2.0 - h / 2.0, w, h)
}
