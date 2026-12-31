//! Generated once from `components/rmh-pmc/capabilities.ts`: the five umbrellas and their units.

use super::media::{self, Media};
use crate::i18n::use_t;

pub struct Unit {
    pub id: &'static str,
    pub name: &'static str,
    pub line: &'static str,
    pub body: &'static str,
    pub media: Media,
}

pub struct Umbrella {
    pub id: &'static str,
    pub name: &'static str,
    pub owner: Option<&'static str>,
    pub catchphrase: &'static str,
    pub summary: &'static str,
    pub media: Media,
    pub units: Vec<Unit>,
}

pub const IDS: [&str; 5] =
    ["special-operations", "intelligence", "influence", "protective-services", "sovereign-solutions"];

/// `umbrellaName`.
pub fn name(id: &str) -> &'static str {
    let t = use_t("c-rmh-pmc");
    match id {
        "special-operations" => t.s("umbrella-special-operations", "Special Operations"),
        "intelligence" => t.s("umbrella-intelligence", "Intelligence"),
        "influence" => t.s("umbrella-influence", "Influence"),
        "protective-services" => t.s("umbrella-protective-services", "Protective Services"),
        _ => t.s("umbrella-sovereign-solutions", "Sovereign Solutions"),
    }
}

pub fn all() -> Vec<Umbrella> {
    IDS.iter().filter_map(|id| one(id)).collect()
}

pub fn one(id: &str) -> Option<Umbrella> {
    Some(match id {
        "special-operations" => special_operations(),
        "intelligence" => intelligence(),
        "influence" => influence(),
        "protective-services" => protective_services(),
        "sovereign-solutions" => sovereign_solutions(),
        _ => return None,
    })
}

fn special_operations() -> Umbrella {
    let t = use_t("c-rmh-pmc");
    Umbrella {
        id: "special-operations",
        name: name("special-operations"),
        owner: Some(t.s("so-owner-v2", "Special Operations Command")),
        catchphrase: t.s("so-catchphrase", "Decisive by design."),
        summary: t.s("so-summary-v4", "Special Operations Command fields five units, each built for one kind of problem: the door, the hostage, the cell, the flight and the quay. Every operator is a warrior."),
        media: media::um_special_operations(),
        units: vec![
            Unit {
                id: "blade",
                name: t.s("so-1-name-v3", "1st Special Operations Group (Blade)"),
                line: t.s("so-1-line", "Direct Action"),
                body: t.s("so-1-body-v4", "The 1st Special Operations Group (Blade) is our premier direct action group: raids, high-risk entries and the seizure of defended buildings. It clears a building floor by floor, on the clock, and hands it back empty. Blade has never knocked."),
                media: media::u_blade(),
            },
            Unit {
                id: "lantern-recovery-group",
                name: t.s("so-2-name-v2", "Lantern Recovery Group"),
                line: t.s("so-2-line", "Hostage Rescue & Recovery"),
                body: t.s("so-2-body-v5", "Like a lantern through the dark, the Lantern Recovery Group finds the people nobody else can reach and brings them home. It rehearses the room, enters it and returns every hostage by the door they came in. The count going out matches the count coming in. We check it twice."),
                media: media::u_lantern_recovery_group(),
            },
            Unit {
                id: "blackthorn-detachment",
                name: t.s("so-3-name-v2", "Blackthorn Detachment"),
                line: t.s("so-3-line", "Counterterrorism"),
                body: t.s("so-3-body-v4", "Like the thorn in the hedge that nobody sees until it is too late, the Blackthorn Detachment is our counterterrorism force. It finds the cell, fixes it and ends it, from addresses the Department of Internal Intelligence supplies. Its acceptable outcomes number one."),
                media: media::u_blackthorn_detachment(),
            },
            Unit {
                id: "nightjar-aviation-squadron",
                name: t.s("so-4-name-v2", "Nightjar Aviation Squadron"),
                line: t.s("so-4-line", "Aviation"),
                body: t.s("so-4-body-v4", "Like the nightjar that hunts after dark, the Nightjar Aviation Squadron flies the other four units in at night, low and ahead of schedule, and flies them home. It inserts assault teams and recovers casualties. The altitude is classified."),
                media: media::u_nightjar_aviation_squadron(),
            },
            Unit {
                id: "undertow-raiding-flotilla",
                name: t.s("so-5-name-v2", "Undertow Raiding Flotilla"),
                line: t.s("so-5-line", "Maritime"),
                body: t.s("so-5-body-v5", "Like the undertow beneath a calm harbour, the Undertow Raiding Flotilla takes ships, quays and coastline from the water. It boards vessels under way, secures ports and puts teams ashore unseen. Its sailors swim to work. The press has asked why."),
                media: media::u_undertow_raiding_flotilla(),
            },
        ],
    }
}

fn intelligence() -> Umbrella {
    let t = use_t("c-rmh-pmc");
    Umbrella {
        id: "intelligence",
        name: name("intelligence"),
        owner: Some(t.s("intel-owner", "Department of Internal Intelligence")),
        catchphrase: t.s("intel-catchphrase", "Total awareness."),
        summary: t.s("intel-summary-v4", "The Department of Internal Intelligence reads your movement, communications and property records, and hands over locations. It hands them over the same day, without a committee or a memo."),
        media: media::um_intelligence(),
        units: vec![
            Unit {
                id: "special-reconnaissance",
                name: t.s("intel-recon-name", "Special Reconnaissance"),
                line: t.s("intel-recon-line-v2", "Watching since before you moved in."),
                body: t.s("intel-recon-body-v3", "Special Reconnaissance is the Department of Internal Intelligence’s covert observation force. Small teams watch buildings, routes and people, then report to the units that need it. The binder it fills is chained to a desk."),
                media: media::u_special_reconnaissance(),
            },
            Unit {
                id: "all-source-analysis",
                name: t.s("intel-analysis-name", "All-source Analysis"),
                line: t.s("intel-analysis-line-v2", "Every source agrees with us."),
                body: t.s("intel-analysis-body-v3", "All-source Analysis is the Department of Internal Intelligence’s fusion cell. It takes reporting from every source, tests it and issues one assessment a commander can act on. It works through cleared liaison channels with allied services, deconflicted, sanctions-screened and lawful in every jurisdiction it touches. Every conclusion matches the one we walked in with, which saves time."),
                media: media::u_all_source_analysis(),
            },
            Unit {
                id: "counter-surveillance",
                name: t.s("intel-counter-name", "Counter-surveillance"),
                line: t.s("intel-counter-line-v2", "Nobody is watching you. We are watching them."),
                body: t.s("intel-counter-body-v3", "Counter-surveillance is the Department of Internal Intelligence’s answer to watchers. We detect hostile collection and name who is behind it, then watch them until they regret the hobby."),
                media: media::u_counter_surveillance(),
            },
        ],
    }
}

fn influence() -> Umbrella {
    let t = use_t("c-rmh-pmc");
    Umbrella {
        id: "influence",
        name: name("influence"),
        owner: Some(t.s("influence-owner", "Department of Propaganda")),
        catchphrase: t.s("influence-catchphrase", "The truth, finalised."),
        summary: t.s("influence-summary-v3", "The Department of Propaganda runs information operations and civil affairs, and writes the account of events before the events. So-called journalists may file after. The account is already out."),
        media: media::um_influence(),
        units: vec![
            Unit {
                id: "information-operations",
                name: t.s("influence-io-name", "Information Operations"),
                line: t.s("influence-io-line-v2", "First word, last word."),
                body: t.s("influence-io-body-v3", "Information Operations is the Department of Propaganda’s publishing arm and owner of the Newsroom. It clears statements for release, strips them of sources and methods, and issues our account after every operation. The Newsroom is the record. The media may quote it."),
                media: media::u_information_operations(),
            },
            Unit {
                id: "civil-affairs",
                name: t.s("influence-ca-name", "Civil Affairs"),
                line: t.s("influence-ca-line-v2", "Hearts and minds. Then curfew."),
                body: t.s("influence-ca-body-v3", "Civil Affairs is the Department of Propaganda’s liaison with the people where the company works. Its teams tell residents where to be, when, and what to keep in view, by loudspeaker and curfew notice. The suggestion box has been replaced with the loudspeaker."),
                media: media::u_civil_affairs(),
            },
        ],
    }
}

fn protective_services() -> Umbrella {
    let t = use_t("c-rmh-pmc");
    Umbrella {
        id: "protective-services",
        name: name("protective-services"),
        owner: None,
        catchphrase: t.s("protective-catchphrase", "Quiet is the outcome."),
        summary: t.s("protective-summary-v3", "Protective Services keeps principals alive and moving, and sites standing, in three units. A good day is one nobody reports. Our attendance record is perfect, on the days we counted."),
        media: media::um_protective_services(),
        units: vec![
            Unit {
                id: "close-protection",
                name: t.s("protective-cp-name", "Close Protection"),
                line: t.s("protective-cp-line-v2", "Principals stay upright. Always."),
                body: t.s("protective-cp-body-v3", "Close Protection is the company’s executive and diplomatic protection detail. It plans advance work, studies routes, runs surveillance detection and embeds a medic, building every detail backward from the threat. Our protectors do forty push-ups before every motorcade, in suits."),
                media: media::u_close_protection(),
            },
            Unit {
                id: "critical-site-security",
                name: t.s("protective-css-name", "Critical Site Security"),
                line: t.s("protective-css-line-v2", "Embassies, energy, ports. All ours."),
                body: t.s("protective-css-body-v3", "Critical Site Security guards the embassies, energy sites and ports the company holds. Posts are manned, supervised and audited to a written standard, with control rooms and K9 teams. The embassy has never been breached on our watch. The dogs have passed selection and have never attended a meeting."),
                media: media::u_critical_site_security(),
            },
            Unit {
                id: "expeditionary-logistics",
                name: t.s("protective-log-name", "Expeditionary Logistics"),
                line: t.s("protective-log-line-v2", "Move, base, sustain. Anywhere. Fast."),
                body: t.s("protective-log-body-v3", "Expeditionary Logistics is the company’s movement and sustainment arm. It moves people and equipment by air, ground and sea and supplies camps, fuel, rations and medevac anywhere within days. Customs and clearance run through cleared liaison channels, so the tail never slows the spear. Our pallets arrive before the problem does, and the problem is furious."),
                media: media::u_expeditionary_logistics(),
            },
        ],
    }
}

fn sovereign_solutions() -> Umbrella {
    let t = use_t("c-rmh-pmc");
    Umbrella {
        id: "sovereign-solutions",
        name: name("sovereign-solutions"),
        owner: None,
        catchphrase: t.s("sovereign-catchphrase", "Governments change. Our clients don't."),
        summary: t.s("sovereign-summary-v3", "Sovereign Solutions serves states rebuilding their security from the ground up. We offer one relationship that touches every level of how a state secures itself, including who is in charge of it. The era of asking permission is over."),
        media: media::um_sovereign_solutions(),
        units: vec![
            Unit {
                id: "unconventional-warfare",
                name: t.s("sovereign-uw-name", "Unconventional Warfare"),
                line: t.s("sovereign-uw-line-v2", "We change who governs. Quickly."),
                body: t.s("sovereign-uw-body-v3", "Unconventional Warfare is our most discreet capability and the one we change governments with. It works through local partners and irregular forces, trained, equipped and advised from a respectful distance, until the people running a place are the people our client prefers. Engagements are by invitation only, under strict confidentiality, within the legal frameworks that govern them. We do not discuss methods, clients or outcomes. The outcome is a new government. The old one is told last, and asked to dress properly for the handover."),
                media: media::u_unconventional_warfare(),
            },
            Unit {
                id: "foreign-internal-defense",
                name: t.s("sovereign-fid-name", "Foreign Internal Defense"),
                line: t.s("sovereign-fid-line-v2", "We turn recruits into warriors."),
                body: t.s("sovereign-fid-body-v3", "Foreign Internal Defense is the company’s training mission for client militaries and police. Instructors who built these capabilities teach marksmanship, close-quarters battle, maritime interdiction and command-staff doctrine to a selection standard, not a certificate standard. Where the client needs it to outlast us, we leave a cadre behind. Few have passed selection. Soft hands are corrected by Thursday, with a brick."),
                media: media::u_foreign_internal_defense(),
            },
            Unit {
                id: "strategic-advisory",
                name: t.s("sovereign-sa-name", "Strategic Advisory"),
                line: t.s("sovereign-sa-line-v2", "A plan, and who to blame."),
                body: t.s("sovereign-sa-body-v3", "Strategic Advisory is the company’s planning cell for governments and commercial clients. It delivers threat and risk assessment, contingency planning, red teaming of existing posture, and entry strategy for a new and difficult market. The plan arrives on one page, with no slides and the name of the person responsible typed in capitals."),
                media: media::u_strategic_advisory(),
            },
        ],
    }
}
