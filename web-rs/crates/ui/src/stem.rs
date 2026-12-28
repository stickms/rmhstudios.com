//! The arithmetic of the desktop stem and of the globe's move across it (`components/shell/stem-fit.ts`,
//! `globe-home.ts`). Apart from the browser code, so that it is tested natively.

/// One place in the stem, in the order it is drawn.
pub struct Row {
    /// Its own height, without a page's index that may hang under it.
    pub size: f64,
    /// Which group it is in: an index into `heads`.
    pub group: usize,
    /// Feed, and the place on screen: these never give way.
    pub keep: bool,
}

pub struct Fit {
    pub shown: Vec<bool>,
    /// For each of `heads`: whether its group has a place in view.
    pub groups: Vec<bool>,
    /// The height the page's index is given. Under its own height, it scrolls.
    pub local: f64,
}

/// What a page's index keeps however short the window is: its margins and two 28px rows.
const LOCAL_FLOOR: f64 = 64.0;

/// The height of every shown place, the heads of their groups and the page's index.
pub fn height(rows: &[Row], heads: &[f64], shown: &[bool], local: f64) -> f64 {
    let mut counted = vec![false; heads.len()];
    let mut sum = local;
    for (row, _) in rows.iter().zip(shown).filter(|(_, shown)| **shown) {
        sum += row.size;
        if !std::mem::replace(&mut counted[row.group], true) {
            sum += heads[row.group];
        }
    }
    sum
}

/// Which places the stem shows in `room` pixels. When they do not all fit, a "More" row (`more` pixels) holds the ones
/// that give way. Feed and the place on screen, with its page's index (`local` pixels), are paid for first; the others
/// take what is left in order, so they give way from the last one up. A group's head (`heads`) goes with its last place.
/// An index taller than what those leave is given that much, and scrolls.
pub fn fit(rows: &[Row], heads: &[f64], room: f64, local: f64, more: f64) -> Fit {
    let mut shown = vec![true; rows.len()];
    let all = height(rows, heads, &shown, local) <= room;
    let mut groups = vec![false; heads.len()];
    if all {
        rows.iter().for_each(|row| groups[row.group] = true);
        return Fit { shown, groups, local };
    }
    // Nothing gives way when only Feed and the open place are listed, so there is nothing for "More" to hold.
    let mut used = if rows.iter().all(|row| row.keep) { 0.0 } else { more };
    let cost = |row: &Row, groups: &[bool]| row.size + if groups[row.group] { 0.0 } else { heads[row.group] };
    for row in rows.iter().filter(|row| row.keep) {
        used += cost(row, &groups);
        groups[row.group] = true;
    }
    let given = local.min(LOCAL_FLOOR.max(room - used));
    used += given;
    shown.iter_mut().zip(rows).for_each(|(shown, row)| *shown = row.keep);
    for (shown, row) in shown.iter_mut().zip(rows).filter(|(_, row)| !row.keep) {
        used += cost(row, &groups);
        if used > room {
            break;
        }
        *shown = true;
        groups[row.group] = true;
    }
    Fit { shown, groups, local: given }
}

/// Where the globe is drawn at one step of its way across.
pub struct Step {
    pub x: f64,
    pub y: f64,
    pub scale_x: f64,
    pub scale_y: f64,
}

pub const STEPS: usize = 32;

/// The path from `dx`, `dy` away at `scale` to rest: an ease in and out, lifted a little in the middle, the ball drawn
/// long by its speed. `sin` is the browser's own there: Rust's would add kilobytes to what every member is sent.
pub fn crossing(dx: f64, dy: f64, scale: f64, sin: fn(f64) -> f64) -> impl Iterator<Item = Step> {
    let lift = (dx.abs() * 0.08).min(96.0);
    (0..=STEPS).map(move |i| {
        let t = i as f64 / STEPS as f64;
        let u = -2.0 * t + 2.0;
        let e = if t < 0.5 { 4.0 * t * t * t } else { 1.0 - u * u * u / 2.0 };
        let arc = sin(std::f64::consts::PI * e);
        let size = scale + (1.0 - scale) * e;
        Step {
            x: dx * (1.0 - e),
            y: dy * (1.0 - e) - lift * arc,
            scale_x: size * (1.0 + 0.14 * arc),
            scale_y: size * (1.0 - 0.09 * arc),
        }
    })
}

/// How far down a computed `transform` draws its element: the `ty` of `matrix()` or `matrix3d()`.
pub fn translate_y(transform: &str) -> &str {
    let at = if transform.starts_with("matrix3d(") { 13 } else { 5 };
    transform.split(['(', ',', ')']).nth(at + 1).map_or("0", str::trim)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The default stem: four words, then two groups behind a 16px hairline each, on 38px rows.
    const NAMES: [&str; 10] =
        ["feed", "inbox", "explore", "create", "games", "news", "library", "developer", "toolbox", "services"];
    const GROUP: [usize; 10] = [0, 0, 0, 0, 1, 1, 1, 2, 2, 2];
    const HEADS: [f64; 3] = [0.0, 16.0, 16.0];
    const ALL: f64 = 10.0 * 38.0 + 32.0;

    fn rows(open: &str) -> Vec<Row> {
        NAMES
            .iter()
            .zip(GROUP)
            .map(|(name, group)| Row { size: 38.0, group, keep: *name == "feed" || *name == open })
            .collect()
    }

    fn shown(open: &str, room: f64, local: f64, more: f64) -> (Vec<&'static str>, Vec<usize>, f64) {
        let fit = fit(&rows(open), &HEADS, room, local, more);
        let names = NAMES.iter().zip(&fit.shown).filter(|(_, s)| **s).map(|(n, _)| *n).collect();
        let groups = (0..HEADS.len()).filter(|g| fit.groups[*g]).collect();
        (names, groups, fit.local)
    }

    #[test]
    fn every_place_shows_when_they_fit_to_the_pixel() {
        assert_eq!(shown("feed", ALL, 0.0, 0.0).0, NAMES);
        assert_eq!(shown("feed", ALL - 1.0, 0.0, 0.0).0, NAMES[..9]);
    }

    #[test]
    fn the_open_place_keeps_its_whole_index_and_the_others_go_from_the_last() {
        let (names, _, local) = shown("toolbox", 38.0 + 16.0 + 38.0 + 344.0 + 2.0 * 38.0, 344.0, 0.0);
        assert_eq!((names, local), (vec!["feed", "inbox", "explore", "toolbox"], 344.0));
    }

    #[test]
    fn the_index_is_capped_when_even_those_two_do_not_fit() {
        let (names, _, local) = shown("toolbox", 400.0, 900.0, 0.0);
        assert_eq!((names, local), (vec!["feed", "toolbox"], 400.0 - 38.0 - 16.0 - 38.0));
        let (names, _, local) = shown("explore", 38.0 * 3.0 + 232.0, 232.0, 0.0);
        assert_eq!((names, local), (vec!["feed", "inbox", "explore"], 232.0));
    }

    #[test]
    fn a_hairline_stays_only_for_a_group_with_a_place_in_view() {
        assert_eq!(shown("toolbox", 300.0, 100.0, 0.0).1, [0, 2]);
    }

    #[test]
    fn the_more_row_is_paid_for_only_when_a_place_gives_way() {
        assert_eq!(shown("feed", ALL, 0.0, 38.0).0, NAMES);
        assert_eq!(shown("feed", ALL - 1.0, 0.0, 38.0).0, NAMES[..8]);
    }

    #[test]
    fn the_height_is_the_rows_their_heads_and_the_index() {
        assert_eq!(height(&rows("feed"), &HEADS, &[true; 10], 100.0), ALL + 100.0);
    }

    #[test]
    fn nothing_after_the_first_place_that_does_not_fit_comes_back() {
        let rest: Vec<_> = NAMES.iter().copied().filter(|n| *n != "toolbox").collect();
        for room in (0..600).step_by(7) {
            let mut names = shown("toolbox", f64::from(room), 120.0, 0.0).0;
            names.retain(|n| *n != "toolbox");
            assert_eq!(names, rest[..names.len()]);
            assert_eq!(names.first(), Some(&"feed"));
        }
    }

    #[test]
    fn the_crossing_starts_where_the_globe_was_and_ends_at_rest() {
        let path: Vec<_> = crossing(-950.0, 640.0, 96.0 / 124.0, f64::sin).collect();
        assert_eq!(path.len(), STEPS + 1);
        let (first, last) = (&path[0], &path[STEPS]);
        assert_eq!((first.x, first.y), (-950.0, 640.0));
        assert!((first.scale_x - 96.0 / 124.0).abs() < 1e-9 && first.scale_x == first.scale_y);
        assert!(last.x.abs() < 1e-9 && last.y.abs() < 1e-9 && (last.scale_x - 1.0).abs() < 1e-9);
        // Lifted in the middle.
        assert!(path[STEPS / 2].y < 320.0);
    }

    #[test]
    fn a_transforms_ty_is_read() {
        assert_eq!(translate_y("matrix(1, 0, 0, 1, 4, -12.5)"), "-12.5");
        assert_eq!(translate_y("matrix3d(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 4, 9, 0, 1)"), "9");
        assert_eq!(translate_y("none"), "0");
    }
}
