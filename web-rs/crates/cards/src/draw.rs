//! The one way to draw a picture (`lib/og/card.server.ts`): HTML in, PNG out, with Takumi and the site's own faces.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use std::result::Result;

use takumi::prelude::*;

/// The family names a card asks for, as `lib/og/fonts.server.ts` registers them.
pub mod family {
    pub const SANS: &str = "Geist";
    pub const MONO: &str = "Geist Mono";
    pub const DM_SANS: &str = "DM Sans";
    pub const IM_FELL: &str = "IM Fell English";
    pub const INTER: &str = "Inter";
    pub const SITE: &str = "PP Neue Montreal";
    pub const SITE_CYRILLIC: &str = "PP Neue Montreal Cyrillic";
    pub const SITE_MONO: &str = "DM Mono";
    pub const LITERATA: &str = "Literata";
    pub const PULP: &str = "VALVE Pulp";
    pub const ORACLE: &str = "VALVE Oracle";
    /// The scripts the cards' own faces lack. Every card gets them behind its own, so none draws as boxes.
    pub const OTHERS: &str = "Card Arabic, Card Devanagari, Card Japanese, Card Chinese, Card Korean";
}

/// The file under `fonts/og`, the family it is asked for by, and its weights and style.
type Face = (&'static str, &'static str, &'static [f32], bool);

const FACES: &[Face] = &[
    ("Geist-400.ttf", family::SANS, &[400.0], false),
    ("Geist-500.ttf", family::SANS, &[500.0], false),
    ("Geist-600.ttf", family::SANS, &[600.0], false),
    ("Geist-700.ttf", family::SANS, &[700.0], false),
    ("Geist-800.ttf", family::SANS, &[800.0], false),
    ("GeistMono-400.ttf", family::MONO, &[400.0], false),
    ("GeistMono-700.ttf", family::MONO, &[700.0], false),
    ("DMSans-400.ttf", family::DM_SANS, &[400.0], false),
    ("DMSans-500.ttf", family::DM_SANS, &[500.0], false),
    ("DMSans-600.ttf", family::DM_SANS, &[600.0], false),
    ("ImFellEnglish-400.ttf", family::IM_FELL, &[400.0], false),
    ("ImFellEnglish-400-italic.ttf", family::IM_FELL, &[400.0], true),
    ("Inter-400.ttf", family::INTER, &[400.0], false),
    ("Inter-600.ttf", family::INTER, &[600.0], false),
    // The site draws 500 and 600 from the one medium cut, and so does a card.
    ("NeueMontreal-400.woff2", family::SITE, &[400.0], false),
    ("NeueMontreal-500.woff2", family::SITE, &[500.0, 600.0], false),
    ("NeueMontrealCyrillic-400.woff2", family::SITE_CYRILLIC, &[400.0], false),
    ("NeueMontrealCyrillic-500.woff2", family::SITE_CYRILLIC, &[500.0, 600.0], false),
    ("DMMono-400.woff2", family::SITE_MONO, &[400.0], false),
    ("DMMono-500.woff2", family::SITE_MONO, &[500.0], false),
    ("Literata-400.ttf", family::LITERATA, &[400.0], false),
    ("Literata-600.ttf", family::LITERATA, &[600.0], false),
    ("KaTeXMath-Italic.ttf", "KaTeX_Math", &[400.0], true),
    ("ValvePulp-700.ttf", family::PULP, &[500.0, 800.0], false),
    ("ValveOracle-600.ttf", family::ORACLE, &[800.0], false),
    ("fallback/NotoNaskhArabic.woff2", "Card Arabic", &[], false),
    ("fallback/NotoSansDevanagari-500.woff2", "Card Devanagari", &[], false),
    ("fallback/NotoSansJP-500.woff2", "Card Japanese", &[], false),
    ("fallback/NotoSansSC-500.woff2", "Card Chinese", &[], false),
    ("fallback/NotoSansKR-500.woff2", "Card Korean", &[], false),
];

pub struct Painter {
    fonts: Fonts,
    stylesheet: Arc<StyleSheet>,
}

/// What one picture is drawn at.
#[derive(Clone, Copy)]
pub struct Size {
    pub width: u32,
    pub height: u32,
    /// Pixels drawn for each layout pixel: 2 draws a 480×240 card as 960×480.
    pub scale: u32,
}

impl Size {
    pub const fn new(width: u32, height: u32) -> Size {
        Size { width, height, scale: 1 }
    }
}

impl Painter {
    /// With the faces under `public/fonts/og`. A missing one is an error, said once.
    pub fn open(public: &Path) -> Result<Painter, String> {
        let root: PathBuf = public.join("fonts/og");
        let mut fonts = Fonts::default();
        for (file, name, weights, italic) in FACES {
            let path = root.join(file);
            let bytes = std::fs::read(&path).map_err(|why| format!("{}: {why}", path.display()))?;
            let style = if *italic { FontStyle::italic() } else { FontStyle::normal() };
            // No weights: the file's own range.
            let weights: Vec<Option<f32>> =
                if weights.is_empty() { vec![None] } else { weights.iter().copied().map(Some).collect() };
            for weight in weights {
                let told = FontOverride {
                    family_name: Some((*name).into()),
                    weight,
                    style: weight.map(|_| style),
                    ..FontOverride::default()
                };
                fonts
                    .register(FontResource::new(bytes.clone()).override_info(told))
                    .map_err(|why| format!("{}: {why}", path.display()))?;
            }
        }
        let stylesheet = StyleSheet::parse("* { box-sizing: border-box }").map_err(|why| why.to_string())?;
        Ok(Painter { fonts, stylesheet: Arc::new(stylesheet) })
    }

    /// Draws `html` as a PNG. `emoji` maps a grapheme to the picture drawn for it. It takes a while and a core, so call
    /// it where that is allowed (`Env::draw`).
    pub fn png(&self, html: &str, size: Size, emoji: &[(String, String)]) -> Result<Vec<u8>, String> {
        let node = takumi::from_html(html, FromHtmlOptions::default()).map_err(|why| why.to_string())?;
        let viewport = Viewport::new((size.width * size.scale, size.height * size.scale))
            .with_device_pixel_ratio(size.scale as f32);
        let emoji: GraphemeImages = emoji.iter().map(|(cluster, src)| (cluster.as_str(), src.as_str())).collect();
        let options = RenderOptions::builder()
            .viewport(viewport)
            .node(node)
            .fonts(&self.fonts)
            .stylesheet(self.stylesheet.clone())
            .grapheme_images(emoji)
            .build();
        let image = takumi::render(options).map_err(|why| why.to_string())?;
        let mut png = Vec::new();
        takumi::write_image(&image, &mut png, OutputFormat::Png).map_err(|why| why.to_string())?;
        Ok(png)
    }
}
