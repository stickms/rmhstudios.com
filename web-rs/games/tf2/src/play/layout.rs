//! Where each panel is (`hud-layout.ts`): the default TF2 HUD's numbers on a screen of 480 lines.

use kit::js::short;

use super::Look;

/// A number from the start, from the far end (`r`), from the middle (`c`), or what is left (`f`).
#[derive(Clone, Copy)]
enum Dim {
    At(f64),
    End(f64),
    Mid(f64),
    Fill(f64),
}
use Dim::{At, End, Fill, Mid};

/// VGUI's whole pixels, cut toward zero.
fn scaled(value: f64, scale: f64) -> f64 {
    let sign = if value == 0.0 { 0.0 } else { value.signum() };
    (value * scale + sign * 1e-9).trunc()
}

impl Dim {
    fn axis(self, parent: f64, u: f64) -> f64 {
        match self {
            At(v) | Fill(v) => scaled(v, u),
            End(v) => parent - scaled(v, u),
            Mid(v) => (parent / 2.0).trunc() + scaled(v, u),
        }
    }
    fn size(self, parent: f64, u: f64) -> f64 {
        match self {
            At(v) | End(v) | Mid(v) => scaled(v, u).max(0.0),
            Fill(v) => (parent - scaled(v, u)).max(0.0),
        }
    }
}

/// The panels of one screen.
pub struct Panels {
    w: f64,
    h: f64,
    u: f64,
    touch: bool,
    buttons: f64,
    safe: [f64; 4],
}

impl Panels {
    pub fn new(w: f64, h: f64, look: Look) -> Self {
        let [top, right, bottom, left] = look.safe;
        let (w, h) = ((w - left - right).max(1.0), (h - top - bottom).max(1.0));
        let u = (h / 480.0).min(w / 440.0).max(0.5);
        Self { w, h, u, touch: look.touch, buttons: look.settings.touch.button_scale, safe: look.safe }
    }

    /// The CSS of a panel by its name in `hudlayout.res`.
    pub fn style(&self, name: &str) -> String {
        let ([x, y, wide, tall], z) = self.place(name);
        let (width, height) = (wide.size(self.w, self.u), tall.size(self.h, self.u));
        let left = x.axis(self.w, self.u) + self.safe[3];
        let top = y.axis(self.h, self.u) + self.safe[0];
        let [left, top, width, height] = [left, top, width, height].map(short);
        let z = z.to_string();
        ["left:", &left, "px;top:", &top, "px;width:", &width, "px;height:", &height, "px;z-index:", &z].concat()
    }

    fn place(&self, name: &str) -> ([Dim; 4], i32) {
        let (mut p, z) = match name {
            "HudPlayerClass" => ([At(0.0), End(120.0), At(130.0), At(120.0)], 1),
            "HudPlayerHealth" => ([At(0.0), End(120.0), At(250.0), At(120.0)], 2),
            "HudWeaponAmmo" => ([End(95.0), End(55.0), At(94.0), At(45.0)], 0),
            "HudMedicCharge" => ([End(138.0), End(69.0), At(200.0), At(100.0)], 0),
            "HudItemEffectMeter" => ([End(162.0), End(52.0), At(100.0), At(50.0)], 0),
            "HudDemomanCharge" => ([End(80.0), End(21.0), At(60.0), At(8.0)], 1),
            "HudObjectiveStatus" | "BuildingStatus_Engineer" | "FreezePanel" => {
                ([At(0.0), At(0.0), Fill(0.0), Fill(0.0)], 0)
            }
            "HudKothTimeStatus" => ([Mid(-100.0), At(0.0), At(200.0), At(160.0)], 0),
            "HudDeathNotice" => ([End(640.0), At(18.0), At(628.0), At(468.0)], 0),
            "DisguiseStatus" => ([At(10.0), End(70.0), At(500.0), At(200.0)], 0),
            "WinPanel" => ([Mid(-150.0), At(215.0), At(300.0), At(300.0)], 4),
            "HudTeamGoal" => ([Mid(-160.0), At(65.0), At(320.0), At(100.0)], 0),
            // `CMainTargetID`
            _ => ([Mid(-126.0), At(285.0), At(252.0), At(35.0)], 0),
        };
        if self.touch {
            self.clear_thumbs(name, &mut p);
        }
        (p, z)
    }

    /// With the touch controls on, what the thumbs would cover moves (`touchOverrides`).
    fn clear_thumbs(&self, name: &str, p: &mut [Dim; 4]) {
        let [x, y, wide, tall] = p;
        let upright = self.h > self.w;
        let top = (60.0 / self.u).ceil();
        let right = (300.0 * self.buttons / self.u).ceil();
        let centre = ((self.w / self.u - right) / 2.0).round();
        match name {
            "HudWeaponAmmo" => (*x, *y) = (End(95.0), At(80.0)),
            "HudDeathNotice" if upright => (*x, *y, *wide) = (At(0.0), At(70.0), Fill(110.0)),
            "HudDeathNotice" => (*y, *wide) = (At(70.0), At(530.0)),
            "HudMedicCharge" => (*x, *y) = (End(138.0), At(118.0)),
            "HudItemEffectMeter" => (*x, *y) = (End(104.0), At(128.0)),
            "HudDemomanCharge" => (*x, *y) = (End(80.0), At(114.0)),
            "HudObjectiveStatus" if upright => *tall = Fill((240.0 * self.buttons / self.u).ceil() + 10.0),
            "HudObjectiveStatus" => (*x, *y, *wide, *tall) = (At(0.0), At(top), Fill(right), Fill(top + 120.0)),
            "HudKothTimeStatus" if !upright => (*x, *y) = (At(centre - 100.0), At(top)),
            "HudTeamGoal" if !upright => (*x, *y) = (At(centre - 160.0), At(top + 10.0)),
            _ => {}
        }
    }
}
