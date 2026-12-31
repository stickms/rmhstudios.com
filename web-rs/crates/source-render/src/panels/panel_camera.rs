//! The camera and light TF2's menus put in front of a model (`CModelPanel::Paint`, `CBaseModelPanel`): it stands at
//! the origin looking along +X, and the model is placed before it.

use std::collections::HashMap;

/// `VIEW_NEARZ` and the panel's far plane, Source units.
pub const PANEL_NEAR: f64 = 3.0;
pub const PANEL_FAR: f64 = 1000.0;

#[derive(Clone, Copy, Debug)]
pub struct SpecLight {
    pub direction: [f64; 3],
    pub color: [f64; 3],
}

/// What a `.res` file says of a model panel (lib/tf2-hud/scene/types.ts `ModelSpec`).
#[derive(Clone, Debug, Default)]
pub struct ModelSpec {
    pub model: String,
    pub fov: f64,
    pub wide_fov: bool,
    pub origin: [f64; 3],
    pub angles: [f64; 3],
    pub skin: i32,
    pub spotlight: bool,
    /// The file's names for animations.
    pub sequences: HashMap<String, String>,
    pub light: Option<SpecLight>,
    /// The panel's own animation; "idle" without one.
    pub plays: Option<String>,
}

/// The vertical field of view (degrees) of a panel `aspect` (width over height) wide.
pub fn panel_vertical_fov(fov: f64, wide_fov: bool, aspect: f64) -> f64 {
    let half = ((fov * std::f64::consts::PI / 180.0) / 2.0).tan();
    // `CModelPanel` widens the angle with the panel, so what is left of it from top to bottom is a 4:3 view's;
    // `CBaseModelPanel` uses its angle across, whatever the shape.
    (2.0 * (half / if wide_fov { aspect } else { 4.0 / 3.0 }).atan()) * 180.0 / std::f64::consts::PI
}

/// Where the model stands: `CModelPanel` moves players a little on shapes other than 4:3.
pub fn panel_origin(spec: &ModelSpec, model: &str, aspect: f64) -> [f64; 3] {
    let [x, y, z] = spec.origin;
    let ratio = aspect / (4.0 / 3.0);
    let nudge = if spec.wide_fov || !model.contains("models/player/") {
        0.0
    } else if ratio > 1.05 {
        -60.0
    } else if ratio < 0.95 {
        15.0
    } else {
        0.0
    };
    [x + nudge, y, z]
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelLight {
    /// Every side of the ambient cube.
    pub ambient: f64,
    /// The way to the light, Source axes.
    pub to: [f64; 3],
    pub color: [f64; 3],
}

fn unit(x: f64, y: f64, z: f64) -> [f64; 3] {
    let n = source_formats::math::js::hypot(&[x, y, z]);
    let n = if n == 0.0 { 1.0 } else { n };
    [x / n, y / n, z / n]
}

/// The panel's light on a model `tall` units high standing at `at`.
pub fn panel_light(spec: &ModelSpec, at: [f64; 3], tall: f64) -> PanelLight {
    let white = [1.0; 3];
    if let Some(l) = spec.light {
        let [x, y, z] = l.direction;
        return PanelLight { ambient: 0.4, to: unit(-x, -y, -z), color: l.color };
    }
    // The spotlight hangs 200 over the camera and points three quarters up the model: from there it is one direction.
    if spec.spotlight {
        return PanelLight { ambient: 0.4, to: unit(-at[0], -at[1], 200.0 - at[2] - tall * 0.75), color: white };
    }
    PanelLight { ambient: 0.4, to: [0.0, 0.0, 1.0], color: if spec.wide_fov { white } else { [0.0; 3] } }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> ModelSpec {
        ModelSpec { model: "a.mdl".into(), fov: 40.0, origin: [200.0, 0.0, -40.0], ..Default::default() }
    }

    #[test]
    fn keeps_a_model_the_same_height_in_a_wide_panel() {
        let tall = |aspect, wide| panel_vertical_fov(40.0, wide, aspect);
        assert!((tall(2.0, false) - tall(1.0, false)).abs() < 1e-6);
        assert!((tall(4.0 / 3.0, true) - tall(4.0 / 3.0, false)).abs() < 1e-6);
        assert!((tall(1.0, true) - 40.0).abs() < 1e-6);
        assert!(tall(2.0, true) < tall(1.0, true));
    }

    #[test]
    fn moves_only_players_and_only_off_four_by_three() {
        let x = |model, aspect| panel_origin(&spec(), model, aspect)[0];
        let scout = "models/player/scout.mdl";
        assert_eq!([x(scout, 16.0 / 9.0), x(scout, 4.0 / 3.0), x(scout, 1.0)], [140.0, 200.0, 215.0]);
        assert_eq!(x("models/vgui/ui_team01.mdl", 16.0 / 9.0), 200.0);
    }

    #[test]
    fn lights_from_the_files_light_or_the_spotlight() {
        let mut s = spec();
        s.light = Some(SpecLight { direction: [0.0, 0.0, -1.0], color: [1.0, 0.5, 0.0] });
        let l = panel_light(&s, [0.0; 3], 80.0);
        assert_eq!((l.to, l.color), ([0.0, 0.0, 1.0], [1.0, 0.5, 0.0]));
        let s = ModelSpec { spotlight: true, ..spec() };
        let [x, _, z] = panel_light(&s, [200.0, 0.0, -40.0], 80.0).to;
        assert!(x < 0.0 && z > 0.0);
    }
}
