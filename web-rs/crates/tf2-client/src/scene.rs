//! What the game makes scenes of the HUD's files from (`tf2_hud::scene`), and small things to do with one.

use tf2_hud::cond::Env;
use tf2_hud::language::Tokens;
use tf2_hud::layout::{Rect, Screen};
use tf2_hud::scene::{Context, Op, Panel, Read};
use tf2_hud::scheme::Scheme;

/// The files a HUD is read from, the author's own before the game's, with what is the same for all of them.
#[derive(Clone, Copy)]
pub struct Source<'a> {
    pub read: Read<'a>,
    pub scheme: &'a Scheme,
    pub env: Env,
    pub minmode: bool,
    pub strings: &'a Tokens,
}

impl<'a> Source<'a> {
    pub fn text(&self, path: &str) -> Option<String> {
        (self.read)(path).map(|text| text.into_owned())
    }
    /// `read` is this one's own, or one over it: what it gives may be borrowed for less long than from here.
    pub fn context<'b>(&'b self, read: Read<'b>, screen: Screen) -> Context<'b> {
        Context {
            env: self.env,
            minmode: self.minmode,
            strings: Some(self.strings),
            ..Context::new(read, self.scheme, screen)
        }
    }
    /// What a `#Token` says in the player's language. Anything else is itself; None for a token without words.
    pub fn words(&self, label: &str) -> Option<String> {
        match label.strip_prefix('#') {
            Some(token) => self.strings.get(&token.to_lowercase()).cloned(),
            None => Some(label.to_owned()),
        }
    }
}

pub fn op_rect(op: &mut Op) -> &mut Rect {
    match op {
        Op::Text(op) => &mut op.rect,
        Op::Rect(op) => &mut op.rect,
        Op::Border(op) => &mut op.rect,
        Op::Image(op) => &mut op.rect,
        Op::Dynamic(op) => &mut op.rect,
        Op::Outline(op) => &mut op.rect,
    }
}

/// Moves a panel with all that paints it.
pub fn move_panel(panel: &mut Panel, dx: f64, dy: f64) {
    panel.rect = panel.rect.moved(dx, dy);
    panel.clip = panel.clip.map(|clip| clip.moved(dx, dy));
    for op in &mut panel.ops {
        let rect = op_rect(op);
        *rect = rect.moved(dx, dy);
    }
}
