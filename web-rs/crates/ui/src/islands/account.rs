//! The member's account: their picture, which opens into a menu of Profile, Wallet, Settings and Sign out
//! (`components/shell/ShellAccount.tsx`, `AccountMenu.tsx`). The panel grows out of the picture's circle and goes back
//! into it (`browser::grow_panel`).

use leptos::prelude::*;

use super::menu::{Align, AnchoredMenu, MenuItem, MenuSeparator, MenuState, Over};
use super::sign_out;
use crate::avatar::UserAvatar;
use crate::i18n::use_t;
use crate::icons::Icon;

/// The menu's width (account-menu.css), and the room it keeps from the window's edges.
#[cfg(feature = "hydrate")]
const WIDTH: f64 = 248.0;
#[cfg(feature = "hydrate")]
const EDGE: f64 = 12.0;
/// How far the panel's corner opens out past the picture.
const PAD: f64 = 8.0;

#[derive(Clone, Default, serde::Deserialize)]
struct Me {
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

/// The name, handle and picture the member chose for the site, which may not be their account's. Asked for once a page.
#[cfg(feature = "hydrate")]
fn chosen() -> ArcRwSignal<Me> {
    thread_local!(static CHOSEN: std::cell::OnceCell<ArcRwSignal<Me>> = const { std::cell::OnceCell::new() });
    CHOSEN.with(|cell| {
        cell.get_or_init(|| {
            let signal = ArcRwSignal::default();
            let answered = signal.clone();
            crate::browser::when_idle(move || {
                let answered = answered.clone();
                leptos::task::spawn_local(async move {
                    if let Ok(me) = crate::browser::api::get::<Me>("/api/profile/me").await {
                        answered.set(me);
                    }
                });
            });
            signal
        })
        .clone()
    })
}

#[island]
pub fn ShellAccount(
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
    /// The picture's size in the trigger.
    size: u32,
    /// A self-excluded member's wallet entry goes to the wallet page, not the coin hub.
    risk_hidden: bool,
) -> impl IntoView {
    let t = use_t("feed");
    let menu = MenuState::new();
    let corner = RwSignal::new(Align::End);
    let hidden = RwSignal::new(risk_hidden);
    let profile = ["/u/", handle.as_deref().filter(|h| !h.is_empty()).unwrap_or(&id)].concat();
    let fallback = t.s("shell-you-fallback", "You");
    let theirs = RwSignal::new(Me::default());
    let me = Memo::new_with_compare(
        move |_| {
            let filled = |v: Option<String>| v.filter(|v| !v.is_empty());
            let chosen = theirs.get();
            Me {
                name: filled(chosen.name).or_else(|| filled(name.clone())).or_else(|| Some(fallback.to_owned())),
                handle: filled(chosen.handle.or_else(|| handle.clone())),
                image: filled(chosen.image).or_else(|| filled(image.clone())),
            }
        },
        |old, new| {
            old.is_none_or(|old| {
                new.is_some_and(|new| old.name != new.name || old.handle != new.handle || old.image != new.image)
            })
        },
    );

    #[cfg(feature = "hydrate")]
    {
        let display = chosen();
        Effect::new(move |_| theirs.set(display.get()));
        watch_limits(hidden);
    }

    let face = move || {
        let me = me.get();
        view! { <UserAvatar src=me.image size=size fallback_name=me.name.unwrap_or_default() /> }
    };
    let label = t.s("shell-account-menu-label", "Account");

    #[cfg(feature = "hydrate")]
    let play = grow(menu, corner);
    #[cfg(not(feature = "hydrate"))]
    let play = Callback::new(|_| {});
    #[cfg(feature = "hydrate")]
    let close_ms = crate::browser::grow_panel::CLOSE_HOLD_MS;
    #[cfg(not(feature = "hydrate"))]
    let close_ms = 0.0;
    let over = Over { pad: PAD, close_ms, play };

    view! {
        <button
            type="button"
            class="lq-me lq-pearl"
            aria-label=label
            title=label
            aria-haspopup="menu"
            aria-expanded=move || menu.expanded()
            on:click=move |event| {
                #[cfg(feature = "hydrate")]
                if !menu.open.get_untracked() {
                    use wasm_bindgen::JsCast;
                    let at = event.current_target().map(|t| t.unchecked_into::<leptos::web_sys::Element>());
                    if let Some(rect) = at.map(|at| at.get_bounding_client_rect()).filter(|r| r.width() > 0.0) {
                        corner.set(if rect.right() - WIDTH >= EDGE { Align::End } else { Align::Start });
                    }
                }
                menu.toggle(&event);
            }
        >
            {face}
        </button>
        <AnchoredMenu state=menu label=label align=corner over=over class="account-menu">
            <span data-grow="shape" class="account-menu__shape" aria-hidden="true"></span>
            <div data-grow="body" class="account-menu__body">
                <div class="account-menu__head">
                    // The trigger's own picture, over it: a press on it closes the menu, as one on the trigger does.
                    <span
                        class="account-menu__face lq-pearl"
                        aria-hidden="true"
                        on:pointerdown=move |_| menu.close()
                    >
                        {face}
                    </span>
                    <span data-grow="row" class="account-menu__who">
                        <bdi>{move || me.get().name}</bdi>
                        {move || me.get().handle.map(|handle| view! { <bdi>"@" {handle}</bdi> })}
                    </span>
                </div>
                <div data-grow="row">
                    <MenuSeparator />
                    <MenuItem
                        icon=const { Icon::User.data() }
                        href=profile.clone()
                        on_select=move |()| menu.close()
                    >
                        {use_t("feed").s("profile", "Profile")}
                    </MenuItem>
                </div>
                <div data-grow="row">
                    <MenuItem
                        icon=const { Icon::Wallet.data() }
                        href=if hidden.get() { "/wallet" } else { "/predictions" }
                        on_select=move |()| menu.close()
                    >
                        {use_t("feed").s("nav-wallet", "Wallet")}
                    </MenuItem>
                </div>
                <div data-grow="row">
                    <MenuItem icon=const { Icon::Settings.data() } href="/settings" on_select=move |()| menu.close()>
                        {use_t("feed").s("settings", "Settings")}
                    </MenuItem>
                </div>
                <div data-grow="row">
                    <MenuSeparator />
                    <MenuItem icon=const { Icon::LogOut.data() } on_select=move |()| sign_out::begin(Some(menu))>
                        {use_t("feed").s("sign-out", "Sign out")}
                    </MenuItem>
                </div>
            </div>
        </AnchoredMenu>
    }
}

/// Plays the panel's growth, keeping hold of it between the open and the close.
#[cfg(feature = "hydrate")]
fn grow(menu: MenuState, corner: RwSignal<Align>) -> Callback<(leptos::web_sys::HtmlElement, bool)> {
    use crate::browser::grow_panel::Growth;
    use crate::calc::grow::Shape;
    use wasm_bindgen::JsCast;

    let grown = StoredValue::new_local(None::<Growth>);
    Callback::new(move |(panel, open): (leptos::web_sys::HtmlElement, bool)| {
        let d = menu.anchor().map_or(44, |a| a.unchecked_into::<leptos::web_sys::HtmlElement>().offset_width());
        let style = window().get_computed_style(&panel).ok().flatten();
        let length = |name: &str| {
            let value = style.as_ref().and_then(|s| s.get_property_value(name).ok()).unwrap_or_default();
            js_sys::parse_float(&value)
        };
        let shape = Shape {
            d: f64::from(if d > 0 { d } else { 44 }),
            radius: Some(length("border-top-left-radius")).filter(|r| *r > 0.0).unwrap_or(20.0),
            left: corner.get_untracked() == Align::Start,
            pad: Some(length("--over-pad")).filter(|p| *p > 0.0).unwrap_or(0.0),
        };
        grown.update_value(|held| {
            let same = held.as_ref().is_some_and(|g| g.panel.is_same_node(Some(&panel)) && g.shape.left == shape.left);
            if !same {
                if let Some(mut old) = held.take() {
                    old.stop();
                }
                *held = Some(Growth::new(panel.clone().into(), shape));
            }
            if let Some(growth) = held {
                growth.shape = shape;
                growth.play(open);
            }
        });
    })
}

/// Another tab's change to the member's play limits (`hooks/useRiskSurfacesHidden.ts`).
#[cfg(feature = "hydrate")]
fn watch_limits(hidden: RwSignal<bool>) {
    use wasm_bindgen::JsCast;
    use wasm_bindgen::prelude::Closure;

    let Ok(channel) = leptos::web_sys::BroadcastChannel::new("rmh-play-limits") else { return };
    let heard =
        Closure::<dyn FnMut(leptos::web_sys::MessageEvent)>::new(move |event: leptos::web_sys::MessageEvent| {
            let said = js_sys::Reflect::get(&event.data(), &"hidden".into()).ok().and_then(|v| v.as_bool());
            if let Some(said) = said {
                hidden.set(said);
            }
        });
    channel.set_onmessage(Some(heard.as_ref().unchecked_ref()));
    // The island is never taken down.
    heard.forget();
}
