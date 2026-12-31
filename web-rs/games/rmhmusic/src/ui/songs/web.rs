//! What the songbook's screens need of the page that their state cannot say. A thing that happens by itself (the
//! window's size changes, a file has been read) presses a hidden button, so it arrives as any press does. Natively
//! there is no page: nothing is measured and no file is there.

#[cfg(target_arch = "wasm32")]
mod page {
    use std::cell::RefCell;

    use js_sys::{Array, Function, Reflect, global};
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::{JsCast, JsValue};

    fn get(of: &JsValue, name: &str) -> JsValue {
        Reflect::get(of, &JsValue::from_str(name)).unwrap_or(JsValue::UNDEFINED)
    }

    fn call(of: &JsValue, name: &str, args: &[&JsValue]) -> JsValue {
        let Ok(function) = get(of, name).dyn_into::<Function>() else { return JsValue::UNDEFINED };
        let list: Array = args.iter().map(|a| (*a).clone()).collect();
        Reflect::apply(&function, of, &list).unwrap_or(JsValue::UNDEFINED)
    }

    fn find(selector: &str) -> JsValue {
        call(&get(&global(), "document"), "querySelector", &[&selector.into()])
    }

    fn click(selector: &str) {
        let found = find(selector);
        if !found.is_null() && !found.is_undefined() {
            call(&found, "click", &[]);
        }
    }

    /// Presses `selector` whenever the window's size changes. Once for the page.
    pub fn on_resize(selector: &'static str) {
        let pressed = Closure::<dyn FnMut()>::new(move || click(selector));
        call(&global(), "addEventListener", &[&"resize".into(), pressed.as_ref()]);
        pressed.forget();
    }

    /// Scrolls the box itself, never the page.
    pub fn scroll_box(selector: &str, top: f64, smooth: bool) {
        let found = find(selector);
        if found.is_null() || (get(&found, "scrollTop").as_f64().unwrap_or(0.0) - top).abs() <= 1.0 {
            return;
        }
        let how = js_sys::Object::new();
        let _ = Reflect::set(&how, &"top".into(), &top.into());
        let _ = Reflect::set(&how, &"behavior".into(), &if smooth { "smooth" } else { "auto" }.into());
        call(&found, "scrollTo", &[&how]);
    }

    thread_local! {
        static READ: RefCell<Option<Option<String>>> = const { RefCell::new(None) };
    }

    /// Whether a field has a file.
    pub fn chosen(field: &str) -> bool {
        get(&get(&find(field), "files"), "length").as_f64().unwrap_or(0.0) > 0.0
    }

    /// Reads the file a field has, then presses `then`. None when it could not be read.
    pub fn read_file(field: &str, then: &'static str) {
        let files = get(&find(field), "files");
        let Ok(file) = Reflect::get_u32(&files, 0) else { return };
        if file.is_undefined() {
            return;
        }
        let promise: js_sys::Promise = call(&file, "text", &[]).unchecked_into();
        let done = move |text: Option<String>| {
            READ.with(|read| *read.borrow_mut() = Some(text));
            click(then);
        };
        wasm_bindgen_futures::spawn_local(async move {
            done(wasm_bindgen_futures::JsFuture::from(promise).await.ok().and_then(|v| v.as_string()));
        });
    }

    pub fn file_read() -> Option<Option<String>> {
        READ.with(|read| read.borrow_mut().take())
    }

    /// Whether what has the keyboard is `selector` or inside it.
    pub fn focus_inside(selector: &str) -> bool {
        let here = get(&get(&global(), "document"), "activeElement");
        !here.is_null() && !call(&here, "closest", &[&selector.into()]).is_null()
    }

    thread_local! {
        static SHIFT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    /// Whether Shift was down with the last key.
    pub fn shift_held() -> bool {
        SHIFT.get()
    }

    /// Ctrl or Cmd with Z (with Shift: redo) or Y while `inside` has the keyboard: the game hears no key with those
    /// held, so they press its buttons. Also keeps what Shift was.
    pub fn on_undo(inside: &'static str, undo: &'static str, redo: &'static str) {
        let heard = Closure::<dyn FnMut(JsValue)>::new(move |event: JsValue| {
            let held = |name: &str| get(&event, name).as_bool().unwrap_or(false);
            SHIFT.set(held("shiftKey"));
            if held("altKey") || !(held("ctrlKey") || held("metaKey")) || !focus_inside(inside) {
                return;
            }
            let to = match get(&event, "key").as_string().unwrap_or_default().to_lowercase().as_str() {
                "z" if held("shiftKey") => redo,
                "z" => undo,
                "y" => redo,
                _ => return,
            };
            call(&event, "preventDefault", &[]);
            click(to);
        });
        // Before the game's own listener.
        call(&global(), "addEventListener", &[&"keydown".into(), heard.as_ref(), &true.into()]);
        heard.forget();
    }

    /// Whether the browser's own question was answered yes: leaving with changes unsaved.
    pub fn guard_leaving(on: bool) {
        type Guard = RefCell<Option<Closure<dyn FnMut(JsValue)>>>;
        thread_local! {
            static GUARD: Guard = const { RefCell::new(None) };
        }
        GUARD.with(|guard| {
            let mut guard = guard.borrow_mut();
            if on && guard.is_none() {
                let ask = Closure::<dyn FnMut(JsValue)>::new(|event: JsValue| {
                    call(&event, "preventDefault", &[]);
                    let _ = Reflect::set(&event, &"returnValue".into(), &"".into());
                });
                call(&global(), "addEventListener", &[&"beforeunload".into(), ask.as_ref()]);
                *guard = Some(ask);
            } else if !on && let Some(ask) = guard.take() {
                call(&global(), "removeEventListener", &[&"beforeunload".into(), ask.as_ref()]);
            }
        });
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod page {
    pub fn on_resize(_: &'static str) {}
    pub fn scroll_box(_: &str, _: f64, _: bool) {}
    pub fn chosen(_: &str) -> bool {
        true
    }
    pub fn read_file(_: &str, _: &'static str) {}
    pub fn file_read() -> Option<Option<String>> {
        None
    }
    pub fn guard_leaving(_: bool) {}
    pub fn focus_inside(_: &str) -> bool {
        true
    }
    pub fn shift_held() -> bool {
        false
    }
    pub fn on_undo(_: &str, _: &str, _: &str) {}
}

pub use page::*;
