//! The tape's arithmetic (`components/rmh-capital/tape/tape-math.ts`, which says why each rule is what it is; and the
//! bottom bar's track, `chrome/track.ts`).
//!
//! Positions are logical: pixels from the track's inline start, growing toward its inline end, whatever the writing
//! direction. A right-to-left scroller reports `scrollLeft` as 0 at the start and negative toward the end, so
//! `logical = scrollLeft * sign`, with `sign` -1 under RTL.

/// JavaScript's `Math.round`.
pub fn round(v: f64) -> f64 {
    (v + 0.5).floor()
}

/// `v` held inside `min..max`; an empty range answers `min`.
pub fn clamp(v: f64, min: f64, max: f64) -> f64 {
    if max < min || v < min {
        min
    } else if v > max {
        max
    } else {
        v
    }
}

pub fn to_logical(scroll_left: f64, sign: f64) -> f64 {
    (scroll_left * sign).max(0.0)
}

pub fn progress(pos: f64, max: f64) -> f64 {
    if max > 0.0 { clamp(pos / max, 0.0, 1.0) } else { 0.0 }
}

/// One panel as the rail sees it.
#[derive(Clone, Default)]
pub struct Panel {
    pub anchor: f64,
    pub start: f64,
    pub width: f64,
    pub tick: Option<String>,
    pub x: Option<f64>,
    pub x_end: Option<f64>,
    pub stop: bool,
    pub stack: Option<usize>,
    pub edge: bool,
}

#[derive(Clone, Default)]
pub struct Item {
    pub top: f64,
    pub h: Option<f64>,
    pub tick: Option<String>,
    pub x: Option<f64>,
}

/// One pinned stack as the tape sees it.
#[derive(Clone, Default)]
pub struct Stack {
    pub start: f64,
    pub run: f64,
    pub over: f64,
    pub win: f64,
    pub items: Vec<Item>,
    pub cards: bool,
    /// A stack that scrolls natively: the item its own scroll shows.
    pub at: Option<usize>,
    pub shifts: Option<Vec<f64>>,
    pub hold: f64,
    pub tail: usize,
    pub gap: f64,
    pub stage: bool,
    pub keep: Option<Vec<bool>>,
}

pub const HOLD_SCREENS: f64 = 0.5;
pub const TAIL_GAP_SCREENS: f64 = 1.0;
pub const TAIL_ROW_MIN: f64 = 48.0;
/// The room above an item in the window.
pub const ITEM_LEAD: f64 = 28.0;
/// Slack, so a position a hair short of a stop still counts as at it.
pub const STOP_EPS: f64 = 4.0;
pub const MERGE_SCREENS: f64 = 0.25;
pub const GROUND_SNAP_REACH: f64 = 1.0 / 3.0;
/// The gap kept between a screen edge and a block it leaves whole.
pub const EDGE_GUTTER: f64 = 8.0;
pub const SLIVER: f64 = 0.3;
pub const PAGE_SHARE: f64 = 0.8;
pub const TICK_EPS: f64 = 1.0;
pub const KEY_STEP: f64 = 160.0;

/// The tape px over which a stack's column moves.
pub fn travel(s: &Stack) -> f64 {
    (s.run - s.hold).max(0.0)
}

pub fn held(shifts: &[f64]) -> bool {
    shifts.len() > 1 && shifts[shifts.len() - 1] == shifts[shifts.len() - 2]
}

/// How many items at the column's end share the last shift with the one before them.
pub fn tail(shifts: &[f64]) -> usize {
    if !held(shifts) {
        return 0;
    }
    let last = shifts[shifts.len() - 1];
    (1..shifts.len()).rev().take_while(|&i| shifts[i - 1] == last).count()
}

/// The pinned tail of a run: `(hold, gap)`.
pub fn hold(tail: usize, viewport: f64, stage: bool, pitch: f64, none: bool) -> (f64, f64) {
    if none {
        return (0.0, 0.0);
    }
    if tail > 0 && stage {
        let gap = if pitch > 0.0 { round(pitch).max(TAIL_ROW_MIN) } else { round(viewport * TAIL_GAP_SCREENS) };
        return (tail as f64 * gap, gap);
    }
    let half = round(viewport * HOLD_SCREENS);
    if tail > 0 {
        let gap = (half / tail as f64).floor().max(1.0);
        return (gap * tail as f64, gap);
    }
    (half, 0.0)
}

/// How far the column moves for item `i` to head the window.
pub fn head_shift(items: &[Item], i: usize) -> f64 {
    let Some(it) = items.get(i).filter(|_| i > 0) else { return 0.0 };
    let mut j = i;
    while j > 0 && (items[j - 1].top - it.top).abs() < 2.0 {
        j -= 1;
    }
    if j == 0 {
        return 0.0;
    }
    let row = items[j].top;
    let clear = items[..j].iter().filter_map(|p| p.h.map(|h| p.top + h + 1.0)).fold(f64::NEG_INFINITY, f64::max);
    row.min((row - ITEM_LEAD).max(clear)).max(0.0)
}

pub fn over(col_height: f64, win_height: f64, last_shift: f64, held: bool) -> f64 {
    if !(col_height - win_height > 1.0) {
        return 0.0;
    }
    if held {
        return round(last_shift).max(0.0);
    }
    round((col_height - win_height).max(last_shift)).max(0.0)
}

/// How far a pinned column moves for each item's stop.
pub fn shifts(items: &[Item], col_height: f64, win_height: f64, foot: f64) -> Vec<f64> {
    if !(col_height - win_height > 1.0) {
        return vec![0.0; items.len()];
    }
    let mut out: Vec<f64> = Vec::with_capacity(items.len());
    for i in 0..items.len() {
        out.push(if i == 0 { 0.0 } else { round(head_shift(items, i)).max(out[i - 1]) });
    }
    if items.iter().all(|it| it.h.is_some()) {
        let end = items.iter().fold(0.0_f64, |m, it| m.max(it.top + it.h.unwrap_or(0.0)));
        if let Some(k) = out.iter().position(|s| end - s <= win_height - foot) {
            let value = out[k];
            for v in out.iter_mut().skip(k + 1) {
                *v = value;
            }
        }
    }
    out
}

/// Which items head a stop of their own.
pub fn keeps(items: &[Item], shifts: &[f64], win_height: f64, foot: f64) -> Vec<bool> {
    let mut keep = vec![true; items.len()];
    if items.len() < 2 || items.iter().any(|it| it.h.is_none()) || shifts.iter().all(|&v| v == 0.0) {
        return keep;
    }
    keep.fill(false);
    keep[0] = true;
    let room = win_height - foot + 1.0;
    let mut shift = 0.0;
    for _ in 0..items.len() {
        let next = (1..items.len())
            .find(|&i| !keep[i] && items[i].top + items[i].h.unwrap_or(0.0) - shift > room && shifts[i] > shift);
        let Some(u) = next else { break };
        keep[u] = true;
        shift = shifts[u];
    }
    keep
}

/// The window-relative top of the first item the foot cuts, so it can be hidden whole.
pub fn foot_cut(items: &[(f64, f64)], shown: f64, win: f64, foot: f64) -> Option<f64> {
    for &(item_top, h) in items {
        let top = item_top - shown;
        let bottom = top + h;
        if bottom <= win - foot + 1.0 || top >= win || h >= win - foot - ITEM_LEAD || top < ITEM_LEAD - 1.0 {
            continue;
        }
        return Some(round(top));
    }
    None
}

pub fn item_translate(s: &Stack, i: usize) -> f64 {
    if s.items.get(i).is_none() || i == 0 || !(s.over > 0.0) {
        return 0.0;
    }
    let shift = s.shifts.as_ref().and_then(|v| v.get(i).copied()).unwrap_or_else(|| head_shift(&s.items, i));
    clamp(shift, 0.0, s.over)
}

/// Whether a move from `from` to `to` would pass over something never seen whole.
pub fn skips_blocks(blocks: &[Block], from: f64, to: f64, viewport: f64) -> bool {
    let (lo, hi) = (from.min(to), from.max(to));
    blocks.iter().any(|&(a, b)| {
        let seen = |at: f64| a >= at - 0.5 && b <= at + viewport + 0.5;
        !(b - a > viewport - 2.0 * EDGE_GUTTER || b <= lo + viewport || a >= hi || seen(lo) || seen(hi))
    })
}

pub fn stack_progress(pos: f64, s: &Stack) -> f64 {
    let t = travel(s);
    if !(t > 0.0) { 0.0 } else { clamp((pos - s.start) / t, 0.0, 1.0) }
}

/// The tape position at which item `i` of a stack is at the window's top.
pub fn item_stop(s: &Stack, i: usize) -> f64 {
    if s.items.get(i).is_none() || i == 0 || !(s.over > 0.0) {
        return s.start;
    }
    let t = travel(s);
    let first = s.items.len().saturating_sub(1 + s.tail);
    if s.tail > 0 && i > first {
        return s.start + t + (i - first) as f64 * s.gap;
    }
    s.start + item_translate(s, i) / s.over * t
}

pub fn item_stops(s: &Stack) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::new();
    if !(s.run > 0.0) {
        return out;
    }
    let first = s.items.len().saturating_sub(1 + s.tail);
    for i in 1..s.items.len() {
        if s.keep.as_ref().is_some_and(|k| !k.get(i).copied().unwrap_or(false)) {
            continue;
        }
        if s.tail > 0 && i > first {
            let at = if s.stage { item_stop(s, i) } else { item_stop(s, first) };
            if out.last().is_none_or(|p| (p - at).abs() > 0.5) {
                out.push(at);
            }
            continue;
        }
        out.push(item_stop(s, i));
    }
    out
}

/// The last item whose stop the column has passed by more than half the way from the item before it.
pub fn current_at(translates: &[f64], shift: f64) -> usize {
    let mut cur = 0;
    for i in 1..translates.len() {
        let (a, b) = (translates[i - 1], translates[i]);
        if shift >= a + (b - a) / 2.0 - 0.5 {
            cur = i;
        }
    }
    cur
}

fn all_stops(s: &Stack) -> Vec<f64> {
    (0..s.items.len()).map(|i| item_stop(s, i)).collect()
}

/// The item on the reading line as a fraction.
pub fn stack_at(s: &Stack, pos: f64) -> f64 {
    let n = s.items.len();
    if n < 2 {
        return 0.0;
    }
    let stops = all_stops(s);
    let Some(i) = stops.iter().rposition(|&v| v <= pos + 0.5) else { return 0.0 };
    if i >= n - 1 {
        return (n - 1) as f64;
    }
    let (a, b) = (stops[i], stops[i + 1]);
    i as f64 + if b > a { clamp((pos - a) / (b - a), 0.0, 1.0) } else { 0.0 }
}

pub fn stack_current(s: &Stack, pos: f64) -> usize {
    let at = clamp(pos, s.start, s.start + s.run.max(0.0));
    current_at(&all_stops(s), at)
}

/// The tape position that shows the column span `top..bottom` inside the window with `margin` to spare.
pub fn reveal_in_stack(top: f64, bottom: f64, s: &Stack, pos: f64, margin: f64) -> f64 {
    if !(s.run > 0.0) || !(s.over > 0.0) {
        return clamp(pos, s.start, s.start);
    }
    let m = margin.min(s.win / 4.0).max(0.0);
    let shown = stack_progress(pos, s) * s.over;
    let mut off = shown;
    if bottom - top > s.win - 2.0 * m || top - shown < m {
        off = top - m;
    } else if bottom - shown > s.win - m {
        off = bottom - (s.win - m);
    }
    if (off - shown).abs() < 0.5 && pos >= s.start && pos <= s.start + s.run {
        return pos;
    }
    s.start + clamp(off / s.over, 0.0, 1.0) * travel(s)
}

pub fn stop_target(start: f64, width: f64, viewport: f64, mark: f64, pad: f64) -> f64 {
    let lead = clamp(viewport - width, 0.0, (mark - pad).max(0.0));
    (start - lead).max(0.0)
}

pub fn stop_targets(
    panels: &[Panel],
    viewport: f64,
    mark: f64,
    max: f64,
    stacks: &[Stack],
    mut adjust: impl FnMut(f64, &Panel, usize) -> f64,
) -> Vec<f64> {
    let mut all = Vec::new();
    for (i, p) in panels.iter().enumerate() {
        if !p.stop {
            continue;
        }
        let mut at = stop_target(p.start, p.width, viewport, mark, p.anchor - p.start);
        if p.stack.is_none() {
            at = adjust(at, p, i);
        }
        all.push(clamp(at, 0.0, max));
    }
    for s in stacks {
        all.extend(item_stops(s).into_iter().map(|at| clamp(at, 0.0, max)));
    }
    all.sort_by(f64::total_cmp);
    let mut out: Vec<f64> = Vec::new();
    for v in all {
        if out.last().is_none_or(|last| v - last > STOP_EPS) {
            out.push(v);
        }
    }
    out
}

fn whole(a: f64, b: f64, at: f64, viewport: f64) -> bool {
    a >= at - 0.5 && b <= at + viewport + 0.5
}

/// Stops closer than a quarter of a screen made one place.
pub fn merge_stops(stops: &[f64], fixed: &[f64], viewport: f64, blocks: &[Block], boxes: &[Block]) -> Vec<f64> {
    let gap = viewport * MERGE_SCREENS;
    let is_fixed = |x: f64| fixed.iter().any(|f| (f - x).abs() <= STOP_EPS);
    let shows_all = |keep: f64, drop: f64| {
        boxes.iter().all(|&(a, b)| {
            b - a > viewport - 2.0 * EDGE_GUTTER || !whole(a, b, drop, viewport) || whole(a, b, keep, viewport)
        })
    };
    let shown = |at: f64| blocks.iter().filter(|&&(a, b)| whole(a, b, at, viewport)).count();
    let mut out: Vec<f64> = Vec::new();
    for &s in stops {
        let Some(&last) = out.last() else {
            out.push(s);
            continue;
        };
        if s - last >= gap || (is_fixed(last) && is_fixed(s)) {
            out.push(s);
            continue;
        }
        let better = |x: f64, y: f64| {
            let (cx, cy) = (edge_cost(x, viewport, blocks), edge_cost(y, viewport, blocks));
            cx < cy || (cx == cy && shown(x) > shown(y))
        };
        let keep = if is_fixed(last) {
            last
        } else if is_fixed(s) || better(s, last) {
            s
        } else {
            last
        };
        let drop = if keep == last { s } else { last };
        if shows_all(keep, drop) {
            if let Some(end) = out.last_mut() {
                *end = keep;
            }
        } else {
            out.push(s);
        }
    }
    out
}

/// Stops moved so that a ticket on the screen sits its page's padding from the inline start.
pub fn rest_padding(
    stops: &[f64],
    fixed: &[f64],
    viewport: f64,
    blocks: &[Block],
    boxes: &[Block],
    tickets: &[(f64, f64, f64)],
) -> Vec<f64> {
    let mut out = stops.to_vec();
    for i in 0..out.len() {
        let s = out[i];
        if fixed.iter().any(|f| (f - s).abs() <= STOP_EPS) {
            continue;
        }
        let mut want = s;
        for &(a, b, pad) in tickets {
            if whole(a, b, s, viewport) && a - s < pad - 0.5 {
                want = want.min(a - pad);
            }
        }
        if want >= s - 0.5 {
            let here: Vec<_> = tickets.iter().filter(|&&(a, b, _)| whole(a, b, s, viewport)).collect();
            if let [&(a, b, pad)] = here[..]
                && a - s > pad + 0.5
                && s + viewport - b < pad - 0.5
                && whole(a, b, a - pad, viewport)
            {
                want = a - pad;
            }
        }
        if (want - s).abs() <= 0.5 || want < 0.0 {
            continue;
        }
        if i > 0 && want - out[i - 1] < viewport * MERGE_SCREENS {
            continue;
        }
        if out.get(i + 1).is_some_and(|&next| want > s && next - want < viewport * MERGE_SCREENS) {
            continue;
        }
        if edge_cost(want, viewport, blocks) > edge_cost(s, viewport, blocks) {
            continue;
        }
        if !boxes.iter().all(|&(a, b)| {
            b - a > viewport - 2.0 * EDGE_GUTTER || !whole(a, b, s, viewport) || whole(a, b, want, viewport)
        }) {
            continue;
        }
        out[i] = want;
    }
    out
}

pub fn nearest_stop(stops: &[f64], at: f64) -> f64 {
    let mut best = at;
    let mut d = f64::INFINITY;
    for &s in stops {
        if (s - at).abs() < d {
            d = (s - at).abs();
            best = s;
        }
    }
    best
}

pub fn ground_edges(starts: &[f64], deep: &[bool]) -> Vec<f64> {
    (1..starts.len()).filter(|&i| deep.get(i) != deep.get(i - 1)).map(|i| starts[i]).collect()
}

pub fn ground_strip(pos: f64, viewport: f64, edges: &[f64]) -> bool {
    let reach = viewport * GROUND_SNAP_REACH;
    edges.iter().any(|&b| b > pos + 0.5 && b < pos + viewport - 0.5 && (b - pos < reach || pos + viewport - b < reach))
}

/// Where a wheel move gone idle at `pos` may ease to, best first.
pub fn ground_snaps(pos: f64, viewport: f64, edges: &[f64], max: f64, dir: f64) -> Vec<f64> {
    let reach = viewport * GROUND_SNAP_REACH;
    let mut worst = None;
    let mut worst_strip = f64::INFINITY;
    for &b in edges {
        if b <= pos + 0.5 || b >= pos + viewport - 0.5 {
            continue;
        }
        let strip = (b - pos).min(pos + viewport - b);
        if strip < reach && strip < worst_strip {
            worst = Some(b);
            worst_strip = strip;
        }
    }
    let Some(worst) = worst else { return Vec::new() };
    let along = if dir > 0.0 { worst } else { worst - viewport };
    let other = if dir > 0.0 { worst - viewport } else { worst };
    [along, other]
        .into_iter()
        .filter(|&to| to >= 0.0 && to <= max && (to - pos).abs() > 0.5 && !ground_strip(to, viewport, edges))
        .collect()
}

/// Where an idle wheel goes when part of the end panel is on the screen.
pub fn end_settle(pos: f64, viewport: f64, end_start: f64, stops: &[f64], dir: f64) -> Option<f64> {
    if !end_start.is_finite() {
        return None;
    }
    let cap = (end_start - viewport).max(0.0);
    if pos <= cap + STOP_EPS || pos >= end_start - STOP_EPS {
        return None;
    }
    if dir > 0.0 {
        return Some(end_start);
    }
    let back = stops.iter().copied().filter(|&x| x <= cap + STOP_EPS).fold(f64::NEG_INFINITY, f64::max);
    Some(if back == f64::NEG_INFINITY { cap } else { back.min(cap) })
}

/// The logical `(start, end)` of something that must never be cut.
pub type Block = (f64, f64);

/// 2 for a block cut by the screen's inline start, 1 by its end, 3 both, 0 neither.
pub fn edge_cost(at: f64, viewport: f64, blocks: &[Block]) -> u8 {
    let mut cost = 0;
    let end = at + viewport;
    for &(a, b) in blocks {
        if b - a > viewport - 2.0 * EDGE_GUTTER {
            continue;
        }
        if a < at - 0.5 && b > at + 0.5 {
            cost |= 2;
        }
        if a < end - 0.5 && b > end + 0.5 {
            cost |= 1;
        }
        if cost == 3 {
            break;
        }
    }
    cost
}

fn hidden_px(at: f64, viewport: f64, blocks: &[Block]) -> f64 {
    let end = at + viewport;
    let mut n = 0.0;
    for &(a, b) in blocks {
        if b - a > viewport - 2.0 * EDGE_GUTTER {
            continue;
        }
        if a < at - 0.5 && b > at + 0.5 {
            n += at - a;
        }
        if a < end - 0.5 && b > end + 0.5 {
            n += b - end;
        }
    }
    n
}

fn nearest_clean(t: f64, lo: f64, hi: f64, viewport: f64, blocks: &[Block], g: f64) -> f64 {
    let mut cands = vec![t, lo, hi];
    for &(a, b) in blocks {
        if b < lo - g || a > hi + viewport + g {
            continue;
        }
        cands.extend([a - g, b + g, a - g - viewport, b + g - viewport]);
    }
    let mut best = t;
    let mut best_cost = edge_cost(t, viewport, blocks);
    let mut best_hid = if best_cost > 0 { hidden_px(t, viewport, blocks) } else { 0.0 };
    let mut best_d = 0.0;
    for c in cands {
        if c < lo - 0.5 || c > hi + 0.5 {
            continue;
        }
        let cost = edge_cost(c, viewport, blocks);
        let hid = if cost > 0 { hidden_px(c, viewport, blocks) } else { 0.0 };
        let d = (c - t).abs();
        if cost < best_cost
            || (cost == best_cost && (hid < best_hid - 0.5 || ((hid - best_hid).abs() <= 0.5 && d < best_d)))
        {
            (best, best_cost, best_hid, best_d) = (c, cost, hid, d);
        }
    }
    best
}

/// The place between `lo` and `hi` nearest to `target` where no block straddles either screen edge.
pub fn clean_stop(target: f64, lo: f64, hi: f64, viewport: f64, blocks: &[Block]) -> f64 {
    if blocks.is_empty() || hi < lo {
        return target;
    }
    let t = clamp(target, lo, hi);
    if edge_cost(t, viewport, blocks) == 0 {
        return t;
    }
    let best = nearest_clean(t, lo, hi, viewport, blocks, EDGE_GUTTER);
    let cost = edge_cost(best, viewport, blocks);
    if cost == 0 {
        return best;
    }
    let tight = nearest_clean(t, lo, hi, viewport, blocks, 1.0);
    let tc = edge_cost(tight, viewport, blocks);
    if tc < cost {
        return tight;
    }
    if tc == cost && hidden_px(tight, viewport, blocks) + 2.0 * EDGE_GUTTER < hidden_px(best, viewport, blocks) {
        tight
    } else {
        best
    }
}

/// A panel's stop under the reading-edge rule.
#[allow(clippy::too_many_arguments)]
pub fn panel_stop(
    want: f64,
    lo: f64,
    hi: f64,
    wide_lo: f64,
    wide_hi: f64,
    viewport: f64,
    blocks: &[Block],
    edge: f64,
) -> f64 {
    let t = clamp(want, lo, hi);
    if edge_cost(t, viewport, blocks) != 0
        && edge >= lo - 0.5
        && edge <= hi + 0.5
        && edge_cost(edge, viewport, blocks) == 0
    {
        return edge;
    }
    let near = clean_stop(want, lo, hi, viewport, blocks);
    if edge_cost(near, viewport, blocks) == 0 || !(wide_hi >= wide_lo) {
        return near;
    }
    let wide = clean_stop(want, wide_lo, wide_hi, viewport, blocks);
    if edge_cost(wide, viewport, blocks) == 0 { wide } else { near }
}

/// Where a page move the reach cuts short lands (`useTape`'s `settle`).
fn settle(at: f64, lo: f64, hi: f64, far: f64, viewport: f64, blocks: &[Block]) -> f64 {
    let near = clean_stop(at, lo, hi, viewport, blocks);
    if edge_cost(near, viewport, blocks) == 0 {
        return near;
    }
    let whole = clean_stop(at, far.min(at), far.max(at), viewport, blocks);
    if edge_cost(whole, viewport, blocks) == 0 { whole } else { near }
}

/// What a capped page move may land on: the screen's width and the reading blocks.
pub type Settle<'a> = Option<(f64, &'a [Block])>;

pub fn next_stop(stops: &[f64], pos: f64, max: f64, reach: f64, clean: Settle) -> f64 {
    let to = stops.iter().copied().find(|&s| s > pos + STOP_EPS).unwrap_or(max).min(max);
    if to - (pos + reach) < SLIVER * reach {
        return to;
    }
    let at = pos + reach;
    let Some((viewport, blocks)) = clean else { return at };
    let far = at.max((to - STOP_EPS).min(pos + reach / PAGE_SHARE));
    clamp(settle(at, pos + 0.4 * reach, at, far, viewport, blocks), pos + 0.4 * reach, far)
}

pub fn previous_stop(stops: &[f64], pos: f64, reach: f64, clean: Settle) -> f64 {
    let to = stops.iter().rev().copied().find(|&s| s < pos - STOP_EPS).unwrap_or(0.0).max(0.0);
    if pos - reach - to < SLIVER * reach {
        return to;
    }
    let at = pos - reach;
    let Some((viewport, blocks)) = clean else { return at };
    let far = at.min((to + STOP_EPS).max(pos - reach / PAGE_SHARE));
    clamp(settle(at, at, pos - 0.4 * reach, far, viewport, blocks), far, pos - 0.4 * reach)
}

/// A panel paginated into columns (an article).
#[derive(Clone, Copy)]
pub struct Pages {
    pub origin: f64,
    pub pitch: f64,
    pub end: f64,
}

/// One Back or Forward move inside paginated columns.
pub fn page_hop(dir: f64, pos: f64, reach: f64, viewport: f64, pages: &Pages) -> Option<f64> {
    let Pages { origin, pitch, end } = *pages;
    if !(pitch > 0.0) {
        return None;
    }
    let k_max = ((end - viewport - origin + 0.5) / pitch).floor();
    if k_max < 0.0 {
        return None;
    }
    if dir > 0.0 {
        let k_lo = (((pos + STOP_EPS - origin) / pitch).floor() + 1.0).max(0.0);
        if k_lo > k_max {
            return None;
        }
        let k_reach = ((pos + reach - origin) / pitch).floor();
        return Some(origin + clamp(k_reach, k_lo, k_max) * pitch);
    }
    let k_hi = k_max.min(((pos - STOP_EPS - origin) / pitch).ceil() - 1.0);
    if k_hi < 0.0 {
        return None;
    }
    let k_reach = ((pos - reach - origin) / pitch).ceil();
    Some(origin + clamp(k_reach, 0.0, k_hi) * pitch)
}

pub fn page_reach(viewport: f64) -> f64 {
    (viewport * PAGE_SHARE).max(1.0)
}

pub fn stop_index(stops: &[f64], pos: f64) -> usize {
    stops.iter().filter(|&&s| s <= pos + STOP_EPS).count().max(1)
}

pub fn panel_at(panels: &[Panel], m: f64) -> Option<usize> {
    if panels.is_empty() {
        return None;
    }
    Some(panels.iter().rposition(|p| p.anchor <= m + TICK_EPS).unwrap_or(0))
}

/// The panel whose box holds logical position `at`.
pub fn panel_under(panels: &[Panel], at: f64) -> Option<usize> {
    if panels.is_empty() {
        return None;
    }
    Some(panels.iter().rposition(|p| p.start <= at).unwrap_or(0))
}

/// The axis value at the marker.
pub fn x_at(a: &Panel, x: f64, b: Option<&Panel>, m: f64) -> f64 {
    let next = b.and_then(|b| b.x.map(|bx| (b.anchor, bx)));
    if let Some(x_end) = a.x_end {
        let end = a.start + a.width;
        if m <= end {
            return x + (x_end - x) * clamp((m - a.anchor) / (end - a.anchor).max(1.0), 0.0, 1.0);
        }
        return match next {
            Some((anchor, bx)) if anchor > end => x_end + (bx - x_end) * clamp((m - end) / (anchor - end), 0.0, 1.0),
            _ => x_end,
        };
    }
    match next {
        Some((anchor, bx)) if anchor > a.anchor => x + (bx - x) * clamp((m - a.anchor) / (anchor - a.anchor), 0.0, 1.0),
        _ => x,
    }
}

type Readout<'a> = Option<&'a dyn Fn(f64) -> String>;

fn stack_readout(s: &Stack, pos: f64, readout: Readout, fallback: &str) -> String {
    let Some(cur) = s.items.get(stack_current(s, pos)) else { return fallback.to_owned() };
    if let (Some(cx), Some(read)) = (cur.x, readout) {
        let i = (1..s.items.len()).rfind(|&k| item_stop(s, k) <= pos + 0.5).unwrap_or(0);
        let Some(x) = s.items[i].x else { return read(cx) };
        let next = s.items.get(i + 1).and_then(|n| n.x);
        let Some(nx) = next.filter(|_| s.run > 0.0) else { return read(x) };
        let a = item_stop(s, i);
        let far = item_stop(s, i + 1);
        let b = if item_translate(s, i) == item_translate(s, i + 1) { a + (far - a) / 2.0 } else { far };
        let f = if b > a { clamp((pos - a) / (b - a), 0.0, 1.0) } else { 0.0 };
        return read(x + (nx - x) * f);
    }
    cur.tick.clone().unwrap_or_else(|| fallback.to_owned())
}

/// What the rail prints at marker position `m`.
pub fn readout_at(panels: &[Panel], m: f64, readout: Readout, stacks: &[Stack], mark: f64) -> String {
    let Some(i) = panel_at(panels, m) else { return String::new() };
    let p = &panels[i];
    if let Some(s) = p.stack.and_then(|at| stacks.get(at)).filter(|s| !s.items.is_empty()) {
        if s.run > 0.0 {
            return stack_readout(s, m - mark, readout, p.tick.as_deref().unwrap_or(""));
        }
        if let Some(at) = s.at {
            let it = &s.items[at.min(s.items.len() - 1)];
            if let (Some(x), Some(read)) = (it.x, readout) {
                return read(x);
            }
            if let Some(tick) = &it.tick {
                return tick.clone();
            }
        }
    }
    if let (Some(x), Some(read)) = (p.x, readout) {
        return read(x_at(p, x, panels.get(i + 1), m));
    }
    panels[..=i].iter().rev().find_map(|p| p.tick.clone()).unwrap_or_default()
}

/// The chapter under the marker, by where the marker enters each.
pub fn chapter_at(starts: &[f64], m: f64) -> Option<usize> {
    if starts.is_empty() {
        return None;
    }
    Some(starts.iter().rposition(|&s| s <= m + 0.5).unwrap_or(0))
}

/// How long a link's travel takes, in seconds.
pub fn travel_duration(distance: f64, viewport: f64) -> f64 {
    if !(distance.abs() > 0.5) {
        return 0.0;
    }
    let screens = distance.abs() / viewport.max(1.0);
    clamp(0.9 * (screens / 3.0).sqrt(), 0.45, 1.5)
}

/// Whether the tape takes a wheel event.
pub fn takes_wheel(dx: f64, dy: f64, ctrl: bool, inner_can_scroll: bool) -> bool {
    !ctrl && dy.abs() > dx.abs() && !inner_can_scroll
}

pub fn wheel_pixels(delta: f64, mode: u32, page: f64) -> f64 {
    match mode {
        1 => delta * 16.0,
        2 => delta * page,
        _ => delta,
    }
}

pub fn can_scroll_by(top: f64, client: f64, scroll: f64, dy: f64) -> bool {
    if scroll - client <= 1.0 {
        return false;
    }
    (dy > 0.0 && top + client < scroll - 1.0) || (dy < 0.0 && top > 0.0)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Move {
    By(f64),
    Next,
    Previous,
    Start,
    End,
}

/// What a key does to the tape.
pub fn key_move(key: &str, shift: bool, sign: f64) -> Option<Move> {
    Some(match key {
        "ArrowRight" => Move::By(KEY_STEP * sign),
        "ArrowLeft" => Move::By(-KEY_STEP * sign),
        "ArrowDown" => Move::By(KEY_STEP),
        "ArrowUp" => Move::By(-KEY_STEP),
        "PageDown" => Move::Next,
        "PageUp" => Move::Previous,
        " " | "Spacebar" => {
            if shift {
                Move::Previous
            } else {
                Move::Next
            }
        }
        "Home" => Move::Start,
        "End" => Move::End,
        _ => return None,
    })
}

/// What a key does to the bar's slider.
pub fn slider_move(key: &str, sign: f64) -> Option<Move> {
    Some(match key {
        "ArrowRight" if sign > 0.0 => Move::Next,
        "ArrowRight" => Move::Previous,
        "ArrowLeft" if sign > 0.0 => Move::Previous,
        "ArrowLeft" => Move::Next,
        "ArrowUp" => Move::Next,
        "ArrowDown" => Move::Previous,
        "Home" => Move::Start,
        "End" => Move::End,
        _ => return None,
    })
}

pub fn key_target(mv: Move, pos: f64, stops: &[f64], max: f64, reach: f64, clean: Settle) -> f64 {
    match mv {
        Move::By(px) => clamp(pos + px, 0.0, max),
        Move::Next => next_stop(stops, pos, max, reach, clean),
        Move::Previous => previous_stop(stops, pos, reach, clean),
        Move::Start => 0.0,
        Move::End => max,
    }
}

/// How far the tape must move so a focused element is on screen with `margin` to spare.
pub fn reveal_by(start: f64, end: f64, viewport: f64, margin: f64) -> f64 {
    let m = margin.min(viewport / 4.0).max(0.0);
    if start >= m && end <= viewport - m {
        return 0.0;
    }
    if start < m || end - start > viewport - 2.0 * m { start - m } else { end - (viewport - m) }
}

/// Whether a scroll event at `scroll_left` was the engine's own.
pub fn engine_scrolled(scroll_left: f64, wrote: f64) -> bool {
    (scroll_left - wrote).abs() <= 1.5
}

// The bottom bar's track.

pub const CHAPTER_MIN: f64 = 32.0;
pub const STOP_MIN: f64 = 12.0;
pub const CELL_GAP: f64 = 3.0;

#[derive(Clone, Default)]
pub struct Cell {
    pub id: String,
    pub label: String,
    /// Where it begins and ends on the tape, as fractions of its travel.
    pub a: f64,
    pub b: f64,
    /// Where it begins along the track and how long it is, px.
    pub x: f64,
    pub w: f64,
}

/// One cell per rest stop.
pub fn cells_of_stops(stops: &[f64], max: f64) -> Vec<Cell> {
    if !(max > 0.0) {
        return Vec::new();
    }
    let mut sorted = stops.to_vec();
    sorted.sort_by(f64::total_cmp);
    let mut fs: Vec<f64> = Vec::new();
    for s in sorted {
        let f = clamp(s / max, 0.0, 1.0);
        if fs.last().is_none_or(|last| f - last > 0.5 / max) {
            fs.push(f);
        }
    }
    if fs.len() < 2 {
        return Vec::new();
    }
    (0..fs.len())
        .map(|i| Cell {
            id: i.to_string(),
            a: if i == 0 { 0.0 } else { (fs[i - 1] + fs[i]) / 2.0 },
            b: if i == fs.len() - 1 { 1.0 } else { (fs[i] + fs[i + 1]) / 2.0 },
            ..Cell::default()
        })
        .collect()
}

/// The cells laid along a track `width` px long, each at least `min` px.
pub fn layout_cells(cells: &[Cell], width: f64, min: f64) -> Vec<Cell> {
    let n = cells.len();
    if n == 0 || !(width > 0.0) {
        return Vec::new();
    }
    let avail = (width - CELL_GAP * (n - 1) as f64).max(1.0);
    let floor = min.min(avail / n as f64);
    let weight: Vec<f64> = cells.iter().map(|c| (c.b - c.a).max(1e-6)).collect();
    let mut fixed: Vec<Option<f64>> = vec![None; n];
    let share = |fixed: &[Option<f64>]| {
        let mut left = avail;
        let mut sum = 0.0;
        for (i, f) in fixed.iter().enumerate() {
            match f {
                Some(f) => left -= f,
                None => sum += weight[i],
            }
        }
        (left, sum)
    };
    for _ in 0..n {
        let (left, sum) = share(&fixed);
        let mut again = false;
        for i in 0..n {
            if fixed[i].is_none() && weight[i] / sum * left < floor {
                fixed[i] = Some(floor);
                again = true;
            }
        }
        if !again {
            break;
        }
    }
    let (left, sum) = share(&fixed);
    let mut x = 0.0;
    cells
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let w = fixed[i].unwrap_or_else(|| weight[i] / sum * left);
            let out = Cell { x, w, ..c.clone() };
            x += w + CELL_GAP;
            out
        })
        .collect()
}

pub fn x_of_fraction(laid: &[Cell], f: f64) -> f64 {
    let Some(mut hit) = laid.first() else { return 0.0 };
    for c in laid {
        if f >= c.a - 1e-9 {
            hit = c;
        }
    }
    let span = hit.b - hit.a;
    hit.x + if span > 0.0 { clamp((f - hit.a) / span, 0.0, 1.0) } else { 0.0 } * hit.w
}

pub fn cell_at_x(laid: &[Cell], x: f64) -> usize {
    laid.iter().rposition(|c| x >= c.x - CELL_GAP / 2.0).unwrap_or(0)
}

pub fn fraction_of_x(laid: &[Cell], x: f64) -> f64 {
    let Some(c) = laid.get(cell_at_x(laid, x)) else { return 0.0 };
    clamp(c.a + clamp((x - c.x) / c.w.max(1.0), 0.0, 1.0) * (c.b - c.a), 0.0, 1.0)
}

/// Three stops on or back from the stop nearest to `at`.
pub fn big_step(stops: &[f64], at: f64, dir: f64) -> f64 {
    if stops.is_empty() {
        return at;
    }
    let mut sorted = stops.to_vec();
    sorted.sort_by(f64::total_cmp);
    let mut i = 0;
    for (k, s) in sorted.iter().enumerate() {
        if (s - at).abs() < (sorted[i] - at).abs() {
            i = k;
        }
    }
    let to = (i as i64 + 3 * dir as i64).clamp(0, sorted.len() as i64 - 1);
    sorted[to as usize]
}

/// The first rest stop of a chapter that begins at `start`.
pub fn first_stop_of(stops: &[f64], start: f64, lead: f64) -> f64 {
    let from = start - lead - 2.0;
    let mut sorted = stops.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted.into_iter().find(|&s| s >= from).unwrap_or_else(|| nearest_stop(stops, start))
}

#[cfg(test)]
#[path = "tape_tests.rs"]
mod tests;
