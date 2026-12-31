use super::*;

#[test]
fn a_menu_is_opened_and_pressed_through() {
    let local = Local { team: 2, cls: 3, alive: true, ..Local::default() };
    let state = State { local: Some(local), ..State::default() };
    let mut over = Over::default();

    over.impulse(Action::VoiceMenu1, &state);
    assert!(over.flags(&state).menu_open);
    assert!(over.view(&state).into_string().contains("Thanks!"));
    let out = over.impulse(Action::Slot2, &state);
    assert_eq!(out.commands, [HudCommand::Voice { menu: 0, item: 1 }]);
    assert_eq!(over.shown(&state), Menu::None);

    over.impulse(Action::ChangeClass, &state);
    assert!(over.flags(&state).cursor);
    let out = over.update(Msg::Pick(2), &state);
    assert_eq!(out.commands, [HudCommand::Class("soldier".to_owned())]);

    assert!(over.impulse(Action::SayTeam, &state).focus);
    assert!(over.impulse(Action::Taunt, &state).commands.is_empty());
    over.update(Msg::Type(format!(" <b>{}", "x".repeat(200))), &state);
    assert!(!over.view(&state).into_string().contains("<b><"));
    let out = over.update(Msg::Send, &state);
    let [HudCommand::Chat { text, team_only: true }] = &out.commands[..] else { panic!("{out:?}") };
    assert_eq!((text.len(), over.shown(&state)), (CHAT_MAX_LENGTH - 1, Menu::None));
}
