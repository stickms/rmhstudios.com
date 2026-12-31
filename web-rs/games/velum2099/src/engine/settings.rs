//! The console's settings (`settings/GameSettings.ts`), under the key and names React reads and writes.

use kit::json::Raw;
use serde::{Deserialize, Serialize};

pub const KEY: &str = "neurodrive_settings";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub palette: i32,
    pub rain_intensity: f64,
    pub fov: i32,
    pub camera_distance: f64,
    pub camera_height: f64,
    pub bloom_strength: f64,
    pub bloom_threshold: f64,
    pub scanlines: bool,
    pub chromatic_aberration: f64,
    pub vehicle_emissive: f64,
    pub neon_underglow: String,
    pub max_speed: i32,
    pub drift_kick: f64,
    pub data_mode: String,
    pub data_capture_interval: i32,
    pub radio_volume: f64,
    pub palette_mode: String,
    pub palette_lock: bool,
    pub building_edges: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            palette: 0,
            rain_intensity: 1.0,
            fov: 70,
            camera_distance: 10.0,
            camera_height: 5.0,
            bloom_strength: 0.8,
            bloom_threshold: 0.85,
            scanlines: true,
            chromatic_aberration: 0.002,
            vehicle_emissive: 0.12,
            neon_underglow: "#00ffff".to_owned(),
            max_speed: 55,
            drift_kick: 0.35,
            data_mode: "manual".to_owned(),
            data_capture_interval: 5,
            radio_volume: 0.15,
            palette_mode: "all".to_owned(),
            palette_lock: false,
            building_edges: false,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stored {
    palette: Option<Raw>,
    rain_intensity: Option<Raw>,
    fov: Option<Raw>,
    camera_distance: Option<Raw>,
    camera_height: Option<Raw>,
    bloom_strength: Option<Raw>,
    bloom_threshold: Option<Raw>,
    scanlines: Option<Raw>,
    chromatic_aberration: Option<Raw>,
    vehicle_emissive: Option<Raw>,
    neon_underglow: Option<Raw>,
    max_speed: Option<Raw>,
    drift_kick: Option<Raw>,
    data_mode: Option<Raw>,
    data_capture_interval: Option<Raw>,
    radio_volume: Option<Raw>,
    palette_mode: Option<Raw>,
    palette_lock: Option<Raw>,
    building_edges: Option<Raw>,
}

fn take<T: serde::de::DeserializeOwned>(into: &mut T, from: Option<Raw>) {
    if let Some(value) = from.and_then(|raw| kit::json::read(&raw.0)) {
        *into = value;
    }
}

/// The value of one setting after a command, or what was wrong with it.
type Set = Result<String, String>;

impl Settings {
    pub fn load(text: Option<&str>) -> Self {
        let mut s = Self::default();
        let Some(f) = text.and_then(kit::json::read::<Stored>) else { return s };
        take(&mut s.palette, f.palette);
        take(&mut s.rain_intensity, f.rain_intensity);
        take(&mut s.fov, f.fov);
        take(&mut s.camera_distance, f.camera_distance);
        take(&mut s.camera_height, f.camera_height);
        take(&mut s.bloom_strength, f.bloom_strength);
        take(&mut s.bloom_threshold, f.bloom_threshold);
        take(&mut s.scanlines, f.scanlines);
        take(&mut s.chromatic_aberration, f.chromatic_aberration);
        take(&mut s.vehicle_emissive, f.vehicle_emissive);
        take(&mut s.neon_underglow, f.neon_underglow);
        take(&mut s.max_speed, f.max_speed);
        take(&mut s.drift_kick, f.drift_kick);
        take(&mut s.data_mode, f.data_mode);
        take(&mut s.data_capture_interval, f.data_capture_interval);
        take(&mut s.radio_volume, f.radio_volume);
        take(&mut s.palette_mode, f.palette_mode);
        take(&mut s.palette_lock, f.palette_lock);
        take(&mut s.building_edges, f.building_edges);
        // A stored number that no console would take is not used.
        s.palette = s.palette.clamp(0, 7);
        s
    }

    /// The value as the console shows it.
    pub fn show(&self, key: &str) -> String {
        let flag = |b: bool| b.to_string();
        match key {
            "palette" => self.palette.to_string(),
            "rainIntensity" => kit::js::short(self.rain_intensity),
            "fov" => self.fov.to_string(),
            "cameraDistance" => kit::js::short(self.camera_distance),
            "cameraHeight" => kit::js::short(self.camera_height),
            "bloomStrength" => kit::js::short(self.bloom_strength),
            "bloomThreshold" => kit::js::short(self.bloom_threshold),
            "scanlines" => flag(self.scanlines),
            "chromaticAberration" => kit::js::short(self.chromatic_aberration),
            "vehicleEmissive" => kit::js::short(self.vehicle_emissive),
            "neonUnderglow" => self.neon_underglow.clone(),
            "maxSpeed" => self.max_speed.to_string(),
            "driftKick" => kit::js::short(self.drift_kick),
            "dataMode" => self.data_mode.clone(),
            "dataCaptureInterval" => self.data_capture_interval.to_string(),
            "radioVolume" => kit::js::short(self.radio_volume),
            "paletteMode" => self.palette_mode.clone(),
            "paletteLock" => flag(self.palette_lock),
            "buildingEdges" => flag(self.building_edges),
            _ => String::new(),
        }
    }

    /// `set`: checked against the setting's range.
    pub fn set(&mut self, key: &str, value: &str) -> Set {
        let on = matches!(value, "true" | "1" | "on");
        let float = |least: f64, most: f64| -> Result<f64, String> {
            let n = number_at_the_start(value, false).ok_or_else(|| format!("无效数值: {value}"))?;
            if n < least || n > most {
                return Err(format!("超出范围: {} — {}", kit::js::short(least), kit::js::short(most)));
            }
            Ok(n)
        };
        let int = |least: i32, most: i32| -> Result<i32, String> {
            let n = number_at_the_start(value, true).ok_or_else(|| format!("无效数值: {value}"))?;
            if n < f64::from(least) || n > f64::from(most) {
                return Err(format!("超出范围: {least} — {most}"));
            }
            Ok(n as i32)
        };
        let word = |words: &[&str]| -> Result<String, String> {
            if words.contains(&value) {
                Ok(value.to_owned())
            } else {
                Err(format!("无效值: {value} — 可选: {}", words.join(", ")))
            }
        };
        match key {
            "palette" => self.palette = int(0, 7)?,
            "rainIntensity" => self.rain_intensity = float(0.0, 2.0)?,
            "fov" => self.fov = int(50, 110)?,
            "cameraDistance" => self.camera_distance = float(5.0, 20.0)?,
            "cameraHeight" => self.camera_height = float(2.0, 12.0)?,
            "bloomStrength" => self.bloom_strength = float(0.0, 2.0)?,
            "bloomThreshold" => self.bloom_threshold = float(0.0, 1.0)?,
            "scanlines" => self.scanlines = on,
            "chromaticAberration" => self.chromatic_aberration = float(0.0, 0.01)?,
            "vehicleEmissive" => self.vehicle_emissive = float(0.0, 0.5)?,
            "neonUnderglow" => {
                let hex = value.strip_prefix('#').filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()));
                if hex.is_none() {
                    return Err("无效颜色格式 — 需要 #RRGGBB".to_owned());
                }
                self.neon_underglow = value.to_owned();
            }
            "maxSpeed" => self.max_speed = int(20, 80)?,
            "driftKick" => self.drift_kick = float(0.1, 1.0)?,
            "dataMode" => self.data_mode = word(&["manual", "continuous"])?,
            "dataCaptureInterval" => self.data_capture_interval = int(1, 60)?,
            "radioVolume" => self.radio_volume = float(0.0, 1.0)?,
            "paletteMode" => self.palette_mode = word(&["all", "dark", "light"])?,
            "paletteLock" => self.palette_lock = on,
            "buildingEdges" => self.building_edges = on,
            _ => return Err(format!("未知设置项: {key}")),
        }
        Ok(self.show(key))
    }
}

/// `parseFloat` and `parseInt`: the number a text begins with. No exponent: nothing here is that large.
pub fn number_at_the_start(text: &str, whole: bool) -> Option<f64> {
    let text = text.trim_start();
    let mut end = usize::from(text.starts_with(['+', '-']));
    let mut dot = whole;
    for b in text[end..].bytes() {
        match b {
            b'0'..=b'9' => {}
            b'.' if !dot => dot = true,
            _ => break,
        }
        end += 1;
    }
    text[..end].parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_is_held_to_its_range() {
        let mut s = Settings::default();
        assert_eq!(s.set("fov", "90deg"), Ok("90".to_owned()));
        assert_eq!(s.set("fov", "5"), Err("超出范围: 50 — 110".to_owned()));
        assert_eq!(s.set("driftKick", ".5"), Ok("0.5".to_owned()));
        assert_eq!(s.set("palette", "x"), Err("无效数值: x".to_owned()));
        assert!(s.set("neonUnderglow", "#12zz56").is_err());
        assert!(s.set("scanlines", "off").is_ok() && !s.scanlines);
        let written = kit::json::write(&s).unwrap_or_default();
        assert_eq!(Settings::load(Some(&written)), s);
    }
}
