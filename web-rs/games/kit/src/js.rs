//! Sums as script does them, where Rust's own differ.

/// `Math.round`: a half goes up, below zero too.
pub fn round(x: f64) -> i32 {
    (x + 0.5).floor() as i32
}

pub fn floor(x: f64) -> i32 {
    x.floor() as i32
}

pub fn ceil(x: f64) -> i32 {
    x.ceil() as i32
}

/// A number for a style or a drawing: three decimals at most, and none that say nothing. `{}` of an `f64` is exact, and
/// 20 KB of code.
pub fn short(x: f64) -> String {
    let thousandths = (x.abs() * 1000.0).round() as i64;
    let mut out = [if x < 0.0 && thousandths > 0 { "-" } else { "" }, &(thousandths / 1000).to_string()].concat();
    if thousandths % 1000 > 0 {
        let decimals = (1000 + thousandths % 1000).to_string();
        out.push('.');
        out.push_str(decimals[1..].trim_end_matches('0'));
    }
    out
}

/// Sorts a hand or a deck. The library's sort is made for a million things, and is 5 KB for each kind of thing.
pub fn sort_few<T, K: Ord>(items: &mut [T], key: impl Fn(&T) -> K) {
    for i in 1..items.len() {
        let mut at = i;
        while at > 0 && key(&items[at - 1]) > key(&items[at]) {
            items.swap(at - 1, at);
            at -= 1;
        }
    }
}

/// Sorts anything, and equals keep their order: `[T]::sort_by` at a tenth of its size, which counts where many kinds of
/// things are sorted. It is as quick for thousands.
pub fn sort_by<T>(items: &mut [T], mut order: impl FnMut(&T, &T) -> std::cmp::Ordering) {
    let mut from = in_order(items.len(), &mut |a, b| order(&items[a], &items[b]).is_gt());
    // Each goes to its place, and what was there to where that one came from.
    for start in 0..from.len() {
        let mut at = start;
        loop {
            let next = std::mem::replace(&mut from[at], at);
            if next == start {
                break;
            }
            items.swap(at, next);
            at = next;
        }
    }
}

/// Which of `count` things comes at each place. `after` says whether the first of two goes after the second.
fn in_order(count: usize, after: &mut dyn FnMut(usize, usize) -> bool) -> Vec<usize> {
    let mut all: Vec<usize> = (0..count).collect();
    let mut next = Vec::with_capacity(count);
    let mut run = 1;
    while run < count {
        for pair in all.chunks(run * 2) {
            let (mut a, mut b) = pair.split_at(run.min(pair.len()));
            while let ([first, rest_a @ ..], [second, rest_b @ ..]) = (a, b) {
                if after(*first, *second) {
                    next.push(*second);
                    b = rest_b;
                } else {
                    next.push(*first);
                    a = rest_a;
                }
            }
            next.extend_from_slice(a);
            next.extend_from_slice(b);
        }
        std::mem::swap(&mut all, &mut next);
        next.clear();
        run *= 2;
    }
    all
}

/// The seeded generator most of the site's games use (mulberry32). Its whole state is one number, which a save holds.
pub fn mulberry32(state: &mut i32) -> f64 {
    *state = state.wrapping_add(0x6d2b_79f5);
    let s = *state as u32;
    let mut t = (s ^ (s >> 15)).wrapping_mul(s | 1);
    t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
    f64::from(t ^ (t >> 14)) / 4_294_967_296.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halves_go_up() {
        assert_eq!([round(2.5), round(-2.5), round(2.4), round(-0.5)], [3, -2, 2, 0]);
    }

    #[test]
    fn a_short_number_says_what_counts() {
        let said = [1.0, 0.5, -2.25, 33.333_33, 0.0004, -0.0001, 1234.05].map(short);
        assert_eq!(said, ["1", "0.5", "-2.25", "33.333", "0", "0", "1234.05"]);
    }

    #[test]
    fn a_few_are_sorted_and_equals_keep_their_order() {
        let mut items = [(3, 'a'), (1, 'b'), (3, 'c'), (2, 'd'), (1, 'e')];
        sort_few(&mut items, |item| item.0);
        assert_eq!(items, [(1, 'b'), (1, 'e'), (2, 'd'), (3, 'a'), (3, 'c')]);
    }

    #[test]
    fn many_are_sorted_as_the_library_does() {
        let mut seed = 3;
        for count in (0..40).chain([255, 256, 257, 3000]) {
            let mut items: Vec<_> = (0..count).map(|i| ((mulberry32(&mut seed) * 9.0) as u32, i)).collect();
            let mut same = items.clone();
            sort_by(&mut items, |a, b| b.0.cmp(&a.0));
            same.sort_by_key(|one| std::cmp::Reverse(one.0));
            assert_eq!(items, same);
        }
    }

    /// The first draws of the TypeScript generator from seed 1.
    #[test]
    fn the_same_draws_as_script() {
        let mut state = 1;
        let draws = [(); 3].map(|()| mulberry32(&mut state));
        assert_eq!(draws, [0.6270739405881613, 0.002735721180215478, 0.5274470399599522]);
    }
}
