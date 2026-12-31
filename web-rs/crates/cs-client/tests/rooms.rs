//! Two pages in one room, with a hub and a browser made up between them: who comes in, who is sent away and does not
//! come back, and a match that goes on at the other when its host leaves.

use cs_client::client::{CsClient, Look, Room, Session};
use serde_json::{Value, json};
use source_play::client::Client;
use source_play::files::Memory;
use source_play::online::{Heard, Wire};
use source_play::runtime::Runtime;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use tf2_client::Game;
use tf2_client::settings::Settings;
use tf2_net::direct::{Act, Event};
use tf2_net::link::Channel;
use tf2_net::load::{Phase, Trouble};

const CODE: &str = "ABC234";
const PEER: &str = "peerpeerpeer";

/// The room of the bots' tests with Counter-Strike's spawns, as a published map.
fn files() -> HashMap<String, Vec<u8>> {
    let here = env!("CARGO_MANIFEST_DIR");
    let read = |path: &str| std::fs::read(format!("{here}/../{path}")).unwrap();
    let mut bsp = read("source-bots/tests/fixtures/live0.bsp");
    let word = |at: usize| u32::from_le_bytes(bsp[at..at + 4].try_into().unwrap()) as usize;
    let text = String::from_utf8(bsp[word(8)..word(8) + word(12)].to_vec()).unwrap();
    let ours = |one: &str| {
        let side = if one.contains("\"TeamNum\" \"2\"") { "terrorist" } else { "counterterrorist" };
        one.replace("info_player_teamspawn", &format!("info_player_{side}"))
    };
    let entities: String = text.split_inclusive('}').map(ours).collect();
    let at = bsp.len().next_multiple_of(4);
    bsp.resize(at, 0);
    bsp.extend(entities.as_bytes());
    bsp[8..12].copy_from_slice(&(at as u32).to_le_bytes());
    bsp[12..16].copy_from_slice(&(entities.len() as u32).to_le_bytes());
    let name = format!("maps/{}", "a".repeat(64));
    let manifest = json!({
        "v": 1, "game": "csgo", "map": "de_dust2", "bsp": format!("{name}.bsp"), "bspBytes": bsp.len(),
        "lighting": "ldr", "materials": {}, "textures": {}, "sky": null, "props": {}, "hulls": null, "nav": null
    });
    let entry = json!({ "title": "Dust II", "mode": "de", "bytes": 1, "manifest": format!("{name}.json") });
    HashMap::from([
        ("maps/index.json".into(), json!({ "v": 1, "maps": { "de_dust2": entry } }).to_string().into_bytes()),
        (format!("{name}.json"), manifest.to_string().into_bytes()),
        (format!("{name}.bsp"), bsp),
        ("ui/index.json".into(), br#"{"v":1,"weapons":"weapons.json"}"#.to_vec()),
        ("ui/weapons.json".into(), read("source-cs/tests/fixtures/weapons.json")),
        ("mdl/index.json".into(), b"{}".to_vec()),
    ])
}

struct Page {
    client: CsClient,
    wire: Rc<RefCell<Wire>>,
}

impl Page {
    fn open(session: Session) -> Self {
        let wire = Rc::new(RefCell::new(Wire { up: true, ..Wire::default() }));
        let device = tf2_client::quality::Device { webgl2: true, pixel_ratio: 1.0, ..Default::default() };
        let runtime = Runtime::new(Game::Csgo, Settings::usual(Game::Csgo), &device);
        let files = Box::new(Memory::new(files()));
        let look: Rc<RefCell<Look>> = Rc::default();
        let mut client = CsClient::over(session, look, wire.clone(), runtime, files, None);
        client.start();
        Self { client, wire }
    }
    fn hears(&self, event: &str, data: &Value) {
        self.wire.borrow_mut().hear(Heard::Event(event.into(), data.to_string()), true);
    }
}

struct Net {
    host: Page,
    member: Page,
    now: f64,
    /// What the hub was told of, by its last word.
    told: Vec<String>,
    refused: bool,
}

impl Net {
    fn new() -> Self {
        let room = Room {
            map: "de_dust2".into(),
            mode: "de".into(),
            name: "Ada’s server".into(),
            players: 10,
            bots: 8,
            difficulty: 1,
            player: "Ada".into(),
        };
        let host = Page::open(Session::Host(room));
        let mut it = Self { host, member: Self::join(), now: 0.0, told: Vec::new(), refused: false };
        // The room has to be there before anybody asks for it.
        it.run(20);
        assert_eq!(it.told.pop().as_deref(), Some("host"));
        it.member = Self::join();
        it.run(600);
        it
    }
    fn join() -> Page {
        Page::open(Session::Join { code: CODE.into(), player: "Bob".into() })
    }

    fn run(&mut self, frames: usize) {
        for _ in 0..frames {
            self.now += 10.0;
            self.host.client.frame(self.now);
            self.member.client.frame(self.now);
            self.hub(true);
            self.hub(false);
            self.browser(true);
            self.browser(false);
        }
    }

    fn hub(&mut self, of_host: bool) {
        let (from, to) = if of_host { (&self.host, &self.member) } else { (&self.member, &self.host) };
        let asks = std::mem::take(&mut from.wire.borrow_mut().asks);
        for ask in asks {
            let mut data: Value = serde_json::from_str(&ask.data).unwrap();
            let word = ask.event.rsplit(':').next().unwrap();
            self.told.push(word.to_owned());
            match word {
                "host" => from.hears("tf2:p2p:hosted", &hosted("Ada", "u-ada")),
                "join" => {
                    let who =
                        json!({ "code": CODE, "peerId": PEER, "userId": "u-bob", "name": "Bob", "canHost": true });
                    to.hears("tf2:p2p:join-request", &who);
                }
                "admit" if data["accept"] == true => to.hears(
                    "tf2:p2p:admitted",
                    &json!({
                        "code": CODE, "peerId": PEER, "host": "Ada", "game": "csgo", "map": "de_dust2", "mode": "de",
                        "name": "Ada’s server", "maxPlayers": 10
                    }),
                ),
                "admit" => {
                    self.refused = true;
                    to.hears("tf2:p2p:closed", &json!({ "code": CODE, "reason": data["reason"] }));
                }
                "signal" => {
                    data["code"] = CODE.into();
                    data["from"] = if of_host { "host".into() } else { PEER.into() };
                    to.hears(ask.event, &data);
                }
                _ => {}
            }
        }
    }

    /// A connection opens as soon as both have described themselves, and what one sends the other gets.
    fn browser(&mut self, of_host: bool) {
        let (from, to) = if of_host { (&mut self.host, &mut self.member) } else { (&mut self.member, &mut self.host) };
        let Some(own) = from.client.online() else { return };
        for (conn, act) in std::mem::take(&mut own.rtc.acts) {
            let say = |event| own.rtc.heard.borrow_mut().push((conn, event));
            let mut other = |event| {
                if let Some(other) = to.client.online() {
                    other.rtc.heard.borrow_mut().push((conn, event));
                }
            };
            match act {
                Act::Dial { offer: true, .. } => say(Event::Described("offer".into())),
                Act::Remote(..) => say(Event::RemoteSet),
                Act::Answer => {
                    say(Event::Described("answer".into()));
                    for channel in [Channel::Unreliable, Channel::Reliable] {
                        say(Event::Opened(channel));
                        other(Event::Opened(channel));
                    }
                }
                Act::AskKind => say(Event::Kind { relayed: false }),
                Act::Send(channel, data) => other(Event::Message(channel, data)),
                Act::Dial { .. } | Act::Candidate(_) | Act::CloseChannels | Act::Close => {}
            }
        }
    }
}

fn hosted(name: &str, id: &str) -> Value {
    json!({
        "code": CODE, "token": "t".repeat(24), "hostName": name, "hostUserId": id, "resumed": false,
        "relay": { "maxPeers": 0, "bytesPerSec": 0 }
    })
}

#[test]
fn a_member_plays_and_whoever_is_sent_away_stays_away() {
    let mut net = Net::new();
    assert_eq!(net.member.client.phase(), Phase::Running, "{:?} {:?}", net.told, net.member.client.error());
    let seen = net.member.client.net();
    assert!(seen.alive() && seen.snap.roster.len() == 10, "{} in the match", seen.snap.roster.len());
    assert!(seen.prediction.is_some());
    // Only the host has a door: a member has none to send anybody through.
    assert!(net.member.client.online().unwrap().host().is_none());
    let mut out = Vec::new();
    let now = net.now;
    let host = net.host.client.online().unwrap();
    let bob = host.host().unwrap().seats()[0].player_id;
    host.host().unwrap().kick(bob, now, &mut out);
    for one in out {
        if let tf2_net::host::Out::Net(net) = one {
            host.carry(net);
        }
    }
    net.run(50);
    assert_eq!(net.member.client.error().unwrap().code, Trouble::Kicked);
    net.member = Net::join();
    net.run(100);
    assert!(net.refused && net.member.client.phase() == Phase::Error);
}

#[test]
fn the_match_goes_on_when_its_host_leaves() {
    let mut net = Net::new();
    net.run(300);
    let tick = net.member.client.net().snap.ack_tick();
    net.host.client.stop();
    net.hub(true);
    net.browser(true);
    assert!(net.told.iter().any(|word| word == "successor") && net.told.last().unwrap() == "close");
    net.run(20);
    let promoted = json!({ "hosted": hosted("Bob", "u-bob"), "previousHost": "Ada" });
    net.member.hears("tf2:p2p:promoted", &promoted);
    net.run(300);
    let client = &mut net.member.client;
    assert_eq!(client.phase(), Phase::Running, "{:?}", client.error());
    assert!(client.game().is_some() && client.online().unwrap().host().is_some());
    assert!(client.net().alive() || client.net().snap.roster.len() == 10);
    assert!(client.net().snap.ack_tick() > tick);
    // Ada's seat waits for Ada.
    assert_eq!(client.online().unwrap().host().unwrap().seats()[0].user_id, "u-ada");
}
