//! What the screens say, by the keys of `c-keelsong`.

use kit::T;

use super::scene::Exhibit;
use crate::engine::config::Upgrade;
use crate::engine::view::{Danger, MarkKind, Prompt};
use crate::engine::world::{Event, What, Why};

type Two = (&'static str, &'static str);

/// What is said of an event, and in what tone. None for what is only heard, or is no news to this player.
pub fn event(t: T, e: &Event, mine: bool, alone: bool) -> Option<(String, &'static str)> {
    let name = e.named();
    let named = |key: &str, english: &'static str| t.with(key, english, &[("name", &name)]).into_owned();
    let said = match e.e {
        What::Join if alone => return None,
        What::Join => (named("joined", "{{name}} joined the crew"), "plain"),
        What::Leave => (named("left", "{{name}} left"), "plain"),
        What::Bank => {
            let salt = e.salt.unwrap_or_default() as i64;
            (t.count("banked", "{{count}} salt banked", "{{count}} salt banked", salt).into_owned(), "good")
        }
        What::Dew if mine => (t.s("drank", "Dew collected. Water restored").into(), "good"),
        What::Swallowed if mine => {
            const TOOK: &str = "The keelback took you. {{count}} salt lost";
            (t.count("you-swallowed", TOOK, TOOK, e.lost.unwrap_or_default() as i64).into_owned(), "bad")
        }
        What::Swallowed => (named("mate-swallowed", "The keelback took {{name}}"), "bad"),
        What::Thirst if mine => (t.s("you-thirst", "Your water ran out").into(), "bad"),
        What::Thirst => (named("mate-thirst", "{{name}} ran out of water"), "bad"),
        What::Squall if mine => (t.s("you-squall", "The glass squall cut you down").into(), "bad"),
        What::Squall => (named("mate-squall", "The squall took {{name}}"), "bad"),
        What::RakeLost => (t.s("rake-lost", "The rake was swallowed. A new one is being built").into(), "bad"),
        What::RakeBack => (t.s("rake-back", "A new rake is ready at the outpost").into(), "plain"),
        What::SquallSoon => (t.s("squall-soon", "Glass squall in 25 seconds. Find coral").into(), "bad"),
        What::Lantern => (t.s("lantern-lit", "The great lantern is lit. Expedition complete").into(), "good"),
        What::Built => (named("built", "{{name}} built an upgrade for the crew"), "good"),
        What::Denied if mine && e.why == Some(Why::Full) => (t.s("satchel-full", "Satchel full").into(), "plain"),
        What::Denied if mine => (t.s("not-enough", "Not enough banked salt").into(), "plain"),
        _ => return None,
    };
    Some(said)
}

pub fn exhibit(t: T, which: Exhibit) -> Two {
    match which {
        Exhibit::Keelback => (
            t.s("g-keelback", "Keelback"),
            t.s("g-keelback-text", "Ninety metres of plate with a skull like a ship’s bow. It swims under open sand, steers by sound and cannot dig through coral. Fins on the surface mean it has heard you."),
        ),
        Exhibit::Moth => (
            t.s("g-moth", "Mothwing"),
            t.s("g-moth-text", "A two-seat skiff hung under four beating cloth wings. Sunlight and the outpost charge it. It is silent above nine metres and strong enough to sling a rake."),
        ),
        Exhibit::Rake => (
            t.s("g-rake", "Rake"),
            t.s("g-rake-text", "Drop it by a bloom and it combs salt faster than any diver, for as long as you dare. Nothing on the sand is louder. Lift it out before the fins arrive."),
        ),
        Exhibit::Diver => (
            t.s("g-diver", "Salt diver"),
            t.s("g-diver-text", "Brass helmet, waxed coat, sixty measures of salt at most. Footsteps carry through sand. Walk softly or stay on coral."),
        ),
        Exhibit::Bloom => (
            t.s("g-bloom", "Salt bloom"),
            t.s("g-bloom-text", "What the sea left behind. The needles hum in a chord you can follow by ear, and cutting them makes the ground ring."),
        ),
        Exhibit::Buoy => (
            t.s("g-buoy", "Bell buoy"),
            t.s("g-buoy-text", "Rings for twenty-six seconds, louder than a rake. Set it far from your crew and the keelback will go there first."),
        ),
    }
}

pub fn keys(t: T) -> [Two; 8] {
    [
        ("W A S D", t.s("k-move", "Move. In a moth, W flies where you look")),
        ("Shift", t.s("k-run", "Run (loud), or fly faster")),
        ("C", t.s("k-sneak", "Walk softly, or sink")),
        ("Space", t.s("k-up", "Jump, or climb")),
        ("F", t.s("k-cut", "Hold to cut salt. The mouse button works too")),
        ("E", t.s("k-use", "Board, step out, drink, empty the rake")),
        ("G", t.s("k-hook", "Hook or drop the rake from a moth")),
        ("B", t.s("k-buoy", "Set a bell buoy to draw the keelback away")),
    ]
}

/// The key, and what it does here.
pub fn prompt(t: T, prompt: Prompt) -> Two {
    match prompt {
        Prompt::Cut => ("F", t.s("p-cut", "Hold to cut salt")),
        Prompt::Full => ("", t.s("p-full", "Satchel full. Bank it at the outpost")),
        Prompt::Board => ("E", t.s("p-board", "Board the mothwing")),
        Prompt::Ride => ("E", t.s("p-ride", "Ride along")),
        Prompt::Empty => ("E", t.s("p-empty", "Empty the rake")),
        Prompt::Dew => ("E", t.s("p-dew", "Drink the dew")),
        Prompt::Takeoff => ("Space", t.s("p-takeoff", "Take off. E to step out")),
        Prompt::Land => ("C", t.s("p-land", "Sink to land")),
        Prompt::Hook => ("G", t.s("p-hook", "Hook the rake")),
        Prompt::Drop => ("G", t.s("p-drop", "Drop the rake here")),
        Prompt::Dead => ("", t.s("p-dead", "Charge spent. Gliding down")),
    }
}

pub fn danger(t: T, mood: Danger) -> &'static str {
    match mood {
        Danger::Calm => t.s("m-calm", "Sand is quiet"),
        Danger::Listening => t.s("m-listening", "Something is listening"),
        Danger::Hunting => t.s("m-hunting", "Keelback hunting"),
        Danger::Under => t.s("m-under", "It is under you"),
        Danger::Breach => t.s("m-breach", "Breach"),
    }
}

pub fn mark(t: T, kind: MarkKind) -> &'static str {
    match kind {
        MarkKind::Home => t.s("mk-home", "Outpost"),
        MarkKind::Bloom => t.s("mk-bloom", "Salt bloom"),
        MarkKind::Keel => t.s("mk-keel", "Keelback"),
        MarkKind::Rake => t.s("mk-rake", "Rake"),
        MarkKind::Moth => t.s("mk-moth", "Mothwing"),
        MarkKind::Mate => t.s("mk-mate", "Crewmate"),
    }
}

pub fn upgrade(t: T, id: Upgrade) -> Two {
    match id {
        Upgrade::Cutter => (t.s("u-cutter", "Felted cutter"), t.s("u-cutter-text", "Cutting is half as loud")),
        Upgrade::Flask => (t.s("u-flask", "Deep flask"), t.s("u-flask-text", "Carry 60% more water")),
        Upgrade::Wings => (t.s("u-wings", "Storm wings"), t.s("u-wings-text", "Faster, and steady in a squall")),
    }
}
