//! A menu hanging off a trigger, for use inside islands (`components/ui/anchored-menu.tsx`, `menu.tsx`). It is put on
//! `<body>`, flips and caps to the room there is, keeps by its trigger, takes the arrow keys, Home, End, typing, Tab
//! and Escape, closes on a press outside, and hands focus back. Not yet: the focus-scope branch of a Radix-style
//! dialog (`use-focus-branch`), for when the dialog is ported.
//!
//! ```ignore
//! let menu = MenuState::new();
//! view! {
//!     <button aria-haspopup="menu" aria-expanded=move || menu.expanded() on:click=move |e| menu.toggle(&e)>..</button>
//!     <AnchoredMenu state=menu label="Account">
//!         <MenuItem href="/settings" on_select=Callback::new(move |()| menu.close())>"Settings"</MenuItem>
//!     </AnchoredMenu>
//! }
//! ```

use std::borrow::Cow;

use leptos::ev::MouseEvent;
use leptos::html;
use leptos::portal::Portal;
use leptos::prelude::*;
use leptos::web_sys::{Element, HtmlElement};
use wasm_bindgen::JsCast;

pub use crate::calc::placement::{Align, Side};
use crate::icons::{Icon, svg};

/// Whether a menu is open, and by which element it stands.
#[derive(Clone, Copy)]
pub struct MenuState {
    pub open: RwSignal<bool>,
    anchor: StoredValue<Option<Element>, LocalStorage>,
}

impl Default for MenuState {
    fn default() -> Self {
        Self::new()
    }
}

impl MenuState {
    pub fn new() -> Self {
        Self { open: RwSignal::new(false), anchor: StoredValue::new_local(None) }
    }

    /// Opens by `anchor`, or closes if open.
    pub fn toggle_at(self, anchor: Element) {
        self.anchor.set_value(Some(anchor));
        self.open.update(|open| *open = !*open);
    }

    /// [`Self::toggle_at`] the element whose click this is.
    pub fn toggle(self, event: &MouseEvent) {
        if let Some(target) = event.current_target() {
            self.toggle_at(target.unchecked_into());
        }
    }

    pub fn close(self) {
        self.open.set(false);
    }

    /// For the trigger's `aria-expanded`.
    pub fn expanded(self) -> &'static str {
        if self.open.get() { "true" } else { "false" }
    }

    pub fn anchor(self) -> Option<Element> {
        self.anchor.get_value()
    }
}

/// A panel that stands over its trigger, corner on corner, and plays its own opening and close.
#[derive(Clone, Copy)]
pub struct Over {
    /// How far the panel's corner stands out past the trigger's; what it came to is on the panel as `--over-pad`.
    pub pad: f64,
    /// How long the panel stays after closing.
    pub close_ms: f64,
    /// Told the panel once it is placed (`true`), and when it starts to close (`false`).
    pub play: Callback<(HtmlElement, bool)>,
}

/// As long as the shared close (`--motion-collapse`).
const COLLAPSE_MS: f64 = 160.0;

#[component]
pub fn AnchoredMenu(
    state: MenuState,
    /// The panel's accessible name.
    #[prop(into)]
    label: String,
    /// The preferred side; it flips when that side cannot hold the panel.
    #[prop(optional)]
    side: Side,
    /// The edge of the trigger the panel lines up with, read as it opens.
    #[prop(into, default = Align::End.into())]
    align: Signal<Align>,
    /// `menu`, or `listbox` or `dialog`.
    #[prop(default = "menu")]
    role: &'static str,
    /// Off for a panel opened while the reader types in a field.
    #[prop(default = true)]
    focus_on_open: bool,
    #[prop(optional)] over: Option<Over>,
    #[prop(default = "")] class: &'static str,
    children: ChildrenFn,
) -> impl IntoView {
    let panel = NodeRef::<html::Div>::new();
    let present = RwSignal::new(false);

    #[cfg(feature = "hydrate")]
    {
        use crate::browser::{menu, motion::motion_still};

        // Stays mounted long enough to play the close.
        let going = StoredValue::new(None::<TimeoutHandle>);
        Effect::new(move |_| {
            if let Some(timer) = going.try_update_value(Option::take).flatten() {
                timer.clear();
            }
            if state.open.get() {
                present.set(true);
            } else if present.get_untracked() {
                if motion_still() {
                    present.set(false);
                } else {
                    let hold = over.map_or(COLLAPSE_MS, |over| over.close_ms);
                    let gone = move || present.set(false);
                    going.set_value(
                        set_timeout_with_handle(gone, std::time::Duration::from_secs_f64(hold / 1000.0)).ok(),
                    );
                }
            }
        });
        // The globe reflects the page as it now looks (`lib/chrome/signal.ts`).
        Effect::new(move |was: Option<bool>| {
            let is = present.get();
            if is != was.unwrap_or(false)
                && let Ok(event) = leptos::web_sys::Event::new("chrome:content")
            {
                let _ = document().dispatch_event(&event);
            }
            is
        });
        Effect::new(move |previous: Option<Option<menu::Open>>| {
            drop(previous.flatten());
            let open = state.open.get();
            let panel: HtmlElement = panel.get()?.into();
            // Gone from the page: the next one is on its way.
            if !panel.is_connected() {
                return None;
            }
            if !open {
                if let Some(over) = over {
                    over.play.run((panel, false));
                }
                return None;
            }
            let options = menu::Options {
                side,
                align: align.get_untracked(),
                over: over.map(|over| over.pad),
                focus: focus_on_open,
            };
            let held = menu::open(panel.clone(), state.anchor()?, options, std::rc::Rc::new(move || state.close()));
            if let Some(over) = over {
                over.play.run((panel, true));
            }
            Some(held)
        });
    }
    #[cfg(not(feature = "hydrate"))]
    let _ = (focus_on_open, COLLAPSE_MS);

    let label = StoredValue::new(label);
    let children = StoredValue::new(children);
    view! {
        <Show when=move || present.get()>
            <Portal>
                <div
                    node_ref=panel
                    role=role
                    aria-label=label.get_value()
                    tabindex="-1"
                    data-slot="anchored-menu"
                    data-side=side.name()
                    data-align=move || align.get().name()
                    data-motion=over.is_none().then_some("pop")
                    data-state=move || if state.open.get() { "open" } else { "closed" }
                    class=["anchored-menu surface-overlay py-1.5 ", class].concat()
                    style="top:0;left:0;visibility:hidden"
                >
                    {children.with_value(|children| children())}
                </div>
            </Portal>
        </Show>
    }
}

/// An icon by its classes and shapes: `const { Icon::User.data() }` costs only that icon's shapes, and one read from
/// the page costs none.
#[derive(Clone)]
pub struct Glyph(pub Cow<'static, str>, pub Cow<'static, str>);

impl From<(&'static str, &'static str)> for Glyph {
    fn from((name, body): (&'static str, &'static str)) -> Self {
        Self(name.into(), body.into())
    }
}

pub(crate) const ROW: &str = "relative flex w-full min-h-9 pointer-coarse:min-h-11 cursor-pointer select-none items-center \
    gap-2.5 rounded-none px-3 py-2 text-start text-sm outline-none transition-colors duration-(--m1) ease-[ease] \
    hover:bg-site-bg-subtle focus-visible:bg-site-bg-subtle disabled:pointer-events-none disabled:opacity-50 \
    aria-disabled:pointer-events-none aria-disabled:opacity-50";

/// A row: a link with `href`, else a button. Choosing it runs `on_select`; closing is the caller's.
#[component]
pub fn MenuItem(
    #[prop(optional, into)] icon: Option<Glyph>,
    #[prop(optional)] danger: bool,
    /// A row that reports a choice, ticked or not.
    #[prop(optional)]
    checked: Option<bool>,
    #[prop(optional, into)] hint: Option<String>,
    #[prop(optional, into)] href: Option<String>,
    #[prop(optional)] disabled: bool,
    #[prop(optional, into)] on_select: Option<Callback<()>>,
    #[prop(default = "")] class: &'static str,
    children: Children,
) -> impl IntoView {
    let tone = if danger { "danger" } else { "default" };
    let ink = if danger { " text-site-danger " } else { " text-site-text " };
    let class = [ROW, ink, class].concat().trim_end().to_owned();
    let role = if checked.is_some() { "menuitemradio" } else { "menuitem" };
    let ticked = checked.map(|checked| if checked { "true" } else { "false" });
    let choose = move |event: MouseEvent| {
        if disabled {
            event.prevent_default();
        } else if let Some(on_select) = on_select {
            on_select.run(());
        }
    };
    let body = view! {
        {icon
            .map(|Glyph(name, body)| {
                let ink = if danger { "h-4 w-4 shrink-0 text-site-danger" } else { "h-4 w-4 shrink-0 text-site-text-muted" };
                svg(&name, body.into_owned(), ink)
            })}
        // The label's direction comes from its own text, so the ellipsis lands at the end of its script.
        <span class="min-w-0 flex-1 truncate [unicode-bidi:plaintext] rtl:text-right">{children()}</span>
        {hint.map(|hint| view! { <span class="shrink-0 text-xs tabular-nums text-site-text-muted">{hint}</span> })}
        {(checked == Some(true))
            .then(|| {
                let (name, body) = const { Icon::Check.data() };
                svg(name, body.to_owned(), "h-4 w-4 shrink-0 text-site-accent")
            })}
    };
    match href {
        Some(href) => {
            // As the router marks a link to the page being read.
            #[cfg(feature = "hydrate")]
            let current = {
                let path = window().location().pathname().unwrap_or_default();
                path.strip_prefix(href.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
            };
            #[cfg(not(feature = "hydrate"))]
            let current = false;
            let class = if current { class + " active" } else { class };
            view! {
                <a
                    data-menu-item=""
                    data-slot="menu-item"
                    data-tone=tone
                    role=role
                    aria-checked=ticked
                    class=class
                    href=href
                    data-status=current.then_some("active")
                    aria-current=current.then_some("page")
                    aria-disabled=disabled.then_some("true")
                    on:click=choose
                >
                    {body}
                </a>
            }
            .into_any()
        }
        None => view! {
            <button
                data-menu-item=""
                data-slot="menu-item"
                data-tone=tone
                role=role
                aria-checked=ticked
                class=class
                type="button"
                disabled=disabled
                on:click=choose
            >
                {body}
            </button>
        }
        .into_any(),
    }
}

/// A hairline between groups of rows.
#[component]
pub fn MenuSeparator(#[prop(default = "")] class: &'static str) -> impl IntoView {
    let class = ["my-1 h-px bg-site-border ", class].concat().trim_end().to_owned();
    view! { <div role="separator" aria-orientation="horizontal" class=class></div> }
}

/// A group's heading.
#[component]
pub fn MenuLabel(#[prop(default = "")] class: &'static str, children: Children) -> impl IntoView {
    let class = ["px-3 pb-1 pt-2 text-xs font-semibold text-site-text-muted ", class].concat().trim_end().to_owned();
    view! { <div class=class>{children()}</div> }
}
