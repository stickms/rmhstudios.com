//! The driver app (`DrivePage`): the application, and the cockpit's reads and actions.
#![allow(unsafe_code)] // The macro's: it calls a function of another WebAssembly file.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use serde_json::{Value, json};
use site_ui::browser::{dom, listen, motion};
use site_ui::i18n::use_t;
use site_ui::islands::toast;
use wasm_bindgen::JsCast;
use wasm_split_helpers::{SplitLoaderError, wasm_split};
use web_sys::{Element, KeyboardEvent};

use super::live::{self, Body};
use super::net;
use crate::app::calc::CLASSES;
use crate::app::drive::view;
use crate::app::state::{Cockpit, DriveBoot, FIELDS};
use crate::app::types::{DriverAnswer, Earnings, Rides};

pub fn attach() {
    if document().query_selector("[data-cars-app=\"drive\"]").ok().flatten().is_none() {
        return;
    }
    net::run(async {
        let _ = start().await;
    });
}

#[wasm_split(cars_drive, fallible)]
fn start() -> Result<(), SplitLoaderError> {
    live::mount("drive", |boot: DriveBoot, host| {
        let map = boot.map.clone();
        let s = Cockpit::new(boot);
        if s.user.with_value(Option::is_some) {
            run(s, map, host);
        }
        view(s)
    });
    Ok(())
}

fn load_driver(s: Cockpit) {
    net::run(async move {
        // A failed load leaves the record as it was.
        if let Ok(answer) = net::read::<DriverAnswer>("/api/rideshare/driver").await {
            s.driver.set(answer.driver);
        }
    });
}

/// The open requests and the driver's own trips, asked together.
fn load(s: Cockpit) {
    let left = Rc::new(Cell::new(2u8));
    let failed = Rc::new(Cell::new(false));
    for (scope, list) in [("available", s.available), ("driving", s.driving)] {
        let (left, failed) = (left.clone(), failed.clone());
        net::run(async move {
            let answer = net::read::<Rides>(&format!("/api/rideshare/rides?scope={scope}")).await;
            failed.set(failed.get() || answer.is_err());
            list.set(answer.map(|a| a.rides).unwrap_or_default());
            left.set(left.get() - 1);
            if left.get() == 0 {
                s.link_ok.set(!failed.get());
                s.loading.set(false);
            }
        });
    }
}

fn toggle_online(s: Cockpit) {
    let t = use_t("rideshare");
    if s.toggling.get_untracked() {
        return;
    }
    let next = !s.online.get_untracked();
    s.toggling.set(true);
    s.online.set(next);
    net::run(async move {
        match net::write("PATCH", "/api/rideshare/driver", json!({ "isOnline": next })).await {
            Ok(()) => load_driver(s),
            Err((status, _)) => {
                s.online.set(!next);
                if status > 0 {
                    toast::error(t.s("error-update-availability", "Could not update availability."));
                }
            }
        }
        s.toggling.set(false);
    });
}

fn accept(s: Cockpit, id: String) {
    let t = use_t("rideshare");
    s.busy.set(Some(id.clone()));
    net::run(async move {
        let path = format!("/api/rideshare/rides/{}", net::encoded(&id));
        match net::write("POST", &path, json!({ "action": "accept" })).await {
            Ok(()) => {
                toast::success(t.s("ride-claimed", "Ride accepted. Head to the pickup."));
                load(s);
            }
            Err((0, _)) => {
                toast::error(t.s("error-generic", "Something went wrong. Please try again."));
            }
            Err((_, said)) => net::refused(said, t.s("error-action-failed", "Action failed.")),
        }
        s.busy.set(None);
    });
}

fn apply(s: Cockpit) {
    let t = use_t("rideshare");
    if s.submitting.get_untracked() {
        return;
    }
    if s.form[5].with_untracked(|l| l.trim().is_empty()) {
        toast::error(t.s("error-license-required", "Please enter your driver's license number."));
        return;
    }
    let mut body: Body = FIELDS
        .into_iter()
        .zip(s.form)
        .map(|(name, value)| (name.to_owned(), Value::String(value.get_untracked())))
        .collect();
    body.insert("vehicleClass".into(), Value::String(s.class.get_untracked()));
    s.submitting.set(true);
    net::run(async move {
        match net::write("POST", "/api/rideshare/driver", Value::Object(body)).await {
            Ok(()) => {
                toast::success(t.s("application-sent", "Application sent for review."));
                load_driver(s);
            }
            Err((0, _)) => {
                toast::error(t.s("error-generic-retry", "Something went wrong. Please try again."));
            }
            Err((_, said)) => net::refused(said, t.s("error-submit-application", "Could not submit your application.")),
        }
        s.submitting.set(false);
    });
}

/// The cockpit's reads, begun once the driver is approved: the lists every 6 seconds, the earnings once.
fn cockpit(s: Cockpit) {
    load(s);
    set_interval(move || load(s), Duration::from_millis(6000));
    net::run(async move {
        s.earnings.set(net::read::<Earnings>("/api/rideshare/earnings").await.ok());
        s.earnings_loading.set(false);
    });
}

fn choose_class(s: Cockpit, id: &str) {
    s.class.set(id.to_owned());
}

fn run(s: Cockpit, map: Option<String>, host: Element) {
    let approved = Memo::new(move |_| s.driver.with(|d| d.as_ref().is_some_and(|d| d.status == "APPROVED")));
    let begun = Cell::new(false);
    Effect::new(move |_| {
        if approved.get() && !begun.replace(true) {
            cockpit(s);
        }
    });
    let panel = live::panel(s.live, host.clone(), move || load(s));
    // The panel stays up through completion, so the rider can be rated, until it is dismissed.
    let first = Memo::new(move |_| s.driving.with(|r| r.first().map(|r| r.id.clone())));
    Effect::new(move |_| {
        if let Some(id) = first.get()
            && s.live.focus.with_untracked(|f| f.as_ref() != Some(&id))
        {
            s.live.focus.set(Some(id));
        }
    });
    // The wheels turn up from nothing to the amount.
    Effect::new(move |_| {
        let Some(cents) = s.earnings.with(|e| e.as_ref().map(|e| e.earnings_cents)) else { return };
        if motion::motion_still() {
            s.take_home.set(cents);
        } else {
            set_timeout(move || s.take_home.set(cents), Duration::from_millis(80));
        }
    });
    live::map(map, move || s.live.ride.with(Option::is_some));
    let press_panel = panel.clone();
    let typed_panel = panel.clone();
    live::hear(
        &host,
        move |act, value| {
            if press_panel.press(act, value) {
                return;
            }
            match act {
                "online" => toggle_online(s),
                "accept" => accept(s, value.into()),
                "refresh" => load(s),
                "drive-class" => choose_class(s, value),
                _ => {}
            }
        },
        move |name, at, value, input| {
            if typed_panel.typed(name, value.clone()) {
                return;
            }
            if name == "form"
                && let Ok(at) = at.parse::<usize>()
                && at < FIELDS.len()
            {
                // The plate and the licence are written in capitals.
                let value = if at == 4 || at == 5 {
                    let upper = value.to_uppercase();
                    live::rewrite(input, &upper);
                    upper
                } else {
                    value
                };
                s.form[at].set(value);
            }
        },
        move |form| match form {
            "chat" => panel.chat(),
            "apply" => apply(s),
            _ => {}
        },
    );
    // The class tabs: arrows, Home and End move and pick.
    let strip = host.clone();
    listen(&host, "keydown", false, move |event| {
        let on_tab = event.target().and_then(|t| t.dyn_into::<Element>().ok()?.closest("[role=tab]").ok()?).is_some();
        if !on_tab {
            return;
        }
        let now = s.class.get_untracked();
        let at = CLASSES.iter().position(|c| c.id == now).unwrap_or(0);
        let all = CLASSES.len();
        let next = match event.unchecked_ref::<KeyboardEvent>().key().as_str() {
            "ArrowRight" | "ArrowDown" => (at + 1) % all,
            "ArrowLeft" | "ArrowUp" => (at + all - 1) % all,
            "Home" => 0,
            "End" => all - 1,
            _ => return,
        };
        event.prevent_default();
        choose_class(s, CLASSES[next].id);
        if let Some(tab) = dom::find::<Element>(&strip, &format!("#drv-class-{}", CLASSES[next].id)) {
            dom::focus(&tab);
        }
    });
    live::hover(&host, s.live);
}
