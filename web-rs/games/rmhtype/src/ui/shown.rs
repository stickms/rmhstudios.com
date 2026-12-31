use kit::browser::web_sys::{Element, HtmlElement};
use kit::browser::{document, window};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;

use super::App;

thread_local! {
    static SEEN: std::cell::RefCell<(String, usize, bool, bool)> = std::cell::RefCell::default();
}

pub fn after(app: &mut App, root: &Element) {
    let typed = app.solo.field.typed.len() + app.race.field.typed.len();
    let chat = app.s.room.as_ref().map_or(0, |room| room.chat.len());
    let racing = app.s.room.as_ref().is_some_and(|room| room.status == "TYPING");
    SEEN.with_borrow_mut(|seen| {
        if !seen.3 {
            seen.3 = true;
            keyboard_inset();
        }
        if seen.1 != typed {
            seen.1 = typed;
            follow(root);
        }
        if seen.0 != chat.to_string() {
            seen.0 = chat.to_string();
            if let Ok(Some(log)) = root.query_selector("[data-chat-log]") {
                log.set_scroll_top(log.scroll_height());
            }
        }
        if seen.2 != racing {
            seen.2 = racing;
            window().scroll_to_with_x_and_y(0.0, 0.0);
        }
    });
}

fn follow(root: &Element) {
    let Ok(Some(container)) = root.query_selector(".rmhtype-passage-scroll") else { return };
    let Ok(Some(cursor)) = container.query_selector(".rmhtype-cursor") else { return };
    let (outer, at) = (container.get_bounding_client_rect(), cursor.get_bounding_client_rect());
    let height = outer.height();
    let mut top = f64::from(container.scroll_top());
    if height < 200.0 {
        let diff = at.top() - (outer.top() + height * 0.4);
        if diff.abs() > 4.0 {
            top += diff;
        }
    } else {
        if at.bottom() > outer.bottom() - 16.0 {
            top += at.bottom() - outer.bottom() + 48.0;
        }
        if at.top() < outer.top() + 16.0 {
            top -= outer.top() - at.top() + 48.0;
        }
    }
    container.set_scroll_top(top as i32);
}

fn keyboard_inset() {
    let Some(visual) = window().visual_viewport() else { return };
    let measure = {
        let visual = visual.clone();
        move || {
            let Some(root) = document().document_element() else { return };
            // `keyboardInset` (`lib/keyboard-inset.ts`): what the visual viewport leaves of the layout.
            let covered = f64::from(root.client_height()) - (visual.height() + visual.offset_top());
            let inset = if visual.scale() <= 1.01 && covered >= 100.0 { covered.round() } else { 0.0 };
            let style = root.unchecked_into::<HtmlElement>().style();
            if inset == 0.0 {
                let _ = style.remove_property("--kb-inset");
            } else {
                let _ = style.set_property("--kb-inset", &[&kit::js::short(inset), "px"].concat());
            }
        }
    };
    let heard = Closure::<dyn FnMut()>::new(measure).into_js_value();
    for kind in ["resize", "scroll"] {
        let _ = visual.add_event_listener_with_callback(kind, heard.unchecked_ref());
    }
}
