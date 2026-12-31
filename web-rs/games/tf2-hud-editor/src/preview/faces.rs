//! The faces that a HUD brings in files of its own.

use std::rc::Rc;

use tf2_hud::assets::fonts::FontFile;
use tf2_hud::project::{Overlay, Sha1};
use tf2_hud::scheme::Scheme;

use super::textures::{Stamp, look};
use crate::core::Core;

/// One that the browser has loaded.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))] // Only a browser reads it.
pub struct Loaded {
    pub name: String,
    pub family: String,
    pub path: String,
    pub bytes: Rc<[u8]>,
    pub sha1: Sha1,
}

/// All that has to be another before a face can be.
type Seen = (Rc<Scheme>, Overlay, (u32, u32));

#[derive(Default)]
pub struct Faces {
    seen: Option<Seen>,
    files: Vec<(String, Stamp)>,
}

fn is_font(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(_, end)| end.eq_ignore_ascii_case("ttf") || end.eq_ignore_ascii_case("otf"))
}

impl Faces {
    /// Loads those that are new. True when some are gone, and others are seen in their place.
    pub fn follow(&mut self, core: &mut Core) -> bool {
        let (overlay, turns) = (&core.project.overlay, core.assets_turn());
        let same = |(scheme, had, of): &Seen| Rc::ptr_eq(scheme, core.scheme()) && had.is(overlay) && *of == turns;
        if self.seen.as_ref().is_some_and(same) {
            return false;
        }
        let same_names =
            self.seen.as_ref().is_some_and(|(scheme, ..)| scheme.custom_font_files == core.scheme().custom_font_files);
        self.seen = Some((core.scheme().clone(), overlay.clone(), turns));

        // Those of the game that nobody read are left: its own faces come with the page.
        let base = core.index().into_iter().flat_map(|index| index.in_order()).map(|path| &**path);
        let all = overlay.iter().map(|(path, _)| &**path).chain(base).chain(core.assets.keys().map(String::as_str));
        let mut files: Vec<(String, Stamp)> = Vec::new();
        for path in all.filter(|path| is_font(path)) {
            let stamp = look(core, path).1;
            if !matches!(stamp, Stamp::Absent | Stamp::Unread) && !files.iter().any(|(had, _)| had == path) {
                files.push((path.to_owned(), stamp));
            }
        }
        if same_names && files == self.files {
            return false;
        }
        let read: Vec<(&str, Rc<[u8]>, Sha1)> = files
            .iter()
            .filter_map(|(path, stamp)| {
                let bytes = core.bytes(path)?;
                let sha1 = if let Stamp::Own(sha1) = stamp { *sha1 } else { Sha1::of(&bytes) };
                Some((path.as_str(), bytes, sha1))
            })
            .collect();
        let given: Vec<_> = read.iter().map(|(path, bytes, sha1)| FontFile { path, bytes, sha1: *sha1 }).collect();
        let scheme = core.scheme().clone();
        let (wanted, gone) = core.fonts.sync(&given, &scheme);
        for load in wanted {
            let Some((path, bytes, sha1)) = read.get(load.file) else { continue };
            let family = core.fonts.new_family(&load.name);
            let (path, bytes, sha1) = ((*path).to_owned(), bytes.clone(), *sha1);
            start(Loaded { name: load.name, family, path, bytes, sha1 });
        }
        #[cfg(target_arch = "wasm32")]
        if gone {
            super::web::keep_faces(|name| core.fonts.status(name, |_| false) == tf2_hud::assets::fonts::Status::Custom);
        }
        self.files = files;
        gone
    }

    /// The browser has loaded some.
    pub fn came(&mut self, core: &mut Core) {
        #[cfg(not(target_arch = "wasm32"))]
        let _ = core;
        #[cfg(target_arch = "wasm32")]
        for Loaded { name, family, path, bytes, sha1 } in super::web::loaded() {
            core.fonts.put(&name, family, &FontFile { path: &path, bytes: &bytes, sha1 });
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn start(face: Loaded) {
    super::web::face(face);
}
/// A test has no letters to draw.
#[cfg(not(target_arch = "wasm32"))]
fn start(_face: Loaded) {}
