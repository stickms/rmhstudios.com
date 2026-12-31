//! What a device can draw, and a governor that gives up resolution for frame rate while the game runs. Textures,
//! particles and props stay as they were at the start: to change them would load a map's files again.

use source_formats::math::js;

use crate::settings::{Level, Switch, Video};
use crate::words;

words!(
    /// A phone or tablet; one with few cores, little memory or a GPU that saves power; any other.
    Tier { Desktop = "desktop", Laptop = "laptop", Mobile = "mobile" }
);

/// What the browser says of the device. None is what it keeps to itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Device {
    pub webgl2: bool,
    /// 0 when it is not known.
    pub max_texture_size: f64,
    /// In GB.
    pub memory: Option<f64>,
    pub cores: Option<f64>,
    /// Its first pointer is a finger, and nothing hovers.
    pub touch_first: bool,
    /// Its user agent is a phone's or a tablet's: [`is_mobile_agent`].
    pub mobile_agent: bool,
    /// Empty when it is not known.
    pub gpu: String,
    pub pixel_ratio: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub tier: Tier,
    /// Of the canvas's own size, to begin with. The governor stays above the second.
    pub resolution_scale: f64,
    pub min_resolution_scale: f64,
    pub pixel_ratio_cap: f64,
    /// The longest side of a texture.
    pub max_texture_size: f64,
    pub anisotropy: f64,
    /// Particle systems at once.
    pub particles: f64,
    /// Props farther off are not drawn. 0 leaves it to the map.
    pub prop_distance: f64,
    /// Portals that are seen in portals.
    pub portals: f64,
    /// Milliseconds for a frame.
    pub frame_ms: f64,
    pub antialias: bool,
}

const FAST: f64 = 1000.0 / 60.0;

const fn preset(tier: Tier) -> Plan {
    match tier {
        Tier::Desktop => Plan {
            tier,
            resolution_scale: 1.0,
            min_resolution_scale: 0.5,
            pixel_ratio_cap: 2.0,
            max_texture_size: 1024.0,
            anisotropy: 8.0,
            particles: 64.0,
            prop_distance: 0.0,
            portals: 2.0,
            frame_ms: FAST,
            antialias: true,
        },
        Tier::Laptop => Plan {
            tier,
            resolution_scale: 0.85,
            min_resolution_scale: 0.5,
            pixel_ratio_cap: 1.5,
            max_texture_size: 1024.0,
            anisotropy: 4.0,
            particles: 40.0,
            prop_distance: 4096.0,
            portals: 2.0,
            frame_ms: FAST,
            antialias: false,
        },
        Tier::Mobile => Plan {
            tier,
            resolution_scale: 0.7,
            min_resolution_scale: 0.4,
            pixel_ratio_cap: 1.5,
            max_texture_size: 512.0,
            anisotropy: 2.0,
            particles: 20.0,
            prop_distance: 2560.0,
            portals: 1.0,
            frame_ms: 1000.0 / 30.0,
            antialias: false,
        },
    }
}

fn has_any(text: &str, words: &[&str]) -> bool {
    let text = text.to_ascii_lowercase();
    words.iter().any(|word| text.contains(word))
}

pub fn is_mobile_agent(agent: &str) -> bool {
    has_any(agent, &["android", "iphone", "ipad", "ipod", "mobile", "silk", "kindle"])
}

impl Level {
    /// `Auto` is `otherwise`.
    fn tier(self, otherwise: Tier) -> Tier {
        match self {
            Self::Auto => otherwise,
            Self::Low => Tier::Mobile,
            Self::Medium => Tier::Laptop,
            Self::High => Tier::Desktop,
        }
    }
}

impl Device {
    pub fn tier(&self) -> Tier {
        if self.touch_first || self.mobile_agent {
            return Tier::Mobile;
        }
        let saves_power = [
            "intel(r) hd graphics",
            "intel(r) uhd graphics",
            "mali",
            "adreno",
            "powervr",
            "apple gpu",
            "swiftshader",
            "llvmpipe",
            "software",
        ];
        let few = |n: Option<f64>| n.is_some_and(|n| n <= 4.0);
        let small = self.max_texture_size > 0.0 && self.max_texture_size < 8192.0;
        if few(self.cores) || few(self.memory) || small || has_any(&self.gpu, &saves_power) {
            return Tier::Laptop;
        }
        Tier::Desktop
    }

    /// What to draw with: as good as `quality` says, but for what `video` sets by itself, and never more than the
    /// device holds.
    pub fn plan(&self, quality: Level, video: Option<&Video>) -> Plan {
        let tier = quality.tier(if quality == Level::Auto { self.tier() } else { Tier::Desktop });
        let mut plan = preset(tier);
        if let Some(video) = video {
            plan.max_texture_size = preset(video.texture_detail.tier(tier)).max_texture_size;
            plan.prop_distance = preset(video.model_detail.tier(tier)).prop_distance;
            plan.particles = preset(video.effects_detail.tier(tier)).particles;
            match video.antialias {
                Switch::Auto => {}
                switch => plan.antialias = switch == Switch::On,
            }
            if video.anisotropy > 0.0 {
                plan.anisotropy = video.anisotropy;
            }
            // One that is set by hand stays.
            if video.resolution_scale > 0.0 {
                (plan.resolution_scale, plan.min_resolution_scale) = (video.resolution_scale, video.resolution_scale);
            }
        }
        if self.max_texture_size > 0.0 {
            plan.max_texture_size = plan.max_texture_size.min(self.max_texture_size);
        }
        // Textures take most of a page's memory.
        if self.memory.is_some_and(|memory| memory <= 2.0) {
            plan.max_texture_size = plan.max_texture_size.min(512.0);
        }
        plan.pixel_ratio_cap = plan.pixel_ratio_cap.min(self.pixel_ratio.max(1.0));
        plan
    }
}

impl Plan {
    /// How many pixels the canvas has for one of CSS.
    pub fn pixel_ratio(&self, device: f64, scale: f64) -> f64 {
        let device = if device > 0.0 { device } else { 1.0 };
        (device.min(self.pixel_ratio_cap) * scale).max(0.25)
    }
}

/// How much a frame counts in the mean.
const WEIGHT: f64 = 0.08;
/// So much over the time a frame should take, for so long, is too slow.
const OVER: f64 = 1.3;
const DOWN_AFTER_MS: f64 = 1000.0;
const DOWN: f64 = 0.1;
const UNDER: f64 = 1.08;
const UP: f64 = 0.05;
/// The wait before more is tried. It doubles each time that did not last, so that the picture settles.
const WAIT_MS: f64 = 3000.0;
const LONGEST_WAIT_MS: f64 = 48_000.0;
/// A longer frame is another tab, or the browser cleaning up.
const HITCH_MS: f64 = 250.0;

#[derive(Clone, Debug)]
pub struct Governor {
    pub scale: f64,
    /// The mean time of a frame.
    pub mean: f64,
    plan: Plan,
    over_for: f64,
    under_for: f64,
    wait: f64,
    since_up: f64,
}

fn hundredths(n: f64) -> f64 {
    js::round(n * 100.0) / 100.0
}

impl Governor {
    pub fn new(plan: Plan) -> Self {
        Self {
            scale: plan.resolution_scale,
            mean: 0.0,
            plan,
            over_for: 0.0,
            under_for: 0.0,
            wait: WAIT_MS,
            since_up: f64::INFINITY,
        }
    }

    /// A frame took so long. True when the scale is another now.
    pub fn sample(&mut self, ms: f64) -> bool {
        if ms.is_nan() || ms <= 0.0 || ms > HITCH_MS {
            return false;
        }
        self.mean = if self.mean == 0.0 { ms } else { self.mean + (ms - self.mean) * WEIGHT };
        self.since_up += ms;
        let Plan { frame_ms, min_resolution_scale: least, resolution_scale: most, .. } = self.plan;
        if self.mean > frame_ms * OVER {
            self.over_for += ms;
            self.under_for = 0.0;
            if self.over_for < DOWN_AFTER_MS || self.scale <= least + 1e-9 {
                return false;
            }
            if self.since_up < self.wait * 2.0 {
                self.wait = (self.wait * 2.0).min(LONGEST_WAIT_MS);
            }
            self.scale = hundredths(self.scale - DOWN).max(least);
            self.over_for = 0.0;
            // The new scale is judged by its own frames.
            self.mean = frame_ms;
            return true;
        }
        self.over_for = 0.0;
        if self.mean > frame_ms * UNDER {
            self.under_for = 0.0;
            return false;
        }
        self.under_for += ms;
        if self.under_for < self.wait || self.scale >= most - 1e-9 {
            return false;
        }
        self.scale = hundredths(self.scale + UP).min(most);
        (self.under_for, self.since_up) = (0.0, 0.0);
        true
    }
}
