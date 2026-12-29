//! A community's patch: flat geometry from its name, the same wherever it is shown. One quarter of four cells, mirrored
//! into a block; one cell is always a petal, the mark's own shape. `.patch-a` and `.patch-b` take the sheet's colours.

/// FNV-1a.
pub fn seed(name: &str) -> u32 {
    name.bytes().fold(0x811c_9dc5, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

/// The hue a community without a colour of its own gets.
pub fn hue(name: &str) -> u32 {
    seed(name) % 360
}

/// The patch's hue and chroma, for the ground behind its page.
pub fn ground(own: Option<&str>, name: &str) -> (f64, f64) {
    plain(own).and_then(super::hue::of).unwrap_or((f64::from(hue(name)), 0.16))
}

fn plain(own: Option<&str>) -> Option<&str> {
    own.filter(|c| {
        c.strip_prefix('#').is_some_and(|d| matches!(d.len(), 3 | 6) && d.bytes().all(|b| b.is_ascii_hexdigit()))
    })
}

/// The style that sets `--patch`, the patch's colour: the community's own when it is a plain hex, else the name's.
pub fn colour(own: Option<&str>, name: &str) -> String {
    match plain(own) {
        Some(hex) => ["--patch-own:", hex].concat(),
        None => ["--patch-h:", &hue(name).to_string()].concat(),
    }
}

/// One cell's shape at (x, y), turned `turn` quarters.
fn shape(kind: u32, x: u32, y: u32, turn: usize) -> String {
    let corner = |i: usize| {
        let (dx, dy) = [(0, 0), (10, 0), (10, 10), (0, 10)][(turn + i) % 4];
        format!("{} {}", x + dx, y + dy)
    };
    let [a, b, c, d] = [0, 1, 2, 3].map(corner);
    match kind {
        // A petal.
        0 => format!("M{a}A10 10 0 0 1 {c}A10 10 0 0 1 {a}Z"),
        // A quarter disc.
        1 => format!("M{a}L{b}A10 10 0 0 1 {d}Z"),
        // A half square.
        2 => format!("M{a}L{b}L{d}Z"),
        // A half disc on one side.
        3 => format!("M{a}A5 5 0 0 0 {b}Z"),
        4 => format!("M{a}L{b}L{c}L{d}Z"),
        // A dot.
        _ => format!("M{} {}m-3.6 0a3.6 3.6 0 1 0 7.2 0a3.6 3.6 0 1 0-7.2 0Z", x + 5, y + 5),
    }
}

/// The patch as an inline SVG, hidden from a screen reader.
pub fn svg(name: &str) -> String {
    let mut state = seed(name);
    let mut next = move |below: u32| {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 16) % below
    };
    let petal = next(4);
    let mut paths = [String::new(), String::new()];
    for cell in 0..4 {
        let kind = if cell == petal { 0 } else { next(6) };
        let ink = if cell == petal { 0 } else { next(2) as usize };
        paths[ink].push_str(&shape(kind, (cell % 2) * 10, (cell / 2) * 10, next(4) as usize));
    }
    let quarter = [
        "<g class=\"patch-q\"><path class=\"patch-a\" d=\"",
        &paths[0],
        "\"/><path class=\"patch-b\" d=\"",
        &paths[1],
        "\"/></g>",
    ]
    .concat();
    let mut out = String::from(
        "<svg viewBox=\"0 0 40 40\" preserveAspectRatio=\"xMidYMid slice\" aria-hidden=\"true\" focusable=\"false\">",
    );
    for mirror in ["1 0 0 1 0 0", "-1 0 0 1 40 0", "1 0 0 -1 0 40", "-1 0 0 -1 40 40"] {
        out.push_str("<g transform=\"matrix(");
        out.push_str(mirror);
        out.push_str(")\">");
        out.push_str(&quarter);
        out.push_str("</g>");
    }
    out.push_str("</svg>");
    out
}

#[cfg(test)]
mod tests {
    use super::{colour, svg};

    #[test]
    fn a_name_always_draws_the_same_patch() {
        assert_eq!(svg("Retro Hardware"), svg("Retro Hardware"));
        assert_ne!(svg("Retro Hardware"), svg("Retro Software"));
        assert!(svg("").contains("patch-a"));
    }

    #[test]
    fn only_a_plain_hex_is_taken_as_a_colour() {
        assert_eq!(colour(Some("#a1b2c3"), "x"), "--patch-own:#a1b2c3");
        assert!(colour(Some("red;background:url(x)"), "x").starts_with("--patch-h:"));
        assert!(colour(None, "x").starts_with("--patch-h:"));
    }
}
