//! Files from the site: models, maps. (A texture's `Source::Url` needs none of this.)

use std::cell::RefCell;
use std::rc::Rc;

type Inbox = Rc<RefCell<Vec<(String, Option<Vec<u8>>)>>>;

/// Asks for files, and has them when they came. A game that waits for one looks in each frame:
///
/// ```ignore
/// for (url, bytes) in self.loader.arrived() { … }
/// ```
#[derive(Clone, Default)]
pub struct Loader {
    inbox: Inbox,
    asked: Rc<RefCell<usize>>,
}

impl Loader {
    pub fn new() -> Self {
        Self::default()
    }

    /// Outside a browser nothing ever comes, but what a test puts in with [`Loader::arrive`].
    pub fn fetch(&self, url: &str) {
        *self.asked.borrow_mut() += 1;
        #[cfg(target_arch = "wasm32")]
        {
            let (this, url) = (self.clone(), url.to_owned());
            wasm_bindgen_futures::spawn_local(async move {
                let bytes = bytes(&url).await;
                this.arrive(url, bytes);
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = url;
    }

    pub fn arrive(&self, url: impl Into<String>, bytes: Option<Vec<u8>>) {
        self.inbox.borrow_mut().push((url.into(), bytes));
    }

    /// What came since the last look: None for a file that could not be had.
    pub fn arrived(&self) -> Vec<(String, Option<Vec<u8>>)> {
        let all = std::mem::take(&mut *self.inbox.borrow_mut());
        let mut asked = self.asked.borrow_mut();
        *asked = asked.saturating_sub(all.len());
        all
    }

    /// How many were asked for and not yet taken.
    pub fn waiting(&self) -> usize {
        *self.asked.borrow()
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) async fn bytes(url: &str) -> Option<Vec<u8>> {
    use wasm_bindgen::JsCast;
    use wasm_bindgen_futures::JsFuture;
    let answer: web_sys::Response =
        JsFuture::from(web_sys::window()?.fetch_with_str(url)).await.ok()?.dyn_into().ok()?;
    if !answer.ok() {
        return None;
    }
    let buffer = JsFuture::from(answer.array_buffer().ok()?).await.ok()?;
    Some(js_sys::Uint8Array::new(&buffer).to_vec())
}
