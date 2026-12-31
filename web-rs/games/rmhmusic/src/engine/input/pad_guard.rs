//! `lib/rmhmusic/learn/input/pad-guard.ts`: the tap pad is Start before and after a run and Tap during it; a finger
//! still down as it turns into Start must not start another run when it lifts.

#[derive(Clone, Copy, Debug, Default)]
pub struct PadGuard {
    held: bool,
    swallow: bool,
}

impl PadGuard {
    pub fn press(&mut self) {
        self.held = true;
    }
    pub fn release(&mut self) {
        self.held = false;
    }
    /// The pad has just become Start.
    pub fn to_start(&mut self) {
        self.swallow |= self.held;
    }
    /// Whether a click on Start starts a run: false once if a tap was held as it appeared.
    pub fn allow_click(&mut self) -> bool {
        !std::mem::take(&mut self.swallow)
    }
    /// Forgets a pending swallow (a timer shortly after a release).
    pub fn settle(&mut self) {
        self.swallow = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swallows_one_click_after_a_held_tap() {
        let mut g = PadGuard::default();
        assert!(g.allow_click());
        g.press();
        g.to_start();
        g.release();
        assert!(!g.allow_click());
        assert!(g.allow_click());
        g.press();
        g.release();
        g.to_start();
        assert!(g.allow_click());
        g.press();
        g.to_start();
        g.release();
        g.settle();
        assert!(g.allow_click());
    }
}
