//! The pictures a scene names, each kept until one of the files it was made from is another.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use kit::Cx;
use tf2_hud::assets::{self, File, Found};
use tf2_hud::project::{Overlay, Sha1};
use tf2_hud::scene::Scene;
use tf2_hud::scene::paint::Got;

use super::Image;
use crate::Msg as All;
use crate::core::Core;

/// How long after a file could not be fetched it is asked for again.
const AGAIN: f64 = 5000.0;

pub enum Msg {
    /// There were more pictures to make than one go has time for.
    More,
    /// Files that did not come are asked for once more.
    Again,
}

/// Which content a file had.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Stamp {
    Absent,
    /// It is on its way, or may still come.
    Unread,
    Own(Sha1),
    /// Of the game's files: where it lies. The second number is another when those the author gave are others.
    Game(usize, u32),
}

/// A file as the project has it, the author's own before the game's.
pub(super) fn look<'a>(core: &'a Core, path: &str) -> (File<'a>, Stamp) {
    if let Some(own) = core.project.overlay.get(path) {
        return own.map_or((File::Absent, Stamp::Absent), |file| (File::Here(file.bytes()), Stamp::Own(file.sha1)));
    }
    if let Some(bytes) = core.base.bytes(path) {
        return (File::Here(bytes), Stamp::Game(bytes.as_ptr() as usize, 0));
    }
    if let Some(bytes) = core.assets.get(path) {
        return (File::Here(bytes), Stamp::Game(bytes.as_ptr() as usize, core.assets_turn().1));
    }
    if core.may_come(path) { (File::Unread, Stamp::Unread) } else { (File::Absent, Stamp::Absent) }
}

struct Slot {
    /// The files that were looked at for it, in the order they were.
    of: Vec<(String, Stamp)>,
    got: Got<Image>,
    /// The file it waits for.
    lacks: Option<String>,
    /// The browser is at it. What it gives for an older number is of older files.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))] // Only a browser reads it.
    making: u32,
}

/// All that has to be another before a picture can be.
type Seen = (Rc<Scene>, Overlay, (u32, u32), usize);

#[derive(Default)]
pub struct Textures {
    slots: BTreeMap<String, Slot>,
    seen: Option<Seen>,
    /// Files the browser could not read as a picture, as they were then.
    bad: Vec<(String, Stamp)>,
    count: u32,
    waits: bool,
    /// Pictures went, and with them what was made of them.
    pub went: bool,
}

impl Textures {
    #[cfg(target_arch = "wasm32")]
    pub fn got(&self, path: &str) -> Got<Image> {
        self.slots.get(path).map_or(Got::Loading, |slot| slot.got.clone())
    }

    pub fn update(&mut self, msg: Msg, core: &mut Core, cx: &mut Cx<All>) {
        match msg {
            Msg::More => self.seen = None,
            Msg::Again => {
                self.waits = false;
                let lacks: Vec<_> = self.slots.values().filter_map(|slot| slot.lacks.clone()).collect();
                core.want(cx, lacks.iter().map(String::as_str));
                self.wait(cx);
            }
        }
    }

    fn wait(&mut self, cx: &mut Cx<All>) {
        if !self.waits && self.slots.values().any(|slot| slot.lacks.is_some()) {
            self.waits = true;
            cx.later(AGAIN, All::Preview(super::Msg::Textures(Msg::Again)));
        }
    }

    /// Makes the pictures of the scene that are not there yet. True when one is another.
    pub fn follow(&mut self, core: &mut Core, cx: &mut Cx<All>) -> bool {
        let Some(scene) = core.scene().cloned() else { return false };
        let turns = core.assets_turn();
        let same = self.seen.as_ref().is_some_and(|(had, overlay, of, bad)| {
            Rc::ptr_eq(had, &scene) && overlay.is(&core.project.overlay) && *of == turns && *bad == self.bad.len()
        });
        if same {
            return false;
        }
        self.seen = Some((scene.clone(), core.project.overlay.clone(), turns, self.bad.len()));
        let had = self.slots.len();
        let bad = &self.bad;
        self.slots.retain(|_, slot| {
            let is_same = slot.of.iter().all(|(path, stamp)| stamp_of(core, bad, path) == *stamp);
            #[cfg(target_arch = "wasm32")]
            if let (false, Got::Here(picture)) = (is_same, &slot.got) {
                picture.image.close();
            }
            is_same
        });
        let mut changed = self.slots.len() != had;
        self.went |= changed;
        let begun = now();
        for path in &scene.images {
            if self.slots.contains_key(path) {
                continue;
            }
            // The page answers in between.
            if now() - begun > 16.0 {
                self.seen = None;
                cx.later(0.0, All::Preview(super::Msg::Textures(Msg::More)));
                break;
            }
            let slot = self.make(path, core);
            if let Some(file) = &slot.lacks {
                core.want(cx, [file.as_str()]);
            }
            changed |= slot.got == Got::Missing;
            self.slots.insert(path.clone(), slot);
        }
        self.wait(cx);
        changed
    }

    fn make(&mut self, path: &str, core: &Core) -> Slot {
        let of = RefCell::new(Vec::new());
        let found = assets::picture(path, &|path| {
            let (file, stamp) = look(core, path);
            let is_bad = self.bad.iter().any(|(had, of)| had == path && *of == stamp);
            let (file, stamp) = if is_bad { (File::Absent, Stamp::Absent) } else { (file, stamp) };
            of.borrow_mut().push((path.to_owned(), stamp));
            file
        });
        self.count += 1;
        let mut slot = Slot { of: of.into_inner(), got: Got::Loading, lacks: None, making: self.count };
        match found {
            Found::Read(file) => slot.lacks = Some(file),
            Found::Missing => slot.got = Got::Missing,
            #[cfg(target_arch = "wasm32")]
            Found::Drawn(drawn) => super::web::picture(path, self.count, *drawn),
            #[cfg(target_arch = "wasm32")]
            Found::Encoded { path: file, png } => {
                if let File::Here(bytes) = look(core, &file).0 {
                    super::web::encoded(path, self.count, bytes, png);
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            _ => {}
        }
        slot
    }

    /// The browser has made some. True when there is something else to paint.
    pub fn came(&mut self) -> bool {
        #[cfg(target_arch = "wasm32")]
        {
            let mut changed = false;
            for made in super::web::made() {
                let Some(slot) = self.slots.get_mut(&made.path).filter(|slot| slot.making == made.number) else {
                    if let Some(picture) = made.picture {
                        picture.image.close();
                    }
                    continue;
                };
                match made.picture {
                    Some(picture) => (slot.got, changed) = (Got::Here(picture), true),
                    // An image file that is none: there may be another by that name.
                    None if made.encoded => {
                        let file =
                            slot.of.iter().rev().find(|(_, stamp)| !matches!(stamp, Stamp::Absent | Stamp::Unread));
                        self.bad.extend(file.cloned());
                        self.slots.remove(&made.path);
                    }
                    None => (slot.got, changed) = (Got::Missing, true),
                }
            }
            changed
        }
        #[cfg(not(target_arch = "wasm32"))]
        false
    }
}

fn stamp_of(core: &Core, bad: &[(String, Stamp)], path: &str) -> Stamp {
    let stamp = look(core, path).1;
    if bad.iter().any(|(had, of)| had == path && *of == stamp) { Stamp::Absent } else { stamp }
}

/// A test has all the time it needs.
fn now() -> f64 {
    #[cfg(target_arch = "wasm32")]
    return kit::browser::now();
    #[cfg(not(target_arch = "wasm32"))]
    0.0
}
