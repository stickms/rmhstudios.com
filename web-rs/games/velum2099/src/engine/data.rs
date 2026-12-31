//! The capture of driving data (`data/DataCollector.ts`, `data/Exporter.ts`, `segmentation/Segmenter.ts`): frames with
//! what the car was doing, a mask of what is in each, and the ZIP they leave in. The page grabs the pixels; all else is
//! here. The React page labels the pixels with OpenCV.js when it can fetch it; its rules use only OpenCV's saturation
//! and value, which are two lines, so nothing is fetched here.

use kit::json;

pub const FRAME_W: u32 = 320;
pub const FRAME_H: u32 = 180;
/// The mask's size beside the canvas's.
pub const MASK_SCALE: f64 = 0.25;

/// What the car was doing when a frame was taken.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Telemetry {
    pub steering: f64,
    pub throttle: f64,
    pub brake: f64,
    pub speed_kmh: f64,
    pub position: [f64; 3],
    pub heading: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Frame {
    /// Milliseconds since the drive began.
    pub timestamp: f64,
    pub car: Telemetry,
    /// A JPEG file.
    pub jpeg: Vec<u8>,
    /// A PNG file.
    pub mask: Option<Vec<u8>>,
}

#[derive(Clone, Debug)]
pub struct Collector {
    pub frames: Vec<Frame>,
    pub recording: bool,
    /// Every `interval`th frame, not only when asked.
    pub continuous: bool,
    pub interval: u32,
    count: u32,
    began: f64,
    asked: bool,
    /// The frame now on the canvas is one to keep.
    due: bool,
}

impl Default for Collector {
    fn default() -> Self {
        Self {
            frames: Vec::new(),
            recording: false,
            continuous: false,
            interval: 5,
            count: 0,
            began: 0.0,
            asked: false,
            due: false,
        }
    }
}

impl Collector {
    /// A drive begins: what was taken before is gone.
    pub fn start(&mut self, now: f64) {
        self.frames.clear();
        self.recording = true;
        self.began = now;
        self.count = 0;
        self.asked = false;
        self.due = false;
    }

    pub fn stop(&mut self) {
        self.recording = false;
        self.due = false;
    }

    /// The C key.
    pub fn ask(&mut self) {
        self.asked = self.recording;
    }

    /// Once a driven frame.
    pub fn tick(&mut self) {
        let asked = std::mem::take(&mut self.asked);
        if !self.recording || !(self.continuous || asked) {
            return;
        }
        self.count += 1;
        self.due |= if self.continuous { self.count.is_multiple_of(self.interval.max(1)) } else { asked };
    }

    /// Whether the picture just drawn is to be kept; asked once.
    pub fn take_due(&mut self) -> bool {
        std::mem::take(&mut self.due)
    }

    pub fn keep(&mut self, now: f64, car: Telemetry, jpeg: Vec<u8>, mask: Option<Vec<u8>>) {
        self.frames.push(Frame { timestamp: (now - self.began).round(), car, jpeg, mask });
    }

    /// `manifest.json`, spaced as `JSON.stringify(_, null, 2)` spaces it.
    pub fn manifest(&self) -> String {
        let number = |v: f64| json::write(&v).unwrap_or_else(|| "null".to_owned());
        let fixed = |v: f64, places: i32| {
            let by = 10f64.powi(places);
            number((v * by).round() / by)
        };
        let all: Vec<String> = self
            .frames
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let c = &f.car;
                let [x, y, z] = c.position.map(number);
                let mask = if f.mask.is_some() { format!("\"masks/mask_{i:05}.png\"") } else { "null".to_owned() };
                format!(
                    "  {{\n    \"frameIndex\": {i},\n    \"timestamp\": {},\n    \"steering_angle\": {},\n    \
                     \"throttle\": {},\n    \"brake\": {},\n    \"speed_kmh\": {},\n    \"position\": {{\n      \
                     \"x\": {x},\n      \"y\": {y},\n      \"z\": {z}\n    }},\n    \"rotation\": {{\n      \
                     \"x\": 0,\n      \"y\": {},\n      \"z\": 0\n    }},\n    \"frame_file\": \
                     \"frames/frame_{i:05}.jpg\",\n    \"mask_file\": {mask}\n  }}",
                    number(f.timestamp),
                    fixed(c.steering, 4),
                    fixed(c.throttle, 2),
                    fixed(c.brake, 2),
                    fixed(c.speed_kmh, 2),
                    number(c.heading),
                )
            })
            .collect();
        if all.is_empty() { "[]".to_owned() } else { format!("[\n{}\n]", all.join(",\n")) }
    }

    /// The archive; `when` is the time as `toISOString` says it. None when nothing was taken.
    pub fn export(&self, when: &str) -> Option<Vec<u8>> {
        if self.frames.is_empty() {
            return None;
        }
        let readme = format!(
            "神经驾驶 NEURODRIVE — 自动驾驶数据集\n==========================================\n\n\
             帧数: {}\n导出时间: {when}\n\n文件结构:\n  manifest.json — 每帧的数值数据（转向、速度、位置等）\n  \
             frames/       — 渲染帧 (JPEG)\n  masks/        — 语义分割掩码 (PNG)\n\n标签颜色:\n  \
             紫色 #804080 — 道路\n  灰色 #808080 — 建筑\n  蓝色 #4080c0 — 天空\n  黄色 #c0c000 — 霓虹灯/标志\n  \
             青色 #00c0c0 — 车辆\n",
            self.frames.len()
        );
        let mut files = vec![("manifest.json".to_owned(), self.manifest().into_bytes())];
        files.push(("README.txt".to_owned(), readme.into_bytes()));
        for (i, f) in self.frames.iter().enumerate() {
            files.push((format!("frames/frame_{i:05}.jpg"), f.jpeg.clone()));
            if let Some(mask) = &f.mask {
                files.push((format!("masks/mask_{i:05}.png"), mask.clone()));
            }
        }
        Some(zip(&files))
    }
}

/// Turns a picture (RGBA, `width` pixels wide) into its mask, in place.
pub fn label(pixels: &mut [u8], width: usize, height: usize) {
    for (i, p) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let [r, g, b] = [p[0], p[1], p[2]].map(u32::from);
        let value = r.max(g).max(b);
        // `cvtColor`'s own fixed-point division.
        let table = (f64::from(255 << 12) / f64::from(value.max(1))).round() as u32;
        let saturation = ((value - r.min(g).min(b)) * table + (1 << 11)) >> 12;
        let bright = f64::from(r + g + b) / 3.0;
        let upper = ((i / width.max(1)) as f64) < height as f64 * 0.4;
        let color: [u8; 3] = if saturation > 100 && value > 100 {
            [192, 192, 0]
        } else if bright < 25.0 && saturation < 40 {
            if upper {
                [64, 128, 192]
            } else if bright < 15.0 {
                [128, 64, 128]
            } else {
                [128, 128, 128]
            }
        } else if bright < 40.0 && saturation < 60 {
            [128, 64, 128]
        } else if bright < 80.0 && saturation < 80 {
            [128, 128, 128]
        } else if value < 50 && saturation < 30 {
            [0, 192, 192]
        } else {
            [0, 0, 0]
        };
        p[..3].copy_from_slice(&color);
        p[3] = 255;
    }
}

fn crc(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, slot) in table.iter_mut().enumerate() {
        *slot = (0..8).fold(i as u32, |c, _| if c & 1 == 1 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 });
    }
    !data.iter().fold(!0u32, |c, b| table[usize::from(c as u8 ^ b)] ^ (c >> 8))
}

/// A ZIP with its files stored as they are: the pictures are compressed already.
pub fn zip(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let (mut out, mut list) = (Vec::new(), Vec::new());
    let u16s = |to: &mut Vec<u8>, v: &[u16]| v.iter().for_each(|v| to.extend(v.to_le_bytes()));
    let u32s = |to: &mut Vec<u8>, v: &[u32]| v.iter().for_each(|v| to.extend(v.to_le_bytes()));
    for (name, data) in files {
        let at = out.len() as u32;
        let (sum, size, length) = (crc(data), data.len() as u32, name.len() as u16);
        u32s(&mut out, &[0x0403_4b50]);
        // Version, flags (names are UTF-8), stored, midnight of 1 January 1980.
        u16s(&mut out, &[20, 0x0800, 0, 0, 0x21]);
        u32s(&mut out, &[sum, size, size]);
        u16s(&mut out, &[length, 0]);
        out.extend(name.as_bytes());
        out.extend(data);
        u32s(&mut list, &[0x0201_4b50]);
        u16s(&mut list, &[20, 20, 0x0800, 0, 0, 0x21]);
        u32s(&mut list, &[sum, size, size]);
        u16s(&mut list, &[length, 0, 0, 0, 0]);
        u32s(&mut list, &[0, at]);
        list.extend(name.as_bytes());
    }
    let (at, size, count) = (out.len() as u32, list.len() as u32, files.len() as u16);
    out.extend(list);
    u32s(&mut out, &[0x0605_4b50]);
    u16s(&mut out, &[0, 0, count, count]);
    u32s(&mut out, &[size, at]);
    u16s(&mut out, &[0]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_is_taken_when_asked_or_every_so_many() {
        let mut c = Collector::default();
        c.start(1000.0);
        c.tick();
        assert!(!c.take_due());
        c.ask();
        c.tick();
        assert!(c.take_due() && !c.take_due());
        c.continuous = true;
        let due = (0..20).filter(|_| {
            c.tick();
            c.take_due()
        });
        assert_eq!(due.count(), 4);
        c.stop();
        c.ask();
        c.tick();
        assert!(!c.take_due());
    }

    #[test]
    fn the_archive_has_the_numbers_and_the_pictures() {
        let mut c = Collector::default();
        assert!(c.export("").is_none());
        c.start(0.0);
        let car = Telemetry { steering: -0.123_456, speed_kmh: 36.0, ..Telemetry::default() };
        c.keep(40.4, car, vec![1, 2, 3], Some(vec![4]));
        let manifest = c.manifest();
        assert!(manifest.contains("\"steering_angle\": -0.1235"), "{manifest}");
        assert!(manifest.contains("\"timestamp\": 40,") && manifest.contains("masks/mask_00000.png"));
        let zip = c.export("2099-01-01T00:00:00.000Z").unwrap();
        assert_eq!(zip[..4], [0x50, 0x4b, 3, 4]);
        // The end says four files.
        assert_eq!(zip[zip.len() - 12..zip.len() - 10], [4, 0]);
        assert_eq!(crc(b"123456789"), 0xcbf4_3926);
    }

    #[test]
    fn pixels_are_labelled_as_the_segmenter_does() {
        let mut p = [200, 20, 20, 255, 10, 10, 10, 255, 30, 30, 30, 255, 70, 60, 60, 255, 200, 200, 200, 255];
        label(&mut p, 1, 5);
        assert_eq!(
            p.as_chunks::<4>().0,
            [[192, 192, 0, 255], [64, 128, 192, 255], [128, 64, 128, 255], [128, 128, 128, 255], [0, 0, 0, 255]]
        );
    }
}
