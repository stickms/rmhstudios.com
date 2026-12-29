//! The geometry of the small charts the server draws as SVG, and the words that go with them.

/// The points of a line across a box `width` by `height`, the highest value at its top. A flat series runs through the
/// middle.
pub fn line(values: &[i64], width: u32, height: u32) -> String {
    let low = values.iter().copied().min().unwrap_or(0);
    let high = values.iter().copied().max().unwrap_or(0);
    let last = values.len().saturating_sub(1).max(1) as i64;
    let span = (high - low).max(1);
    let (width, height) = (i64::from(width), i64::from(height));
    let points = values.iter().enumerate().map(|(n, value)| {
        let x = width * n as i64 / last;
        let y = if high == low { height / 2 } else { height - height * (value - low) / span };
        [x.to_string(), y.to_string()].join(",")
    });
    points.collect::<Vec<_>>().join(" ")
}

/// How tall a bar is, of `height`: nothing for nothing, and never less than 2 for something.
pub fn bar(value: u64, most: u64, height: u32) -> u64 {
    if value == 0 { 0 } else { (value * u64::from(height) / most.max(1)).max(2) }
}

/// The step, 0 to 4, of a cell of the hours grid (`heatLevel`, `lib/profile/activity.ts`).
pub fn level(count: u64, most: u64) -> u64 {
    if count == 0 || most == 0 { 0 } else { (count * 4).div_ceil(most).clamp(1, 4) }
}

/// A change with its sign, none on nothing (`signDisplay: 'exceptZero'`).
pub fn signed(value: i64) -> String {
    if value > 0 { ["+", &value.to_string()].concat() } else { value.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_fills_its_box_and_a_flat_one_runs_through_the_middle() {
        assert_eq!(line(&[1, 3, 2], 100, 40), "0,40 50,0 100,20");
        assert_eq!(line(&[5, 5], 100, 40), "0,20 100,20");
        assert_eq!(line(&[7], 100, 40), "0,20");
        assert_eq!(line(&[], 100, 40), "");
    }

    #[test]
    fn bars_and_steps_and_signs() {
        assert_eq!((bar(0, 9, 100), bar(1, 900, 100), bar(9, 9, 100)), (0, 2, 100));
        assert_eq!((level(0, 8), level(1, 8), level(3, 8), level(8, 8), level(1, 1)), (0, 1, 2, 4, 4));
        assert_eq!((signed(3), signed(0), signed(-2)), ("+3".into(), "0".into(), "-2".into()));
    }
}
