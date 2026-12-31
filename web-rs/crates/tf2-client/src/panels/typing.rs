//! What the running game reads of a HUD that is being typed. Half a line, with a quote not closed yet, makes the rest of
//! a file part of one string, and the game would throw the whole panel off the screen until the line is finished. So a
//! file that has more mistakes than when it last read well keeps that version in the game, and the editor says which
//! files are waiting.

use tf2_hud::js::Named;
use tf2_hud::kv::Doc;
use tf2_hud::project::{File, Overlay};

fn mistakes(text: &str) -> usize {
    Doc::read(text).problems.iter().filter(|problem| !problem.warning).count()
}

#[derive(Clone, Debug, Default)]
pub struct Typing {
    /// Each file as it last read well, and how many mistakes it had: Valve's own files are not spotless.
    good: Named<(File, usize)>,
}

impl Typing {
    /// What the game is given, and the files that wait. `base` has the text of the game's own files, for one that is
    /// edited for the first time.
    pub fn take(&mut self, overlay: &Overlay, base: &dyn Fn(&str) -> Option<String>) -> (Overlay, Vec<String>) {
        let (mut out, mut waiting) = (overlay.clone(), Vec::new());
        for (path, file) in overlay.iter() {
            let Some((file, text)) = file.and_then(|file| Some((file, file.as_text()?))) else { continue };
            if !path.to_ascii_lowercase().ends_with(".res") {
                continue;
            }
            let known = self.good.get(path);
            if known.is_some_and(|(good, _)| good == file) {
                continue;
            }
            let errors = mistakes(text);
            let most = known.map_or_else(|| base(path).map(|text| mistakes(&text)), |(_, errors)| Some(*errors));
            if most.is_none_or(|most| errors <= most) {
                self.good.set(&**path, (file.clone(), errors));
                continue;
            }
            waiting.push(path.to_string());
            match known {
                Some((good, _)) => out.set(path, Some(good.clone())),
                None => out.revert(path),
            }
        }
        // A file that was dropped from the HUD is the base's again.
        let gone: Vec<_> =
            self.good.iter().filter(|(path, _)| overlay.get(path).is_none()).map(|(path, _)| path.to_owned()).collect();
        for path in gone {
            self.good.remove(&path);
        }
        (out, waiting)
    }

    /// Another project was opened.
    pub fn forget(&mut self) {
        *self = Self::default();
    }
}
