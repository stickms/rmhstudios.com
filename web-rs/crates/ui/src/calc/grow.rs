//! The shape of a round trigger growing into its panel (`components/ui/grow-panel.ts`); `browser::grow_panel` plays it.

/// A critically damped spring from 0 to 1: from rest, away fast, no bounce.
pub fn settle(t: f64, stiffness: f64) -> f64 {
    let at = |x: f64| 1.0 - (1.0 + stiffness * x) * (-stiffness * x).exp();
    at(t.clamp(0.0, 1.0)) / at(1.0)
}

/// How far the shape has grown, 0 (the circle) to 1 (the panel), each way.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Grown {
    pub w: f64,
    pub h: f64,
}

/// Where the shape is, `t` of the way from one size to another: out before down, and up before in.
pub fn grown_at(from: Grown, to: Grown, t: f64) -> Grown {
    let opening = to.w > from.w;
    let w = if opening { settle(t, 14.0) } else { settle((t - 0.2) / 0.8, 9.0) };
    let h = settle(t, if opening { 7.5 } else { 11.0 });
    Grown { w: from.w + (to.w - from.w) * w, h: from.h + (to.h - from.h) * h }
}

#[derive(Clone, Copy)]
pub struct Shape {
    /// The trigger's diameter, px.
    pub d: f64,
    /// The panel's own corner, px.
    pub radius: f64,
    /// Whether the trigger stands in the panel's top left corner (else top right).
    pub left: bool,
    /// How far the panel stands out past the trigger at that corner, px.
    pub pad: f64,
}

/// `value` with `places` decimals, without the float formatting that would be some 12 KB of the browser's download.
pub fn fixed(value: f64, places: u32) -> String {
    let scale = 10_i64.pow(places);
    let scaled = (value * scale as f64).round() as i64;
    let sign = if scaled < 0 { "-" } else { "" };
    let (whole, part) = (scaled.unsigned_abs() / scale as u64, scaled.unsigned_abs() % scale as u64);
    let part = (part + scale as u64).to_string();
    [sign, &whole.to_string(), ".", &part[1..]].concat()
}

/// The outline at a size, as `inset` and the corner: what is still missing at each edge of the panel.
pub fn outline(Grown { w, h }: Grown, Shape { d, radius, left, pad }: Shape) -> (String, String) {
    let far = |grown: f64| {
        let (percent, px) = (fixed((1.0 - grown) * 100.0, 3), fixed((1.0 - grown) * (d + pad), 3));
        ["calc(", &percent, "% - ", &px, "px)"].concat()
    };
    let near = [&fixed((1.0 - w) * pad, 3), "px"].concat();
    let sides = if left { [&near, &far(w), &far(h), &near] } else { [&near, &near, &far(h), &far(w)] };
    (sides.map(String::as_str).join(" "), [&fixed(d / 2.0 + (radius - d / 2.0) * h, 2), "px"].concat())
}

#[cfg(test)]
mod tests {
    use super::*;

    const CIRCLE: Grown = Grown { w: 0.0, h: 0.0 };
    const PANEL: Grown = Grown { w: 1.0, h: 1.0 };
    const AT: Shape = Shape { d: 44.0, radius: 20.0, left: false, pad: 8.0 };

    #[test]
    fn is_the_triggers_circle_when_closed_and_the_panel_when_open() {
        let closed = "8.000px 8.000px calc(100.000% - 52.000px) calc(100.000% - 52.000px)";
        assert_eq!(outline(CIRCLE, AT), (closed.into(), "22.00px".into()));
        let open = "0.000px 0.000px calc(0.000% - 0.000px) calc(0.000% - 0.000px)";
        assert_eq!(outline(PANEL, AT), (open.into(), "20.00px".into()));
    }

    #[test]
    fn grows_away_from_the_corner_the_trigger_stands_in() {
        let left = outline(CIRCLE, Shape { left: true, ..AT }).0;
        assert_eq!(left, "8.000px calc(100.000% - 52.000px) calc(100.000% - 52.000px) 8.000px");
    }

    #[test]
    fn only_grows_on_the_way_open_width_ahead_and_lands_without_a_bounce() {
        let mut last = CIRCLE;
        for step in 1..20 {
            let now = grown_at(CIRCLE, PANEL, f64::from(step) * 0.05);
            assert!(now.w > last.w && now.h > last.h && now.w > now.h && now.w <= 1.0);
            last = now;
        }
        assert_eq!((settle(0.0, 10.0), settle(1.0, 10.0)), (0.0, 1.0));
    }

    #[test]
    fn turns_round_from_the_size_it_is() {
        let half = grown_at(CIRCLE, PANEL, 0.2);
        assert_eq!(grown_at(half, CIRCLE, 0.0), half);
    }

    #[test]
    fn rolls_up_before_it_draws_in() {
        assert_eq!(grown_at(PANEL, CIRCLE, 0.2).w, 1.0);
        assert!(grown_at(PANEL, CIRCLE, 0.2).h < 0.5);
        assert_eq!(grown_at(PANEL, CIRCLE, 1.0), CIRCLE);
    }
}
