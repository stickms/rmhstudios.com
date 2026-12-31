//! The picture of a war-painted weapon, once its kit and the pictures the kit is made from are here.

use std::rc::Rc;

use gl::texture::{Format, Source};
use gl::{Id, Scene, Texture};
use tf2_loadout::warpaint::{self, KitScript, WarPaint, compose};

/// Pixels on a side.
const SIZE: usize = 512;

/// The paint a weapon has on.
#[derive(Default)]
pub struct Painted {
    shown: Option<(WarPaint, Id<Texture>)>,
}

impl Painted {
    /// The picture to draw the weapon with. That of another wear or seed of the same kit stays until the new one is
    /// made, so that the weapon follows a slider and does not go bare at each step.
    pub fn picture(&self, wanted: Option<&WarPaint>) -> Option<Id<Texture>> {
        let (paint, id) = self.shown.as_ref()?;
        (wanted?.script == paint.script).then_some(*id)
    }

    pub fn is(&self, wanted: &WarPaint) -> bool {
        self.shown.as_ref().is_some_and(|(paint, _)| paint == wanted)
    }

    /// Makes the picture. `pictures` are the kit's by path; one that is not to be had is left out.
    pub fn make(
        &mut self,
        scene: &mut Scene,
        wanted: &WarPaint,
        kit: &KitScript,
        pictures: &[(String, Rc<warpaint::Texture>)],
    ) {
        let Some(tree) = kit.tree(wanted.wear) else { return };
        let find = |path: &str| pictures.iter().find(|(had, _)| had == path).map(|(_, picture)| &**picture);
        let data = compose(tree, SIZE, wanted.seed, wanted.wear, &find);
        let (width, height) = (SIZE as u32, SIZE as u32);
        let source = Source::Pixels { width, height, format: Format::Rgba8, data };
        // Like the file's own pictures it begins at the top.
        let picture = Texture { flip: false, ..Texture::new(source).anisotropy(4.0) };
        self.forget(scene);
        self.shown = Some((wanted.clone(), scene.texture(picture)));
    }

    pub fn forget(&mut self, scene: &mut Scene) {
        if let Some((_, id)) = self.shown.take() {
            scene.drop_texture(id);
        }
    }
}
