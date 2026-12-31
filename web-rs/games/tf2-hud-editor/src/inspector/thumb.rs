//! What an `image` comes to, small: the picture through its material, or that there is none (`ImageThumb.tsx`).

use std::collections::BTreeMap;
use std::rc::Rc;

use kit::{Cx, Html, html};
use tf2_hud::assets::{File, Found, picture};
use tf2_hud::project::Overlay;
use tf2_hud::scene::image_path;
use tf2_ui::t;

use crate::Msg as All;
use crate::core::Core;

/// Files a picture can hang on, one after the other: a patch of a patch, its texture and a mask.
const MOST_FILES: usize = 24;

#[derive(Default, PartialEq, Debug)]
enum Shown {
    /// Some of its files are on their way.
    #[default]
    Coming,
    /// Its address.
    Here(String),
    Missing,
}

#[derive(Default)]
pub struct Thumb {
    path: String,
    made_of: Option<(Overlay, (u32, u32))>,
    shown: Shown,
}

impl Thumb {
    pub fn follow(&mut self, name: &str, core: &mut Core, cx: &mut Cx<All>) {
        let path = if name.is_empty() { String::new() } else { image_path(name) };
        let made_of = (core.project.overlay.clone(), core.assets_turn());
        let same = self.made_of.as_ref().is_some_and(|had| had.0.is(&made_of.0) && had.1 == made_of.1);
        if path.is_empty() || same && self.path == path {
            return;
        }
        // Other files have changed. Those of this picture have not, most likely.
        let new = look_for(&path, core, cx);
        self.path = path;
        self.made_of = Some(made_of);
        if let Shown::Here(address) = std::mem::replace(&mut self.shown, new) {
            forget(&address);
        }
    }

    pub fn view(&self) -> Html {
        html! {
            div class="flex items-center gap-2" {
                @match &self.shown {
                    Shown::Here(address) => { img src=(address) alt="" width="56" height="56" class={ (BOX) "tf2hud-checker object-contain" }; }
                    Shown::Missing => {
                        // The game's own sign for a texture that is not there.
                        span aria-hidden="true" class=(BOX) style="background:repeating-conic-gradient(#000 0 25%,#f0f 0 50%) 0 0/33.34% 33.34%" {}
                    }
                    Shown::Coming => { span aria-hidden="true" class={ (BOX) "tf2hud-checker" } {} }
                }
                p class="min-w-0 break-all font-mono text-[11px] text-app-text-dim" {
                    (self.path)
                    @if self.shown == Shown::Missing { span class="block text-app-warning" { (t().s("texture-missing", "missing texture")) } }
                }
            }
        }
    }
}

const BOX: &str = "block size-14 shrink-0 rounded-app-sm border border-app-border ";

/// Reads the picture, or asks for the file it lacks.
fn look_for(path: &str, core: &mut Core, cx: &mut Cx<All>) -> Shown {
    let mut files: BTreeMap<String, Option<Rc<[u8]>>> = BTreeMap::new();
    for _ in 0..MOST_FILES {
        let found = picture(path, &|path| match files.get(path) {
            Some(Some(bytes)) => File::Here(bytes),
            Some(None) => File::Absent,
            None => File::Unread,
        });
        match found {
            Found::Read(next) => {
                let bytes = core.bytes(&next);
                if bytes.is_none() && core.has(&next) {
                    core.want(cx, [next.as_str()]);
                    return Shown::Coming;
                }
                files.insert(next, bytes);
            }
            Found::Drawn(drawn) => return address(Ok(&drawn.pixels)),
            Found::Encoded { path, png } => {
                let kind = if png { "image/png" } else { "image/jpeg" };
                return match files.get(&path) {
                    Some(Some(bytes)) => address(Err((bytes, kind))),
                    _ => Shown::Missing,
                };
            }
            Found::Missing => return Shown::Missing,
        }
    }
    Shown::Missing
}

type Picture<'a> = Result<&'a tf2_hud::assets::Pixels, (&'a [u8], &'a str)>;

#[cfg(not(target_arch = "wasm32"))]
fn address(of: Picture) -> Shown {
    Shown::Here(match of {
        Ok(pixels) => ["data:", &pixels.width.to_string(), "x", &pixels.height.to_string()].concat(),
        Err((_, kind)) => ["blob:", kind].concat(),
    })
}
#[cfg(not(target_arch = "wasm32"))]
fn forget(_: &str) {}

/// An address for the browser: of the picture drawn small, or of the file as it is.
#[cfg(target_arch = "wasm32")]
fn address(of: Picture) -> Shown {
    let address = match of {
        Ok(pixels) => web::small(pixels),
        Err((bytes, kind)) => web::file(bytes, kind),
    };
    address.map_or(Shown::Missing, Shown::Here)
}
#[cfg(target_arch = "wasm32")]
fn forget(address: &str) {
    if address.starts_with("blob:") {
        let _ = web_sys::Url::revoke_object_url(address);
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use kit::browser::document;
    use tf2_hud::assets::Pixels;
    use wasm_bindgen::{Clamped, JsCast};
    use web_sys::{Blob, BlobPropertyBag, CanvasRenderingContext2d, HtmlCanvasElement, ImageData, Url};

    /// As large as it is shown.
    const SIDE: u32 = 56;

    fn canvas(width: u32, height: u32) -> Option<(HtmlCanvasElement, CanvasRenderingContext2d)> {
        let canvas: HtmlCanvasElement = document().create_element("canvas").ok()?.dyn_into().ok()?;
        canvas.set_width(width);
        canvas.set_height(height);
        let pen = canvas.get_context("2d").ok()??.dyn_into().ok()?;
        Some((canvas, pen))
    }

    /// The address holds the picture itself, and the page is compared after every message: so it is made small.
    pub fn small(pixels: &Pixels) -> Option<String> {
        let (whole, pen) = canvas(pixels.width, pixels.height)?;
        let data = ImageData::new_with_u8_clamped_array_and_sh(Clamped(&pixels.data), pixels.width, pixels.height);
        pen.put_image_data(&data.ok()?, 0.0, 0.0).ok()?;
        let [wide, high] = [pixels.width, pixels.height].map(f64::from);
        let side = f64::from(SIDE);
        let by = (side / wide).min(side / high);
        let (w, h) = (wide * by, high * by);
        let (small, pen) = canvas(SIDE, SIDE)?;
        let (x, y) = ((side - w) / 2.0, (side - h) / 2.0);
        pen.draw_image_with_html_canvas_element_and_dw_and_dh(&whole, x, y, w, h).ok()?;
        small.to_data_url().ok()
    }

    pub fn file(bytes: &[u8], kind: &str) -> Option<String> {
        let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(bytes));
        let options = BlobPropertyBag::new();
        options.set_type(kind);
        let blob = Blob::new_with_u8_array_sequence_and_options(&parts, &options).ok()?;
        Url::create_object_url_with_blob(&blob).ok()
    }
}
