//! The way into a match (`compare/flow.ts`).

mod common;

use common::{at, compare, json, list, said, screen, text, usual};
use serde_json::{Value, json};
use tf2_flow::dashboard::Dashboard;
use tf2_flow::flow::{self, Action, CASUAL, Flow, Kind};
use tf2_flow::maps::{self, Mode};

fn action(ask: &Value) -> Action {
    let mode = || Mode::read(text(&ask["mode"]));
    let index = || at(&ask["index"]);
    match text(&ask["kind"]) {
        "find" => Action::Find,
        "open" if ask["panel"] == "casual" => Action::Casual,
        "open" => Action::MvmModes,
        "mvm-mode" => Action::MvmMode(ask["mannUp"] == true),
        "mvm-step" => Action::Missions(ask["step"] == "missions"),
        "tour" => Action::Tour(index()),
        "mission" => Action::Mission(index()),
        "mode" => Action::Mode(mode()),
        "map" => Action::Map(maps::find(text(&ask["map"])).unwrap().name),
        "late" => Action::Late,
        "unfold" => Action::Unfold(mode().unwrap()),
        "scroll" => Action::Scroll(ask["to"].as_f64().unwrap()),
        "save-maps" => Action::SaveMaps,
        "restore-maps" => Action::RestoreMaps,
        "help" => Action::Help(ask["index"].as_u64().map(|at| at as usize)),
        "queue" => Action::Queue(if ask["match"] == "mvm" { Kind::Mvm } else { Kind::Casual }),
        "leave-queue" => Action::LeaveQueue,
        "join" => Action::Join,
        "close" => Action::Close,
        "return" => Action::Return,
        "started" => Action::Started,
        "tick" => Action::Tick,
        other => panic!("{other}"),
    }
}

fn state(flow: &Flow) -> Value {
    let mut out = json(flow);
    out["mvm"]["step"] = json!(if flow.mvm.at_missions { "missions" } else { "tour" });
    out["open"] = CASUAL.iter().filter(|mode| flow.open.contains(mode)).map(|mode| json!(mode.word())).collect();
    out["can"] = json!([flow.can_queue(Kind::Casual), flow.can_queue(Kind::Mvm)]);
    out["on"] = CASUAL.iter().map(|mode| json!(flow.is_on(Some(*mode)))).collect();
    out["waits"] = json!(flow.waits());
    out
}

#[test]
fn the_dashboard_is_the_typescripts() {
    compare("flow", |ask| {
        let mut flow = Flow::default();
        for step in list(&ask["steps"]) {
            flow.step(action(&step[0]), step[1].as_f64().unwrap());
        }
        let (in_game, bare) = (ask["inGame"] == true, ask["bare"] == true);
        let now = ask["now"].as_f64().unwrap();
        let made = Dashboard { common: screen(ask), flow: &flow, now, in_game, bare }.make();
        json!({ "flow": state(&flow), "made": said(&made) })
    });
}

/// From "Find a Game" into a match, on the screens' own buttons.
#[test]
fn a_queue_ends_in_a_match() {
    let press = |flow: &mut Flow, wanted: Action, now: f64| {
        let made = Dashboard { common: usual(), flow, now, in_game: false, bare: false }.make();
        let has = made.targets.iter().any(|target| target.action == tf2_flow::Action::Flow(wanted));
        assert!(has, "{wanted:?}");
        flow.step(wanted, now);
    };
    let mut flow = Flow::default();
    press(&mut flow, Action::Find, 0.0);
    press(&mut flow, Action::Casual, 0.0);
    press(&mut flow, Action::Queue(Kind::Casual), 5.0);
    let mut now = 5.0;
    for wait in [flow::QUEUE_SECONDS, flow::AUTO_JOIN_SECONDS, flow::JOINING_SECONDS] {
        flow.step(Action::Tick, now + wait - 0.1);
        assert!(flow.ready.is_none() && flow.waits());
        now += wait;
        flow.step(Action::Tick, now);
    }
    assert_eq!(flow.ready, Some(Kind::Casual));
    assert!(!flow.waits());
}
