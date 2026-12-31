//! Map and model textures by content-addressed file (`tex/<sha>.webp`), shared by every map and model that names them
//! and counted (render/texture-cache.ts and model-textures.ts). The renderer fetches, decodes and uploads them.

use crate::particles::CardPicture;
use gl::texture::{Format, Source, Wrap};
use gl::{Id, Scene, Texture};
use source_formats::fs::AssetSource;
use std::collections::{HashMap, HashSet};

pub struct TextureCache {
    /// The address of the game's asset folder, ending in a slash.
    base: String,
    entries: HashMap<String, (Id<Texture>, usize)>,
    /// With no address: the files made since the last [`TextureCache::take_wanted`].
    wanted: Vec<String>,
    cards: HashMap<CardPicture, Id<Texture>>,
    /// Files of `cards` on their way.
    waiting: HashSet<String>,
    /// The longest side of a texture (0: any) and the anisotropy.
    limits: (u32, f32),
}

impl TextureCache {
    pub fn new(base: impl Into<String>) -> Self {
        TextureCache {
            base: base.into(),
            entries: HashMap::new(),
            wanted: Vec::new(),
            cards: HashMap::new(),
            waiting: HashSet::new(),
            limits: (0, 8.0),
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The files to hand to [`TextureCache::give`]; always empty for a cache with an address.
    pub fn take_wanted(&mut self) -> Vec<String> {
        std::mem::take(&mut self.wanted)
    }

    /// The bytes of a wanted file. Without them, or for a file nobody holds, the texture stays white.
    pub fn give(&mut self, scene: &mut Scene, file: &str, bytes: Option<&[u8]>) {
        if let (Some((id, _)), Some(bytes)) = (self.entries.get(file), bytes) {
            scene[*id].source = Source::Encoded(bytes.to_vec(), mime(file).into());
        }
        for (name, id) in self.cards.iter().filter(|(name, _)| name.file == file) {
            if let Some(bytes) = bytes {
                scene[*id].source = Source::Encoded(bytes.to_vec(), mime(&name.file).into());
            }
        }
        self.waiting.remove(file);
    }

    /// Holds every texture of the cache, made and to come, to a largest side (0: any) and an anisotropy.
    pub fn limit(&mut self, scene: &mut Scene, max_size: u32, anisotropy: f32) {
        if self.limits == (max_size, anisotropy) {
            return;
        }
        self.limits = (max_size, anisotropy);
        for &id in self.entries.values().map(|(id, _)| id).chain(self.cards.values()) {
            (scene[id].max_size, scene[id].anisotropy) = self.limits;
        }
    }

    /// A texture that is its holder's own (a picture inside a model file), held to the same limits.
    pub fn own(&self, scene: &mut Scene, mut texture: Texture) -> Id<Texture> {
        (texture.max_size, texture.anisotropy) = self.limits;
        scene.texture(texture)
    }

    /// Takes a reference to a file's texture, making it on first use: from the bytes `assets` has, else by address.
    pub fn acquire(&mut self, scene: &mut Scene, assets: Option<&dyn AssetSource>, file: &str) -> Id<Texture> {
        if let Some((id, refs)) = self.entries.get_mut(file) {
            *refs += 1;
            return *id;
        }
        let source = match assets.and_then(|a| a.read(file)) {
            Some(bytes) => Source::Encoded(bytes.to_vec(), mime(file).into()),
            None if self.base.is_empty() => {
                self.wanted.push(file.to_owned());
                Source::Pixels { width: 1, height: 1, format: Format::Rgba8, data: vec![255; 4] }
            }
            None => Source::Url(format!("{}{file}", self.base)),
        };
        // Texture coordinates keep Source's orientation (v down), as glTF's do: no flip.
        let mut texture = Texture::new(source).repeat();
        texture.flip = false;
        let id = self.own(scene, texture);
        self.entries.insert(file.to_owned(), (id, 1));
        id
    }

    /// A picture of a particle's material, kept as long as the cache. None until it is here; one that is not to be had
    /// is white.
    pub fn card(&mut self, scene: &mut Scene, files: &dyn AssetSource, of: &CardPicture) -> Option<Id<Texture>> {
        let id = match self.cards.get(of) {
            Some(id) => *id,
            None => {
                let source = match files.read(&of.file) {
                    Some(bytes) => Source::Encoded(bytes.to_vec(), mime(&of.file).into()),
                    None if self.base.is_empty() => {
                        if self.waiting.insert(of.file.clone()) {
                            self.wanted.push(of.file.clone());
                        }
                        Source::Pixels { width: 1, height: 1, format: Format::Rgba8, data: vec![255; 4] }
                    }
                    None => Source::Url([&self.base, of.file.as_str()].concat()),
                };
                let mut texture = Texture::new(source);
                let wrap = |repeats| if repeats { Wrap::Repeat } else { Wrap::Clamp };
                texture.wrap = (wrap(of.repeats[0]), wrap(of.repeats[1]));
                (texture.flip, texture.srgb, texture.smooth, texture.mips) = (false, !of.data, !of.nearest, of.mips);
                let id = self.own(scene, texture);
                self.cards.insert(of.clone(), id);
                id
            }
        };
        (!self.waiting.contains(&of.file)).then_some(id)
    }

    /// Drops a reference; the texture goes with the last one.
    pub fn release(&mut self, scene: &mut Scene, file: &str) {
        let Some((id, refs)) = self.entries.get_mut(file) else { return };
        *refs -= 1;
        if *refs == 0 {
            scene.drop_texture(*id);
            self.entries.remove(file);
        }
    }

    pub fn dispose(&mut self, scene: &mut Scene) {
        for (_, (id, _)) in self.entries.drain() {
            scene.drop_texture(id);
        }
    }
}

fn mime(file: &str) -> &'static str {
    if file.ends_with(".png") { "image/png" } else { "image/webp" }
}

/// The size a `width` × `height` picture is drawn at so that neither side exceeds `max`.
pub fn fit_within(width: u32, height: u32, max: u32) -> (u32, u32) {
    if width <= max && height <= max {
        return (width, height);
    }
    let k = f64::from(max) / f64::from(width.max(height));
    let side = |v: u32| (source_formats::math::js::round(f64::from(v) * k) as u32).max(1);
    (side(width), side(height))
}
