//! A game of a square that walks, on a canvas and on a hub: what of the kit no game has used yet. It is never on the
//! site; `testing/e2e/games-kit.mjs` plays it.

use kit::cx::{Cx, Hands, Live, Start};
use kit::{Game, Html, act, html};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Join,
    Leave,
    Say,
    #[serde(skip)]
    Heard(Live),
}

#[derive(Serialize, Deserialize)]
struct Said {
    word: String,
}

pub struct Proof {
    x: f64,
    was: f64,
    hands: Hands,
    log: Vec<String>,
}

impl Game for Proof {
    const ID: &'static str = "kit-proof";
    const NAME: &'static str = "Proof";
    const CANVAS: bool = true;
    type Msg = Msg;

    fn new(_: &Start, cx: &mut Cx<Msg>) -> Self {
        Self { x: 20.0, was: cx.now, hands: Hands::default(), log: Vec::new() }
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Join => cx.join("/socket/", Msg::Heard),
            Msg::Leave => cx.leave(),
            Msg::Say => cx.emit("say", &Said { word: "a \"word\", ]".into() }),
            Msg::Heard(Live::Event(name, data)) => {
                let word = kit::json::read::<Said>(&data).map_or(data, |said| said.word);
                self.log.push(format!("{name}: {word}"));
            }
            Msg::Heard(other) => self.log.push(format!("{other:?}")),
        }
    }

    fn view(&self) -> Html {
        html! {
            main {
                canvas data-canvas="" aria-label="A square that walks" style="display:block;width:300px;height:100px" {}
                @for (msg, name) in [(Msg::Join, "Join"), (Msg::Leave, "Leave"), (Msg::Say, "Say")] {
                    button type="button" data-do=(act(&msg)) { (name) }
                }
                ol { @for line in &self.log { li { (line) } } }
            }
        }
    }

    fn moving(&self) -> bool {
        true
    }
    fn playing(&self) -> bool {
        true
    }

    fn frame(&mut self, cx: &mut Cx<Msg>) {
        let secs = (cx.now - self.was) / 1000.0;
        self.was = cx.now;
        let way = f64::from(u8::from(cx.hands.holds("KeyD"))) - f64::from(u8::from(cx.hands.holds("KeyA")));
        self.x = (self.x + way * 100.0 * secs).clamp(10.0, 290.0);
        self.hands = cx.hands.clone();
    }

    #[cfg(target_arch = "wasm32")]
    fn draw(&mut self, on: &kit::browser::Canvas) {
        let Some(pen) = on.flat() else { return };
        pen.set_fill_style_str("#00ff00");
        pen.fill_rect(self.x - 10.0, 40.0, 20.0, 20.0);
        if let (Some((x, y)), true) = (self.hands.at, self.hands.down) {
            pen.set_fill_style_str("#ff0000");
            pen.fill_rect(x - 2.0, y - 2.0, 4.0, 4.0);
        }
    }
}

kit::page!(Proof);

#[cfg(test)]
mod tests {
    use super::*;
    use kit::headless::Stage;

    #[test]
    fn held_keys_and_the_hub_without_a_browser() {
        let mut stage = Stage::<Proof>::new(Start::default());
        stage.hands.keys.push("KeyD".into());
        stage.wait(100.0);
        stage.frame();
        assert!((stage.game.x - 30.0).abs() < 1e-9);
        stage.press(&Msg::Join);
        assert_eq!(stage.joined.as_deref(), Some("/socket/"));
        stage.hear(Live::Event("said".into(), r#"{"word":"hello"}"#.into()));
        stage.press(&Msg::Say);
        assert!(stage.html.contains("said: hello"));
        assert_eq!(stage.emitted, [("say".to_owned(), r#"{"word":"a \"word\", ]"}"#.to_owned())]);
        stage.press(&Msg::Leave);
        assert!(stage.joined.is_none());
    }
}
