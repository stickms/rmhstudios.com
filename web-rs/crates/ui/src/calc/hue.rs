//! The OKLCH hue and chroma of a colour someone chose, for what is mixed from it (`sheets/ground.css`).

/// Of `#rgb` or `#rrggbb`. None for anything else.
pub fn of(hex: &str) -> Option<(f64, f64)> {
    let digits = hex.strip_prefix('#')?;
    let wide = match digits.len() {
        3 => digits.chars().flat_map(|c| [c, c]).collect(),
        6 => digits.to_owned(),
        _ => return None,
    };
    let value = u32::from_str_radix(&wide, 16).ok()?;
    let [r, g, b] = [16, 8, 0].map(|shift| {
        let v = f64::from((value >> shift) & 255) / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    });
    let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_994_5 * b).cbrt();
    let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
    let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
    let a = 1.977_998_495_1 * l - 2.428_592_205 * m + 0.450_593_709_9 * s;
    let b = 0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766 * s;
    Some((b.atan2(a).to_degrees().rem_euclid(360.0), a.hypot(b)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_keeps_its_hue() {
        let near = |hex, hue: f64, chroma: f64| {
            let (h, c) = of(hex).unwrap();
            assert!((h - hue).abs() < 0.5 && (c - chroma).abs() < 0.005, "{hex}: {h} {c}");
        };
        near("#ff0000", 29.2, 0.258);
        near("#0f0", 142.5, 0.295);
        near("#0000ff", 264.1, 0.313);
        assert!(of("#808080").unwrap().1 < 0.001);
        assert_eq!(of("red"), None);
        assert_eq!(of("#12345g"), None);
    }
}
