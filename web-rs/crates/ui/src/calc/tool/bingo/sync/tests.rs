use super::*;
use crate::calc::tool::bingo::keep_caret;

fn start() -> Setup {
    Setup { title: "Trip".into(), text: "Cow\nHorse\nTrain".into(), ..Setup::default() }
}

fn with_text(text: &str) -> Setup {
    Setup { text: text.into(), ..start() }
}

fn merged(mine: &str, theirs: &str) -> String {
    merge(&start(), &with_text(mine), &with_text(theirs)).text
}

#[test]
fn merging_keeps_both_additions_and_either_removal() {
    assert_eq!(merged("Cow\nGoat\nHorse\nTrain", "Cow\nHorse\nTrain\nBus"), "Cow\nGoat\nHorse\nTrain\nBus");
    assert_eq!(merged("Cow\nTrain", "Cow\nHorse\nTrain\nBus"), "Cow\nTrain\nBus");
    assert_eq!(merged("Cow\nHorse\nTrain\nBus", "Horse\nTrain"), "Horse\nTrain\nBus");
    assert_eq!(merged("Cow\nHorse\nTrain", "Train\nBus\nCow"), "Train\nBus\nCow");
    assert_eq!(merged("Cow\nHorse\nTrain\n", "Cow\nHorse\nTrain\nBus"), "Cow\nHorse\nTrain\n\nBus");
    assert!(merged("Cow\n\nHorse\nTrain", "Horse\nTrain").contains('\n'));
    assert_eq!(merged("Cow\nHorse\nTrain\nBus", "Bus\nCow\nHorse\nTrain"), "Bus\nCow\nHorse\nTrain");
}

#[test]
fn merging_settings_one_by_one() {
    let mine = Setup { title: "Mine".into(), cards: 30, ..start() };
    let theirs = Setup { title: "Theirs".into(), accent: "#123456".into(), ..start() };
    let expected = Setup { title: "Mine".into(), cards: 30, accent: "#123456".into(), ..start() };
    assert_eq!(merge(&start(), &mine, &theirs), expected);
}

#[test]
fn the_caret_stays_on_its_line() {
    assert_eq!(keep_caret("Cow\nHorse", "Bus\nCow\nHorse", 6), 10);
    assert_eq!(keep_caret("Cow\nHorse", "Cow\nHorse\nBus", 6), 6);
    assert_eq!(keep_caret("Cow\nHorse", "Cow", 8), 3);
}

/// An account that behaves as the server does: a save names its version and is refused when it is not the last.
struct Account {
    now: Setup,
    version: u32,
    saves: u32,
}

impl Account {
    fn new() -> Self {
        Account { now: saved(&start()), version: 1, saves: 0 }
    }

    fn view(&self, role: &str) -> View {
        View {
            setup: self.now.clone(),
            visibility: "INVITED".into(),
            role: role.into(),
            version: self.version.to_string(),
            tag: format!("{}-{role}", self.version),
            owner: None,
            member: true,
            shared: true,
            hidden: false,
        }
    }

    fn save(&mut self, next: &Setup, base: &str) -> Result<String, u16> {
        if base != self.version.to_string() {
            return Err(409);
        }
        self.saves += 1;
        self.now = saved(next);
        self.version += 1;
        Ok(self.version.to_string())
    }

    /// The browser's push loop.
    fn flush(&mut self, sync: &mut Sync) {
        while let Some((setup, base)) = sync.to_send() {
            match self.save(&setup, &base) {
                Ok(version) => sync.accepted(version),
                Err(status) => {
                    assert_eq!(sync.refused(status), Then::Reread);
                    let view = self.view("editor");
                    if sync.reread(Ok(Some(view))).is_some() {
                        return;
                    }
                }
            }
        }
    }

    fn open(&self, role: &str) -> Sync {
        let mut sync = Sync::new(1000);
        sync.opened(Ok(self.view(role)));
        sync
    }

    fn check(&self, sync: &mut Sync, role: &str) {
        assert!(sync.may_check());
        let version = sync.version().to_owned();
        let answer = (sync.tag() != self.view(role).tag).then(|| self.view(role));
        sync.checked(&version, Ok(answer));
    }
}

#[test]
fn saves_a_moment_after_the_last_change_once() {
    let mut server = Account::new();
    let mut sync = server.open("editor");
    assert_eq!(sync.change(|s| s.title = "A".into()), Some(Timer::Set(1000)));
    sync.change(|s| s.title = "AB".into());
    assert_eq!(sync.saving, Saving::Saving);
    server.flush(&mut sync);
    assert_eq!((server.saves, sync.saving, sync.setup.title.as_str()), (1, Saving::Saved, "AB"));
}

#[test]
fn two_people_who_type_at_once_end_with_one_set() {
    let mut server = Account::new();
    let (mut a, mut b) = (server.open("editor"), server.open("editor"));
    a.change(|s| s.text = "Goat\nCow\nHorse\nTrain".into());
    b.change(|s| {
        s.text = "Cow\nTrain\nBus".into();
        s.cards = 40;
    });
    server.flush(&mut a);
    server.flush(&mut b);
    server.check(&mut a, "editor");
    server.check(&mut b, "editor");
    server.flush(&mut a);
    server.flush(&mut b);
    assert_eq!((server.now.text.as_str(), server.now.cards), ("Goat\nCow\nTrain\nBus", 40));
    assert_eq!(saved(&a.setup).text, server.now.text);
    assert_eq!(saved(&b.setup).text, server.now.text);
    assert_eq!((a.saving, b.saving), (Saving::Saved, Saving::Saved));
}

#[test]
fn a_change_is_kept_through_a_failed_save_and_sent_again() {
    let mut server = Account::new();
    let mut sync = server.open("editor");
    sync.change(|s| s.title = "Later".into());
    assert!(sync.to_send().is_some());
    assert_eq!(sync.refused(0), Then::Retry(3000));
    assert_eq!(sync.saving, Saving::Trying);
    server.flush(&mut sync);
    assert_eq!((sync.saving, sync.setup.title.as_str()), (Saving::Saved, "Later"));
}

#[test]
fn a_set_taken_away_keeps_what_is_on_the_page() {
    let server = Account::new();
    let mut sync = server.open("editor");
    sync.change(|s| s.title = "Mine".into());
    assert!(sync.to_send().is_some());
    assert_eq!(sync.refused(404), Then::Stop);
    assert_eq!((sync.saving, sync.setup.title.as_str()), (Saving::Closed, "Mine"));
    assert_eq!(sync.change(|s| s.title = "Still".into()), None);
}

#[test]
fn a_viewer_follows_the_owner() {
    let mut server = Account::new();
    let (mut owner, mut viewer) = (server.open("editor"), server.open("viewer"));
    owner.change(|s| s.text = "Cow\nBus".into());
    server.flush(&mut owner);
    server.check(&mut viewer, "viewer");
    assert_eq!(saved(&viewer.setup).text, "Cow\nBus");
}

#[test]
fn a_closed_set_is_told_from_one_that_did_not_answer() {
    for (status, expected) in [(404, Status::Missing), (503, Status::Failed)] {
        let mut sync = Sync::new(1000);
        sync.opened(Err(status));
        assert_eq!(sync.status, expected);
    }
}
