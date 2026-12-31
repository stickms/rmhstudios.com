//! `lib/globeset/share.ts` and `formatDuration`.

use super::Summary;

pub const DEFAULT_URL: &str = "https://rmhstudios.com/daily/globeset";

/// The legend under the grid: square, and how many cards it stands for.
pub const SIZE_LEGEND: [(&str, &str); 5] = [("🟩", "3"), ("🟦", "4"), ("🟪", "5"), ("🟧", "6"), ("🟥", "7+")];

/// `m:ss`, or `h:mm:ss` past an hour.
pub fn duration(seconds: f64) -> String {
    let s = seconds.max(0.0).floor() as u64;
    let pad = |n: u64| if n < 10 { ["0", &n.to_string()].concat() } else { n.to_string() };
    if s >= 3600 {
        [s.div_euclid(3600).to_string(), pad(s % 3600 / 60), pad(s % 60)].join(":")
    } else {
        [(s / 60).to_string(), pad(s % 60)].join(":")
    }
}

fn square(size: usize, by_solver: bool) -> &'static str {
    match (by_solver, size) {
        (true, _) => "⬛",
        (_, 3) => "🟩",
        (_, 4) => "🟦",
        (_, 5) => "🟪",
        (_, 6) => "🟧",
        _ => "🟥",
    }
}

/// One square for each GlobeSet, seven to a row. From `solver_from` on the solver took them.
pub fn grid(sizes: &[usize], solver_from: Option<usize>) -> String {
    let from = solver_from.unwrap_or(usize::MAX);
    let rows: Vec<String> = sizes
        .chunks(7)
        .enumerate()
        .map(|(row, chunk)| chunk.iter().enumerate().map(|(j, &size)| square(size, row * 7 + j >= from)).collect())
        .collect();
    rows.join("\n")
}

fn stats_line(parts: &[String]) -> String {
    parts.join(" · ")
}

pub fn text(summary: &Summary, streak: Option<u32>, solver_from: Option<usize>) -> String {
    let number = summary.puzzle_number.to_string();
    let headline = if summary.solver_used {
        ["🔮 RMH GlobeSet #", &number, " — 🏳️ solved out"].concat()
    } else {
        ["🔮 RMH GlobeSet #", &number, " — ⏱️ ", &duration(summary.time_seconds)].concat()
    };
    let mut stats = vec![["⚡ ", &summary.sizes.len().to_string(), " sets"].concat()];
    if !summary.solver_used {
        stats.push(["🎯 ", &summary.accuracy().to_string(), "%"].concat());
    }
    if summary.hints > 0 {
        stats.push(["💡 ", &summary.hints.to_string()].concat());
    }
    if let Some(streak) = streak.filter(|&s| s > 1) {
        stats.push(["🔥 ", &streak.to_string()].concat());
    }
    let blocks = [headline, grid(&summary.sizes, solver_from), stats_line(&stats), DEFAULT_URL.to_owned()];
    blocks.into_iter().filter(|block| !block.is_empty()).collect::<Vec<_>>().join("\n\n")
}
