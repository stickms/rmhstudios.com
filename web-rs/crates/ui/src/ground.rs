//! What stands behind a page: one colour over the whole window and a drawing in two tones of it (`sheets/ground.css`,
//! docs/design/sets.md "The ground"). The drawing is in the document itself, so it is never late and asks for nothing.

use std::fmt::Write;

pub const SHEET: &str = include_str!("../sheets/ground.css");

/// A page's ground: the name its colour goes by in `sheets/ground.css`, and its drawing, 1600 by 1000. The window keeps
/// its bottom end corner, where a page leaves the most room, and cuts the rest.
pub struct Ground {
    pub set: &'static str,
    draw: fn() -> String,
}

const PETALS: &str = r##"<g id="g-m"><ellipse id="g-p" cy="-26" rx="13" ry="24"/><use href="#g-p" transform="rotate(60)"/><use href="#g-p" transform="rotate(120)"/><use href="#g-p" transform="rotate(180)"/><use href="#g-p" transform="rotate(240)"/><use href="#g-p" transform="rotate(300)"/></g>"##;

/// The ground of the page at `path`, as `pages::PAGES` writes it. None for a page with a frame of its own.
pub fn of(path: &str) -> Option<Ground> {
    let first = path.split('/').nth(1).unwrap_or_default();
    let (set, draw): (_, fn() -> String) = match (first, path) {
        ("", _) => ("home", tide),
        ("games", _) => ("games", lamps),
        ("news", _) => ("news", halftone),
        ("library", _) => ("library", endpaper),
        ("communities" | "c", _) => ("communities", quilt),
        ("store", _) => ("store", coils),
        ("predictions", _) => ("predictions", routes),
        ("create" | "analytics" | "drafts", _) => ("create", stage),
        ("messages", _) => ("inbox", ribbons),
        ("tools", _) => ("tools", mat),
        ("services", _) => ("services", drum),
        ("ventures", _) => ("ventures", guilloche),
        ("developer", _) => ("developer", cords),
        ("u", "/u/:userid") | ("follows", _) => ("profile", lanyards),
        ("u", _) => ("post", postmark),
        ("tag", _) => ("tag", labels),
        ("explore", _) => ("explore", orrery),
        ("privacy" | "terms" | "cookies" | "copyright", _) => ("paper", ledger),
        ("credits", _) => ("credits", leader),
        ("museum", _) => ("museum", strata),
        ("security", _) => ("security", vault),
        ("history", _) => ("history", reels),
        ("quotes", _) => ("quotes", marks),
        ("sections", _) => ("sections", petals),
        ("out", _) => ("out", petals),
        ("settings", _) => ("settings", faders),
        _ => return None,
    };
    Some(Ground { set, draw })
}

impl Ground {
    pub fn markup(&self) -> String {
        [
            r#"<svg class="set-ground" aria-hidden="true" focusable="false" viewBox="0 0 1600 1000" preserveAspectRatio="xMaxYMax slice">"#,
            &(self.draw)(),
            "</svg>",
        ]
        .concat()
    }
}

/// The inbox: broad paper tape run off its reel, its sprocket holes along both edges.
fn ribbons() -> String {
    let mut out = String::new();
    for (class, width, path) in [
        ("l1", 150, "M1700 90C1330 40 1180 330 1420 470S1640 800 1250 860 700 700 420 1100"),
        ("l2", 96, "M1700 620C1480 520 1330 640 1390 790S1560 1010 1300 1100"),
        ("l1", 64, "M-80 830C140 720 340 800 380 920S260 1080 120 1100"),
    ] {
        let _ = write!(out, r#"<path class="{class}" stroke-width="{width}" d="{path}"/>"#);
        // The holes: the ground seen through dashes a little narrower than the tape, then the tape's middle again.
        for (tone, share) in [("hole", 82), (class, 64)] {
            let dash = if tone == "hole" { r#" stroke-dasharray="14 26""# } else { "" };
            let _ = write!(out, r#"<path class="{tone}" stroke-width="{}"{dash} d="{path}"/>"#, width * share / 100);
        }
    }
    out
}

/// A tile repeated over the whole ground.
fn tiled(width: u32, height: u32, turn: i32, tile: &str) -> String {
    format!(
        r##"<defs><pattern id="g-t" width="{width}" height="{height}" patternUnits="userSpaceOnUse" patternTransform="rotate({turn})">{tile}</pattern></defs><path fill="url(#g-t)" d="M0 0h1600v1000H0z"/>"##
    )
}

/// Discs one inside the other, every second one in the tone.
fn rings(out: &mut String, x: u32, y: u32, first: u32, step: u32) {
    for n in (0..first / step).rev() {
        let class = if n % 2 == 0 { "g0" } else { "g1" };
        let _ = write!(out, r#"<circle class="{class}" cx="{x}" cy="{y}" r="{}"/>"#, (n + 1) * step);
    }
}

/// Home: the tide around a second, paler body, with the mark riding on its rings.
fn tide() -> String {
    let mut out = String::new();
    rings(&mut out, 1420, 1010, 1330, 95);
    out.push_str(r#"<circle class="g2" cx="1420" cy="1010" r="95"/><g class="g2">"#);
    out.push_str(PETALS);
    out.push_str("</g>");
    // The first petals are drawn where they are defined, out of the window's corner; these are the ones on the rings.
    for (x, y, size) in [(1040, 580, 1.1), (1330, 250, 0.8), (690, 730, 0.7), (1560, 480, 1.3), (330, 330, 0.9)] {
        let _ = write!(out, r##"<use class="g2" href="#g-m" transform="translate({x} {y}) scale({size})"/>"##);
    }
    out
}

/// Games: lamps on the hall's roof, each with its beam, over a row of marquee bulbs.
fn lamps() -> String {
    let mut out = String::new();
    for (x, lean, wide) in [(1500, -760, 300), (1180, -420, 260), (820, 60, 240), (420, 420, 220)] {
        let _ =
            write!(out, r#"<path class="g1" d="M{} 0L{} 1000h{wide}L{} 0z"/>"#, x - 22, x + lean - wide / 2, x + 22);
    }
    for n in 0..34 {
        let class = if n % 2 == 0 { "g2" } else { "g1" };
        let _ = write!(out, r#"<circle class="{class}" cx="{}" cy="974" r="11"/>"#, 24 + n * 47);
    }
    out
}

/// News: the press's screen, whose dots swell towards the outer edge until they touch.
fn halftone() -> String {
    let mut out = String::from("<defs>");
    for n in 0..50 {
        let r = 2.5 + 8.2 * f64::from(n * n) / 2500.0;
        let _ = write!(
            out,
            r#"<pattern id="h{n}" width="32" height="32" patternUnits="userSpaceOnUse"><circle class="g1" cx="8" cy="8" r="{r:.1}"/><circle class="g1" cx="24" cy="24" r="{r:.1}"/></pattern>"#
        );
    }
    out.push_str("</defs>");
    for n in 0..50 {
        let _ = write!(out, r##"<path fill="url(#h{n})" d="M{} 0h32v1000h-32z"/>"##, n * 32);
    }
    out
}

/// Library: a book's endpaper, combed into shells.
fn endpaper() -> String {
    let mut tile = String::new();
    // From the row above the tile's top to the one under its foot: each lies over the one before.
    for row in -3..=2_i32 {
        for column in 0..3 {
            let x = column * 200 - (row & 1) * 100;
            for (at, r) in [100, 78, 56, 34, 14].into_iter().enumerate() {
                let class = ["g1", "g0", "g1", "g0", "g2"][at];
                let _ = write!(tile, r#"<circle class="{class}" cx="{x}" cy="{}" r="{r}"/>"#, row * 60 + 100);
            }
        }
    }
    tiled(200, 120, 0, &tile)
}

/// Communities: a quilt laid out large, petals, quarter discs and half squares.
fn quilt() -> String {
    const S: i32 = 160;
    let cell = |x: i32, y: i32, body: &str| {
        let mut out = String::new();
        let _ = write!(out, r#"<g transform="translate({} {})">{body}</g>"#, x * S, y * S);
        out
    };
    let petal = r#"<path class="g1" d="M0 0A160 160 0 0 1 160 160A160 160 0 0 1 0 0z"/>"#;
    let mirrored = r#"<path class="g2" d="M160 0A160 160 0 0 0 0 160A160 160 0 0 0 160 0z"/>"#;
    let quarter = r#"<path class="g1" d="M0 0h160A160 160 0 0 1 0 160z"/>"#;
    let half = r#"<path class="g2" d="M0 0h160L0 160z"/>"#;
    let disc = r#"<circle class="g1" cx="80" cy="80" r="52"/>"#;
    let square = r#"<path class="g1" d="M0 0h160v160H0z"/>"#;
    let tile = [
        cell(0, 0, petal),
        cell(1, 0, disc),
        cell(2, 0, half),
        cell(0, 1, square),
        cell(1, 1, mirrored),
        cell(2, 1, quarter),
        cell(0, 2, quarter),
        cell(2, 2, petal),
        cell(3, 0, quarter),
        cell(3, 1, disc),
        cell(3, 2, mirrored),
    ]
    .concat();
    tiled(640, 480, 0, &tile)
}

/// Predictions: the hall's route map, great circles leaving one port over a globe of dots.
fn routes() -> String {
    let mut out = String::from("<defs>");
    out.push_str(PETALS);
    out.push_str(r#"<pattern id="r-d" width="26" height="26" patternUnits="userSpaceOnUse"><circle class="g2" cx="13" cy="13" r="4"/></pattern></defs><circle fill="url(#r-d)" cx="1340" cy="1180" r="640"/><circle class="l1" fill="none" stroke-width="3" cx="1340" cy="1180" r="690"/>"#);
    for (x, y, bend) in [(120, 640, 60), (380, 230, 30), (760, 60, 90), (1180, 120, 260), (1580, 300, 520)] {
        let _ = write!(
            out,
            r#"<path class="l1" fill="none" stroke-width="7" stroke-dasharray="2 22" stroke-linecap="round" d="M1240 790Q{} {bend} {x} {y}"/><circle class="g1" cx="{x}" cy="{y}" r="26"/><circle class="g0" cx="{x}" cy="{y}" r="9"/>"#,
            (x + 1240) / 2
        );
    }
    out.push_str(r##"<use class="g2" href="#g-m" transform="translate(1240 790) scale(1.8)"/>"##);
    out
}

/// Create: the sound stage's floor, its marks taped down where people will stand, and one great clapper stick
/// leaning in from the corner.
fn stage() -> String {
    let mut out = String::from("<defs>");
    out.push_str(PETALS);
    out.push_str("</defs>");
    // The floor's boards, running to a point above the window.
    for x in [-700, -180, 340, 860, 1380, 1900, 2420] {
        let _ = write!(out, r#"<path class="l1" fill="none" stroke-width="3" d="M800 -420L{x} 1000"/>"#);
    }
    // Tape marks: a T to stand on, a cross to look at.
    for (x, y, turn) in [(230, 760, -8), (560, 330, 12), (1090, 860, 4), (1420, 420, -14)] {
        let _ = write!(
            out,
            r#"<g class="g2" transform="translate({x} {y}) rotate({turn})"><path d="M-60-12h120v24h-120zM-12 12h24v70h-24z"/></g>"#
        );
    }
    out.push_str(r#"<g transform="translate(1660 1010) rotate(-24)"><path class="g1" d="M-900-70H0v140h-900z"/>"#);
    for n in 0..6 {
        let x = -840 + n * 150;
        let _ = write!(out, r#"<path class="g2" d="M{x}-70h64l-80 140h-64z"/>"#);
    }
    out.push_str(r##"</g><use class="g2" href="#g-m" transform="translate(880 170) scale(1.5)"/>"##);
    out
}

/// Store: the machine's coils, one row over the other.
fn coils() -> String {
    tiled(
        66,
        250,
        0,
        r#"<g class="l1" stroke-width="13"><path d="M-66 40C-66 -10 0 -10 0 100S66 210 66 100S0 -10 0 40"/><path d="M0 40C0 -10 66 -10 66 100S132 210 132 100S66 -10 66 40"/></g><path class="g1" d="M0 204h66v9H0z"/>"#,
    )
}

/// Tools: a cutting mat, ruled in tens, with its angles.
fn mat() -> String {
    let mut out = tiled(
        100,
        100,
        0,
        r#"<path class="l1" stroke-width="1" d="M20 0v100M40 0v100M60 0v100M80 0v100M0 20h100M0 40h100M0 60h100M0 80h100"/><path class="l2" stroke-width="3" d="M0 0h100M0 0v100"/>"#,
    );
    out.push_str(r#"<g class="l1" stroke-width="7"><path d="M1600 1000L600 0M1600 1000L1022 0M1600 1000L0 76"/><circle cx="1600" cy="1000" r="420"/><circle cx="1600" cy="1000" r="820"/></g>"#);
    out
}

/// Services: cards on a drum, turned past one another.
fn drum() -> String {
    let mut out = String::from(r#"<g transform="translate(1500 1080)">"#);
    for n in 0..13 {
        let class = if n % 2 == 0 { "g1" } else { "g2" };
        let _ = write!(
            out,
            r#"<g transform="rotate({})"><rect class="{class}" x="-150" y="-1180" width="300" height="860" rx="26"/><circle class="g0" cy="-1130" r="16"/></g>"#,
            -96 + n * 16
        );
    }
    out.push_str(r#"<circle class="g0" r="330"/><circle class="g1" r="190"/></g>"#);
    out
}

/// Ventures: the rosette of a share certificate.
fn guilloche() -> String {
    let mut out = String::from(
        r#"<defs><g id="g-q"><ellipse rx="700" ry="250"/><ellipse rx="560" ry="150"/></g></defs><g class="l1" stroke-width="2.5" transform="translate(1290 640)">"#,
    );
    for n in 0..30 {
        let _ = write!(out, r##"<use href="#g-q" transform="rotate({})"/>"##, n * 6);
    }
    out.push_str(r#"</g><g class="l1" stroke-width="2.5">"#);
    for n in 0..12 {
        let _ = write!(
            out,
            r#"<path d="M0 {y}q50 -46 100 0t100 0t100 0t100 0t100 0t100 0t100 0t100 0"/>"#,
            y = 40 + n * 12
        );
    }
    out.push_str("</g>");
    out
}

/// Developer: a switchboard, its cords hanging from jack to jack.
fn cords() -> String {
    let mut out =
        tiled(100, 100, 0, r#"<circle class="g1" cx="50" cy="50" r="17"/><circle class="g0" cx="50" cy="50" r="8"/>"#);
    out.push_str(r#"<g class="l2" stroke-width="20" stroke-linecap="round">"#);
    for (x, y, across, down) in [
        (1550, 150, -500, 520),
        (1250, 50, -600, 760),
        (1450, 550, -300, 420),
        (750, 250, -500, 560),
        (1350, 250, 200, 480),
    ] {
        let _ = write!(out, r#"<path d="M{x} {y}c0 {down} {across} {down} {across} {}"/>"#, 200);
        let _ = write!(out, r#"<path d="M{x} {y}h0"/>"#);
    }
    out.push_str("</g>");
    out
}

/// A profile: the straps of backstage passes, hung across one another.
fn lanyards() -> String {
    let mut out = String::new();
    // Each strap lies over the one before it: its edge in the ground's own colour, the band, and the mark woven in.
    for (x, lean) in [(1540, -34), (560, 28), (1130, 24), (1010, -30), (1690, 22)] {
        let _ = write!(
            out,
            r#"<g transform="translate({x} -120) rotate({lean})"><path class="g0" d="M-78 0h156v1500h-156z"/><path class="g1" d="M-62 0h124v1500h-124z"/><g class="g2">"#
        );
        for at in 0..8 {
            let _ = write!(out, r##"<use href="#g-m" transform="translate(0 {}) scale(.85)"/>"##, 90 + at * 180);
        }
        out.push_str("</g></g>");
    }
    format!("<defs>{PETALS}</defs>{out}")
}

/// A post: a postmark, struck large in its writer's colour.
fn postmark() -> String {
    let mut out = String::from(
        r#"<g class="l1" transform="translate(1310 690) rotate(-14)" stroke-width="16"><circle r="300"/><circle r="236"/></g><g class="l1" stroke-width="16">"#,
    );
    for n in 0..6 {
        let _ = write!(
            out,
            r#"<path d="M-20 {}q75 -60 150 0t150 0t150 0t150 0t150 0t150 0" transform="rotate(-14 1310 690)"/>"#,
            540 + n * 62
        );
    }
    let _ = write!(out, r#"</g><g class="g1" transform="translate(1310 690) rotate(-14) scale(3)">{PETALS}</g>"#);
    out
}

/// Explore: an orrery's orbits off one corner, its bodies on them and the ticks of a chart's edge.
fn orrery() -> String {
    let mut out = String::new();
    for (n, r) in [230, 420, 640, 890, 1160].into_iter().enumerate() {
        let _ = write!(out, r#"<circle class="l1" fill="none" stroke-width="2" cx="1500" cy="80" r="{r}"/>"#);
        let angle = 1.7 + n as f64 * 0.37;
        let (x, y) = (1500.0 + f64::from(r) * angle.cos(), 80.0 + f64::from(r) * angle.sin());
        let _ = write!(out, r#"<circle class="g{}" cx="{x:.0}" cy="{y:.0}" r="{}"/>"#, 1 + n % 2, 14 + n * 9);
    }
    out.push_str(r#"<circle class="g1" cx="1500" cy="80" r="110"/>"#);
    for n in 0..40 {
        let _ = write!(
            out,
            r#"<path class="g2" d="M{} 1000v-{}h3v{}z"/>"#,
            n * 40 + 8,
            14 + 16 * u8::from(n % 5 == 0),
            14 + 16 * u8::from(n % 5 == 0)
        );
    }
    out
}

/// A tag's page: luggage labels, tied on.
fn labels() -> String {
    let mut out = String::new();
    for (x, y, turn, class) in [
        (1240, 250, -24, "g1"),
        (1330, 700, 12, "g2"),
        (640, 800, -8, "g1"),
        (560, 180, 18, "g1"),
        (60, 620, -30, "g2"),
    ] {
        let _ = write!(
            out,
            r#"<g transform="translate({x} {y}) rotate({turn})"><path class="{class}" d="M-190 0l90 -110h330q30 0 30 30v160q0 30 -30 30h-330z"/><circle class="g0" cx="-110" r="26"/><path class="l1" stroke-width="7" d="M-110 0q-120 -160 -300 -90"/></g>"#
        );
    }
    out
}

/// The legal pages: ruled paper, and the seal at its foot.
fn ledger() -> String {
    let mut out = tiled(1600, 44, 0, r#"<path class="g1" d="M0 0h1600v3H0z"/>"#);
    out.push_str(r#"<path class="g2" d="M1180 0h5v1000h-5zM1196 0h3v1000h-3z"/><g transform="translate(1380 780)"><circle class="g2" r="150"/><circle class="g1" r="126"/><g class="g2" transform="scale(2.1)">"#);
    out.push_str(PETALS);
    out.push_str("</g></g>");
    out
}

/// Settings: the desk's faders at rest, each slot with its scale and cap, under a row of dials.
fn faders() -> String {
    let mut out = String::new();
    for (at, cap) in [640, 470, 720, 380, 560, 800, 430, 660].into_iter().enumerate() {
        let x = 120 + at * 196;
        let _ = write!(
            out,
            r#"<path class="l1" stroke-width="10" d="M{x} 300v620"/><path class="g1" d="M{} 320h14v4h-14zm0 100h14v4h-14zm0 100h14v4h-14zm0 100h14v4h-14zm0 100h14v4h-14z"/><rect class="g2" x="{}" y="{cap}" width="84" height="120" rx="22"/><path class="hole" stroke-width="6" d="M{} {}h60"/><circle class="g1" cx="{x}" cy="150" r="54"/><path class="hole" stroke-width="10" d="M{x} 150v-46"/>"#,
            x - 46,
            x - 42,
            x - 30,
            cap + 60,
        );
    }
    out
}

/// Credits: the leader before the reel.
fn leader() -> String {
    String::from(
        r#"<path class="g1" d="M1180 520L1180 -600A1120 1120 0 0 1 2150 1080z"/><g class="l2" stroke-width="7"><path d="M0 520h1600M1180 0v1000"/><circle cx="1180" cy="520" r="400"/><circle cx="1180" cy="520" r="330"/></g>"#,
    )
}

/// The museum: the site's years as strata.
fn strata() -> String {
    let mut out = String::new();
    for (n, y) in [180, 330, 430, 610, 690, 850].into_iter().enumerate() {
        let class = ["g1", "g0", "g2", "g1", "g0", "g2"][n];
        let rise = [90, -70, 110, -90, 60, -80][n];
        let _ = write!(
            out,
            r#"<path class="{class}" d="M0 {y}c300 {rise} 500 {rise} 800 0s500 {} 800 0V1000H0z"/>"#,
            -rise
        );
    }
    out
}

/// Security: a vault's door and its bolts.
fn vault() -> String {
    let mut out = String::from(r#"<g transform="translate(1330 620)"><g class="g2">"#);
    for n in 0..12 {
        let _ =
            write!(out, r#"<rect x="-38" y="-640" width="76" height="190" rx="20" transform="rotate({})"/>"#, n * 30);
    }
    out.push_str(r#"</g><circle class="g1" r="520"/><circle class="g0" r="440"/><circle class="g1" r="400"/><g class="g2" transform="scale(4.6)">"#);
    out.push_str(PETALS);
    out.push_str(r#"</g><circle class="g0" r="56"/></g>"#);
    out
}

/// History: two reels and the tape between them.
fn reels() -> String {
    let mut out = String::from(r#"<path class="g2" d="M560 1000L1240 900v22L560 1022z"/>"#);
    for (x, y, r) in [(1290, 540, 380), (330, 760, 250)] {
        let _ = write!(
            out,
            r#"<g transform="translate({x} {y})"><circle class="g1" r="{r}"/><circle class="g2" r="{}"/>"#,
            r / 5
        );
        for n in 0..3 {
            let _ = write!(
                out,
                r#"<circle class="g0" cy="-{}" r="{}" transform="rotate({})"/>"#,
                r * 6 / 11,
                r / 4,
                n * 120
            );
        }
        out.push_str("</g>");
    }
    out
}

/// Quotes: the marks themselves.
fn marks() -> String {
    let mark = "M0 0h330v300c0 210 -110 340 -300 390l-40 -90c110 -40 170 -120 176 -250H0z";
    format!(
        r#"<g transform="translate(850 170)"><path class="g1" d="{mark}"/><path class="g1" transform="translate(400 0)" d="{mark}"/></g>"#
    )
}

/// The mark over the whole ground, small in the middle of the page and large at its outer edge.
fn petals() -> String {
    let mut out = String::from("<defs>");
    out.push_str(PETALS);
    out.push_str("</defs>");
    for row in 0..8 {
        for column in 0..12 {
            let (x, y) = (60 + column * 136 + (row % 2) * 68, 60 + row * 128);
            let size = 0.25 + 0.85 * f64::from(column * column) / 121.0;
            let class = if (row + column) % 5 == 0 { "g2" } else { "g1" };
            let _ =
                write!(out, r##"<use class="{class}" href="#g-m" transform="translate({x} {y}) scale({size:.2})"/>"##);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_in_the_frame_has_a_ground_of_its_own_colour() {
        let sheet = SHEET;
        // The document's alone: a control with a `data-set` of its own is no page.
        assert!(sheet.contains(":where(html)[data-set]{"));
        for page in crate::pages::PAGES.iter().filter(|page| !page.bare) {
            let ground = of(page.path).unwrap_or_else(|| panic!("{} has no ground", page.path));
            assert!(sheet.contains(&["[data-set='", ground.set, "']"].concat()), "{} has no colour", ground.set);
            // Its colour is one of the theme's, so another theme gives another ground: never a hue written here.
            let rule =
                sheet.split(&["[data-set='", ground.set, "']{"].concat()).nth(1).and_then(|r| r.split('}').next());
            let rule = rule.unwrap_or_else(|| panic!("{} has no rule", ground.set));
            for part in rule.split(';') {
                let own = part.starts_with("--set-glow:var(--site-glow-")
                    || part.starts_with("--set-turn:")
                    || part.starts_with("--set-c:");
                assert!(own, "{}: {part}", ground.set);
                let turn = part.strip_prefix("--set-turn:").map_or(0, |n| n.parse::<i32>().unwrap());
                assert!(turn.abs() <= 30, "{} is turned out of its theme's colour", ground.set);
            }
            let drawing = ground.markup();
            // It goes out with every page.
            assert!(drawing.len() < 12_000, "{}: {} bytes", ground.set, drawing.len());
        }
    }
}
