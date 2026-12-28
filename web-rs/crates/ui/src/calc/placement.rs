//! Where a menu anchored to a trigger goes (`lib/anchored-placement.ts`). The panel is `position: fixed`, so the answer
//! is offsets from the viewport's edges: `offset` from the edge opposite `side`, `inset` from the edge `align` names.

#[derive(Clone, Copy)]
pub struct Rect {
    pub top: f64,
    pub bottom: f64,
    pub left: f64,
    pub right: f64,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Side {
    Top,
    #[default]
    Bottom,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Align {
    Start,
    #[default]
    End,
}

impl Side {
    pub fn name(self) -> &'static str {
        match self {
            Side::Top => "top",
            Side::Bottom => "bottom",
        }
    }
}

impl Align {
    pub fn name(self) -> &'static str {
        match self {
            Align::Start => "start",
            Align::End => "end",
        }
    }
}

#[derive(Clone, Copy)]
pub struct Input {
    pub anchor: Rect,
    /// The panel's height with no cap.
    pub panel_height: f64,
    /// The usable viewport: already inset by the edge margin and safe areas.
    pub bounds: Rect,
    pub width: f64,
    pub height: f64,
    /// Kept whenever it can hold the whole panel.
    pub side: Side,
    pub align: Align,
    pub gap: f64,
    /// When given, the inset is pulled in so the panel's far edge stays inside `bounds` too.
    pub panel_width: Option<f64>,
}

pub struct Placement {
    pub side: Side,
    pub offset: f64,
    pub inset: f64,
    /// The room the chosen side has; the rest scrolls.
    pub max_height: f64,
}

pub fn place(input: Input) -> Placement {
    let Input { anchor, panel_height, bounds, width, height, side, align, gap, panel_width } = input;
    let above = anchor.top - gap - bounds.top;
    let below = bounds.bottom - anchor.bottom - gap;
    let preferred = if side == Side::Top { above } else { below };
    // When the preferred side cannot hold it, the side with more room wins, not the other side as such.
    let side = if preferred >= panel_height {
        side
    } else if above > below {
        Side::Top
    } else {
        Side::Bottom
    };
    let (room, offset) = match side {
        Side::Top => (above, height - anchor.top + gap),
        Side::Bottom => (below, anchor.bottom + gap),
    };
    // The near edge first, then the far edge, never past the near bound.
    let (near, wanted, far) = match align {
        Align::End => (width - bounds.right, width - anchor.right, panel_width.map(|w| width - bounds.left - w)),
        Align::Start => (bounds.left, anchor.left, panel_width.map(|w| bounds.right - w)),
    };
    let inset = wanted.max(near).min(far.unwrap_or(f64::INFINITY)).max(near);
    Placement { side, offset, inset, max_height: panel_height.min(room).max(0.0) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The composer's (+) menu: ~420px tall, on a small button, opening upward by preference.
    const HEIGHT: f64 = 420.0;

    fn rect(top: f64, bottom: f64, left: f64, right: f64) -> Rect {
        Rect { top, bottom, left, right }
    }

    fn input(width: f64, height: f64, anchor: Rect) -> Input {
        Input {
            anchor,
            panel_height: HEIGHT,
            bounds: rect(12.0, height - 12.0, 12.0, width - 12.0),
            width,
            height,
            side: Side::Top,
            align: Align::End,
            gap: 4.0,
            panel_width: None,
        }
    }

    fn feed() -> Input {
        input(1280.0, 900.0, rect(300.0, 328.0, 600.0, 628.0))
    }

    #[test]
    fn keeps_the_preferred_side_when_it_can_hold_the_whole_panel() {
        let p = place(input(1280.0, 900.0, rect(820.0, 848.0, 600.0, 628.0)));
        assert_eq!((p.side, p.max_height, p.offset), (Side::Top, HEIGHT, 84.0));
    }

    #[test]
    fn flips_to_the_side_with_room() {
        let p = place(feed());
        assert_eq!((p.side, p.max_height, p.offset), (Side::Bottom, HEIGHT, 332.0));
    }

    #[test]
    fn stays_on_the_preferred_side_when_flipping_would_be_worse() {
        let p = place(input(390.0, 515.0, rect(400.0, 428.0, 330.0, 358.0)));
        assert_eq!((p.side, p.max_height), (Side::Top, 384.0));
    }

    #[test]
    fn caps_the_panel_to_the_room_the_side_has() {
        let p = place(Input { side: Side::Bottom, ..input(1280.0, 500.0, rect(80.0, 108.0, 600.0, 628.0)) });
        assert_eq!((p.side, p.max_height), (Side::Bottom, 376.0));
    }

    #[test]
    fn lines_up_with_the_edge_named_by_align() {
        assert_eq!(place(feed()).inset, 652.0);
        assert_eq!(place(Input { align: Align::Start, ..feed() }).inset, 600.0);
    }

    #[test]
    fn keeps_the_edge_margin() {
        assert_eq!(place(input(390.0, 900.0, rect(300.0, 328.0, 362.0, 390.0))).inset, 12.0);
    }

    #[test]
    fn pulls_a_wide_panel_back_inside_the_far_edge() {
        let end = input(390.0, 900.0, rect(300.0, 328.0, 190.0, 222.0));
        assert_eq!(place(Input { panel_width: Some(300.0), ..end }).inset, 78.0);
        let start = input(390.0, 900.0, rect(300.0, 328.0, 200.0, 232.0));
        assert_eq!(place(Input { panel_width: Some(300.0), align: Align::Start, ..start }).inset, 78.0);
    }

    #[test]
    fn keeps_the_near_edge_in_when_the_panel_is_wider_than_the_bounds() {
        let at = input(320.0, 900.0, rect(300.0, 328.0, 190.0, 222.0));
        assert_eq!(place(Input { panel_width: Some(400.0), ..at }).inset, 12.0);
    }

    #[test]
    fn an_off_screen_trigger_gives_no_negative_height() {
        assert!(place(input(1280.0, 900.0, rect(-200.0, -172.0, 600.0, 628.0))).max_height >= 0.0);
    }
}
