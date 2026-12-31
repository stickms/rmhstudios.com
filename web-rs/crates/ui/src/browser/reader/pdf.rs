//! A PDF's pages, drawn by pdf.js as they are wanted (`lib/library/page-store.ts`, and the loading of `BookReader.tsx`):
//! a cheap first picture and then a sharp one, nearest the reader first, few enough held that a long book fits.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::HtmlCanvasElement;

use super::book::Pages;
use super::gl::PageImage;
use super::js::{self, Res};
use crate::calc::reader::look::picture_boxes;
use crate::calc::reader::pages::{TextItem, pdf_text};

const PREVIEW_WIDTH: u32 = 520;
const PREVIEW_CAP: usize = 40;
const MIN_WIDTH: u32 = 1100;
const BUDGET: f64 = 320.0 * 1024.0 * 1024.0;
const PRUNE: u32 = 14;
const ACTIVE: usize = 2;

#[derive(Clone, Copy, PartialEq)]
pub enum Quality {
    High,
    Medium,
    Low,
}

impl Quality {
    fn cap(self) -> u32 {
        match self {
            Quality::High => 3600,
            Quality::Medium => 2600,
            Quality::Low => 1600,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Job {
    n: u32,
    width: u32,
    full: bool,
}

/// Least recently used first.
#[derive(Default)]
struct Held(Vec<(u32, u32, Rc<PageImage>)>);

impl Held {
    fn touch(&mut self, n: u32) -> Option<Rc<PageImage>> {
        let at = self.0.iter().position(|e| e.0 == n)?;
        let entry = self.0.remove(at);
        let image = entry.2.clone();
        self.0.push(entry);
        Some(image)
    }

    fn width(&self, n: u32) -> Option<u32> {
        self.0.iter().find(|e| e.0 == n).map(|e| e.1)
    }

    fn put(&mut self, n: u32, width: u32, image: Rc<PageImage>, cap: usize) {
        // A sharper picture may have landed first.
        if self.width(n).is_some_and(|w| w >= width) {
            return;
        }
        self.0.retain(|e| e.0 != n);
        self.0.push((n, width, image));
        self.trim(cap);
    }

    fn trim(&mut self, cap: usize) {
        let over = self.0.len().saturating_sub(cap);
        self.0.drain(..over);
    }
}

#[derive(Default)]
struct Queue {
    jobs: Vec<Job>,
    active: Vec<Job>,
    full: Held,
    preview: Held,
    full_width: u32,
    full_cap: usize,
    focus: u32,
}

pub struct Pdf {
    task: JsValue,
    doc: JsValue,
    pub num_pages: u32,
    pub aspect: f64,
    queue: RefCell<Queue>,
    quality: Cell<Quality>,
    /// The page's width on screen, in device pixels.
    display: Cell<u32>,
    gone: Cell<bool>,
    notified: Cell<bool>,
    changed: Rc<dyn Fn()>,
}

fn canvas(width: f64, height: f64) -> Res<HtmlCanvasElement> {
    let canvas: HtmlCanvasElement = document().create_element("canvas")?.unchecked_into();
    canvas.set_width(width.ceil() as u32);
    canvas.set_height(height.ceil() as u32);
    Ok(canvas)
}

fn viewport(page: &JsValue, scale: f64) -> Res {
    js::call(page, "getViewport", &[js::object(&[("scale", scale.into())])])
}

impl Pdf {
    /// `lib` is what the widget put on the window (`components/library/rust-reader.ts`).
    pub async fn open(lib: &JsValue, url: &str, changed: impl Fn() + 'static) -> Res<Rc<Self>> {
        let task = js::call_wait(lib, "pdf", &[url.into()]).await?;
        let doc = js::wait(js::get(&task, "promise")).await?;
        let first = js::call_wait(&doc, "getPage", &[1.into()]).await?;
        let size = viewport(&first, 1.0)?;
        let aspect = js::number(&size, "width") / js::number(&size, "height");
        let pdf = Rc::new(Self {
            num_pages: js::number(&doc, "numPages") as u32,
            task,
            doc,
            aspect,
            queue: RefCell::default(),
            quality: Cell::new(Quality::High),
            display: Cell::new(0),
            gone: Cell::new(false),
            notified: Cell::new(false),
            changed: Rc::new(changed),
        });
        pdf.retune();
        Ok(pdf)
    }

    pub fn quality(&self) -> Quality {
        self.quality.get()
    }

    pub fn set_quality(self: &Rc<Self>, quality: Quality) {
        self.quality.set(quality);
        self.retune();
    }

    pub fn set_display(self: &Rc<Self>, width: u32) {
        self.display.set(width);
        self.retune();
    }

    /// The raster follows the page's size on screen, between a readable floor and the quality's cap.
    fn retune(self: &Rc<Self>) {
        let wanted = match self.display.get() {
            0 => MIN_WIDTH,
            w => w,
        };
        let width = wanted.min(self.quality.get().cap()).max(MIN_WIDTH);
        let focus = {
            let mut q = self.queue.borrow_mut();
            let w = f64::from(width);
            let bytes = w * (w / self.aspect.max(0.1)) * 4.0;
            q.full_width = width;
            q.full_cap = ((BUDGET / bytes).floor() as usize).clamp(4, 6);
            let cap = q.full_cap;
            q.full.trim(cap);
            q.focus
        };
        if focus > 0 {
            for n in focus.saturating_sub(1)..=focus + 4 {
                self.want(n);
            }
        }
    }

    pub fn focus(&self, page: u32) {
        self.queue.borrow_mut().focus = page;
    }

    fn want(self: &Rc<Self>, n: u32) {
        if self.gone.get() || n < 1 || n > self.num_pages {
            return;
        }
        {
            let mut q = self.queue.borrow_mut();
            let width = q.full_width;
            if q.full.width(n).is_some_and(|w| w >= width) {
                return;
            }
            let mut jobs = Vec::new();
            // Something at once on first touch, then sharpened.
            if PREVIEW_WIDTH < width && q.preview.width(n).is_none() {
                jobs.push(Job { n, width: PREVIEW_WIDTH, full: false });
            }
            jobs.push(Job { n, width, full: true });
            for job in jobs {
                if !q.jobs.contains(&job) && !q.active.contains(&job) {
                    q.jobs.push(job);
                }
            }
        }
        self.pump();
    }

    fn pump(self: &Rc<Self>) {
        loop {
            let job = {
                let mut q = self.queue.borrow_mut();
                if self.gone.get() || q.active.len() >= ACTIVE {
                    return;
                }
                let focus = q.focus.max(1);
                // What the reader has blown past is not drawn.
                if q.jobs.len() > 1 {
                    q.jobs.retain(|j| j.n.abs_diff(focus) <= PRUNE);
                }
                let best = q.jobs.iter().enumerate().min_by_key(|(_, j)| j.n.abs_diff(focus) * 10 + u32::from(j.full));
                let Some((at, _)) = best else { return };
                let job = q.jobs.remove(at);
                q.active.push(job);
                job
            };
            let pdf = self.clone();
            spawn_local(async move {
                let image = pdf.raster(job.n, job.width).await;
                {
                    let mut q = pdf.queue.borrow_mut();
                    q.active.retain(|j| *j != job);
                    // A failed page is left out; asking again tries again.
                    if let Ok(image) = image {
                        let cap = q.full_cap;
                        if job.full {
                            q.full.put(job.n, job.width, image, cap);
                        } else {
                            q.preview.put(job.n, job.width, image, PREVIEW_CAP);
                        }
                        drop(q);
                        pdf.notify();
                    }
                }
                pdf.pump();
            });
        }
    }

    fn notify(self: &Rc<Self>) {
        if self.gone.get() || self.notified.replace(true) {
            return;
        }
        let pdf = self.clone();
        request_animation_frame(move || {
            pdf.notified.set(false);
            if !pdf.gone.get() {
                (pdf.changed)();
            }
        });
    }

    async fn raster(&self, n: u32, width: u32) -> Res<Rc<PageImage>> {
        let page = js::call_wait(&self.doc, "getPage", &[n.into()]).await?;
        let base = viewport(&page, 1.0)?;
        let view = viewport(&page, f64::from(width) / js::number(&base, "width"))?;
        let canvas = canvas(js::number(&view, "width"), js::number(&view, "height"))?;
        let context = js::call(&canvas, "getContext", &["2d".into(), js::object(&[("alpha", false.into())])])?;
        js::set(&context, "fillStyle", "#ffffff");
        js::call(&context, "fillRect", &[0.into(), 0.into(), canvas.width().into(), canvas.height().into()])?;
        let task = js::call(
            &page,
            "render",
            &[js::object(&[
                ("canvasContext", context),
                ("viewport", view),
                ("canvas", canvas.clone().into()),
                // Asked for once: pdf.js keeps the answer on the page.
                ("recordImages", true.into()),
            ])],
        )?;
        js::wait(js::get(&task, "promise")).await?;
        let corners = js::get(&page, "imageCoordinates");
        let corners: Vec<f64> = if corners.is_object() {
            js_sys::Array::from(&corners).iter().filter_map(|v| v.as_f64()).collect()
        } else {
            Vec::new()
        };
        Ok(PageImage::new(canvas, picture_boxes(&corners)))
    }

    /// A page's text in paragraphs.
    pub async fn text(&self, n: u32) -> String {
        let read = async {
            let page = js::call_wait(&self.doc, "getPage", &[n.into()]).await?;
            let content = js::call_wait(&page, "getTextContent", &[]).await?;
            Res::Ok(js_sys::Array::from(&js::get(&content, "items")))
        };
        let Ok(items) = read.await else { return String::new() };
        pdf_text(items.iter().filter_map(|item| {
            let text = js::get(&item, "str").as_string()?;
            let transform = js::get(&item, "transform");
            let y = transform.is_object().then(|| js_sys::Reflect::get_u32(&transform, 5).ok()?.as_f64()).flatten();
            Some(TextItem { text, eol: js::get(&item, "hasEOL").is_truthy(), height: js::number(&item, "height"), y })
        }))
    }

    /// The PDF's own outline as chapters: title, page and depth.
    pub async fn outline(&self) -> Vec<(String, u32, u32)> {
        let mut out = Vec::new();
        let Ok(outline) = js::call_wait(&self.doc, "getOutline", &[]).await else { return out };
        if !outline.is_object() {
            return out;
        }
        // Depth first, without a function that calls itself across an await.
        let mut stack: Vec<(JsValue, u32)> =
            js_sys::Array::from(&outline).iter().map(|node| (node, 0)).collect::<Vec<_>>();
        stack.reverse();
        while let Some((node, depth)) = stack.pop() {
            let mut dest = js::get(&node, "dest");
            if dest.is_string() {
                dest = js::call_wait(&self.doc, "getDestination", &[dest]).await.unwrap_or(JsValue::NULL);
            }
            if js_sys::Array::is_array(&dest) {
                let to = js_sys::Array::from(&dest).get(0);
                let title = js::string(&node, "title").trim().to_owned();
                if to.is_truthy()
                    && !title.is_empty()
                    && let Ok(index) = js::call_wait(&self.doc, "getPageIndex", &[to]).await
                    && let Some(index) = index.as_f64()
                {
                    out.push((title, index as u32 + 1, depth));
                }
            }
            let under = js::get(&node, "items");
            if js_sys::Array::is_array(&under) {
                let under: Vec<JsValue> = js_sys::Array::from(&under).iter().collect();
                stack.extend(under.into_iter().rev().map(|n| (n, depth + 1)));
            }
        }
        out
    }

    pub fn destroy(&self) {
        self.gone.set(true);
        *self.queue.borrow_mut() = Queue::default();
        let _ = js::call(&self.task, "destroy", &[]);
    }
}

/// The book's pages, as the open book asks for them.
pub struct PdfPages(pub Rc<Pdf>);

impl Pages for PdfPages {
    fn image(&self, n: u32) -> Option<Rc<PageImage>> {
        let mut q = self.0.queue.borrow_mut();
        q.full.touch(n).or_else(|| q.preview.touch(n))
    }

    fn ensure(&self, n: u32) {
        self.0.want(n);
    }
}
