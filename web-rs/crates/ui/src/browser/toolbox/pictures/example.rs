//! A file to try a tool with, made here: a drawn picture, or for the clipper eight seconds of notes. Nothing is fetched.

use leptos::prelude::*;
use wasm_bindgen::JsValue;
use web_sys::File;

use super::super::kit::{self, call, construct, get, global, object};
use super::{App, Which, resolved};

fn file(parts: &JsValue, name: &str, mime: &str) -> Option<File> {
    let parts = js_sys::Array::of1(parts);
    let made = construct(&global("File")?, &[parts.into(), name.into(), object(&[("type", mime)])])?;
    wasm_bindgen::JsCast::dyn_into(made).ok()
}

/// A picture with flat shapes and a gradient: something to crop, shrink and convert.
async fn picture() -> Option<File> {
    let canvas: JsValue = document().create_element("canvas").ok()?.into();
    kit::set(&canvas, "width", &1600.into());
    kit::set(&canvas, "height", &1000.into());
    let ctx = call(&canvas, "getContext", &["2d".into()])?;
    let paint = |colour: &JsValue, x: u32, y: u32, w: u32, h: u32| {
        kit::set(&ctx, "fillStyle", colour);
        let _ = call(&ctx, "fillRect", &[x.into(), y.into(), w.into(), h.into()]);
    };
    let sky = call(&ctx, "createLinearGradient", &[0.into(), 0.into(), 0.into(), 1000.into()])?;
    for (stop, colour) in [(0.0, "#1f3b73"), (0.6, "#e8825a"), (1.0, "#f4d58d")] {
        let _ = call(&sky, "addColorStop", &[stop.into(), colour.into()]);
    }
    paint(&sky, 0, 0, 1600, 1000);
    let _ = call(&ctx, "beginPath", &[]);
    let _ = call(&ctx, "arc", &[1120.into(), 420.into(), 150.into(), 0.into(), std::f64::consts::TAU.into()]);
    kit::set(&ctx, "fillStyle", &"#fff1c9".into());
    let _ = call(&ctx, "fill", &[]);
    for (colour, peaks, base) in [
        ("#3d2b56", [(0, 760), (420, 520), (900, 790), (1600, 600)], 1000),
        ("#191528", [(0, 900), (600, 700), (1100, 930), (1600, 800)], 1000),
    ] {
        let _ = call(&ctx, "beginPath", &[]);
        let _ = call(&ctx, "moveTo", &[0.into(), base.into()]);
        for (x, y) in peaks {
            let _ = call(&ctx, "lineTo", &[x.into(), y.into()]);
        }
        let _ = call(&ctx, "lineTo", &[1600.into(), base.into()]);
        kit::set(&ctx, "fillStyle", &colour.into());
        let _ = call(&ctx, "fill", &[]);
    }
    let promise = js_sys::Promise::new(&mut |done, _| {
        let _ = call(&canvas, "toBlob", &[done.into(), "image/png".into()]);
    });
    let blob = resolved(Some(promise.into())).await?;
    get(&blob, "size").as_f64().filter(|n| *n > 0.0)?;
    file(&blob, "example.png", "image/png")
}

/// Eight notes of a second each, 16-bit mono.
fn notes() -> Option<File> {
    const RATE: u32 = 22_050;
    let pitches = [261.63, 293.66, 329.63, 392.0, 440.0, 392.0, 329.63, 261.63];
    let data = RATE * 2 * pitches.len() as u32;
    let mut wav = b"RIFF".to_vec();
    wav.extend((36 + data).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    for word in [16u32, 0x0001_0001, RATE, RATE * 2, 0x0010_0002] {
        wav.extend(word.to_le_bytes());
    }
    wav.extend(b"data");
    wav.extend(data.to_le_bytes());
    for pitch in pitches {
        for i in 0..RATE {
            let at = f64::from(i) / f64::from(RATE);
            // Each note fades in and out, so they do not click into one another.
            let envelope = (at * 20.0).min((1.0 - at) * 5.0).clamp(0.0, 1.0);
            let sample = (at * pitch * std::f64::consts::TAU).sin() * envelope * 6000.0;
            wav.extend((sample as i16).to_le_bytes());
        }
    }
    file(&js_sys::Uint8Array::from(wav.as_slice()), "example.wav", "audio/wav")
}

pub(super) fn try_one(app: &App) {
    let app = app.clone();
    leptos::task::spawn_local(async move {
        let made = if app.which == Which::Clip { notes() } else { picture().await };
        if let Some(made) = made {
            app.add(vec![made]);
        }
    });
}
