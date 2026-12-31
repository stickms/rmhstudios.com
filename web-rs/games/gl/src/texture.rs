//! Pictures on surfaces, and what is drawn into to be one.

/// How numbers lie in [`Source::Pixels`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    R8,
    Rgba8,
    Rgba16F,
    Rgba32F,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Wrap {
    #[default]
    Clamp,
    Repeat,
    Mirror,
}

#[derive(Clone, Debug)]
pub enum Source {
    /// Nothing yet: it is given later. Read as white, or waited for ([`Material::waits`](crate::Material::waits)).
    Pending,
    /// Fetched and decoded by the renderer when it is first drawn, or at `Renderer::prepare`. White until then.
    Url(String),
    /// The bytes of a WebP, PNG or JPEG file, and its type (`image/webp`).
    Encoded(Vec<u8>, String),
    /// `DataTexture`. The first row is the bottom one.
    Pixels { width: u32, height: u32, format: Format, data: Vec<u8> },
    /// Several of one size over each other: a `sampler2DArray`.
    Layers { width: u32, height: u32, layers: u32, format: Format, data: Vec<u8> },
    /// Six square sides, +x -x +y -y +z -z: a `samplerCube`.
    Cube(Box<[Source; 6]>),
    #[cfg(target_arch = "wasm32")]
    Picture(Picture),
    /// What a view with `into` draws here, in light, with a depth of its own.
    Target { width: u32, height: u32 },
}

#[derive(Clone, Debug)]
pub struct Texture {
    pub source: Source,
    /// Its numbers are colours as a screen has them. False for normals, roughness, heights, and for data.
    pub srgb: bool,
    pub wrap: (Wrap, Wrap),
    /// `LinearFilter`; false for `NearestFilter`.
    pub smooth: bool,
    /// Smaller copies for afar.
    pub mips: bool,
    /// `flipY`: the file's first row is the top. False for glTF, whose `uv` begins there.
    pub flip: bool,
    pub anisotropy: f32,
    /// A file's picture with a longer side than this is made smaller before it is sent. 0: as it is. (`Url`, `Encoded`,
    /// and not the sides of a cube.)
    pub max_size: u32,
}

impl Texture {
    pub fn new(source: Source) -> Self {
        Self {
            source,
            srgb: true,
            wrap: Default::default(),
            smooth: true,
            mips: true,
            flip: true,
            anisotropy: 1.0,
            max_size: 0,
        }
    }

    /// `TextureLoader.load`, of a colour.
    pub fn url(url: impl Into<String>) -> Self {
        Self::new(Source::Url(url.into()))
    }

    /// Numbers for a shader: no colour, no smaller copies.
    pub fn data(width: u32, height: u32, format: Format, data: Vec<u8>) -> Self {
        let source = Source::Pixels { width, height, format, data };
        Self { srgb: false, mips: false, flip: false, ..Self::new(source) }
    }

    /// The same, of `f32`s, four to a pixel.
    pub fn floats(width: u32, height: u32, data: &[f32]) -> Self {
        Self::data(width, height, Format::Rgba32F, bytemuck::cast_slice(data).to_vec())
    }

    pub fn target(width: u32, height: u32) -> Self {
        Self { srgb: false, mips: false, flip: false, ..Self::new(Source::Target { width, height }) }
    }

    pub fn repeat(mut self) -> Self {
        self.wrap = (Wrap::Repeat, Wrap::Repeat);
        self
    }
    pub fn wrap(mut self, x: Wrap, y: Wrap) -> Self {
        self.wrap = (x, y);
        self
    }
    /// Not a colour: a normal map, a roughness map.
    pub fn plain(mut self) -> Self {
        self.srgb = false;
        self
    }
    pub fn sharp(mut self) -> Self {
        (self.smooth, self.mips) = (false, false);
        self
    }
    pub fn anisotropy(mut self, of: f32) -> Self {
        self.anisotropy = of;
        self
    }

    /// `CanvasTexture`: what `draw` puts on a flat canvas of that size, words included.
    #[cfg(target_arch = "wasm32")]
    pub fn drawn(width: u32, height: u32, draw: impl FnOnce(&web_sys::CanvasRenderingContext2d)) -> Self {
        let picture = Picture::new(width, height);
        if let Some(pen) = picture.pen() {
            draw(&pen);
        }
        Self::new(Source::Picture(picture))
    }
}

/// A flat canvas no one sees. Draw on it again and set it as the source again, and the texture is sent anew.
#[cfg(target_arch = "wasm32")]
#[derive(Clone, Debug)]
pub struct Picture(pub web_sys::HtmlCanvasElement);

#[cfg(target_arch = "wasm32")]
impl Picture {
    pub fn new(width: u32, height: u32) -> Self {
        use wasm_bindgen::JsCast;
        let document = web_sys::window().and_then(|window| window.document()).expect("a page");
        let canvas: web_sys::HtmlCanvasElement = document.create_element("canvas").expect("a canvas").unchecked_into();
        canvas.set_width(width);
        canvas.set_height(height);
        Self(canvas)
    }

    pub fn pen(&self) -> Option<web_sys::CanvasRenderingContext2d> {
        use wasm_bindgen::JsCast;
        self.0.get_context("2d").ok()??.dyn_into().ok()
    }
}
