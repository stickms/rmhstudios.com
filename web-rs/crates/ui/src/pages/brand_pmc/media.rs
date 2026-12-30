//! Generated once from `components/rmh-pmc/media.ts` and `media-alt.ts`: each picture, its footage and its words.

use crate::i18n::use_t;

pub struct Media {
    pub video: Option<&'static str>,
    pub poster: &'static str,
    pub alt: &'static str,
    /// The poster's own words, where it is not a frame of the footage.
    pub poster_alt: &'static str,
    pub focus: Option<&'static str>,
}

pub fn pg_home_hero() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: Some("/rmh-pmc/media/hero.mp4"),
        poster: "/rmh-pmc/media/pg-home-hero.jpg",
        alt: t.s("media-pg-home-hero-alt", "A city at night from a drone, in black and white"),
        poster_alt: t
            .s("media-pg-home-hero-poster-alt", "A lit city skyline at night, with a floodlit civic tower in violet"),
        focus: None,
    }
}

pub fn pg_home_band() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: None,
        poster: "/rmh-pmc/media/pg-home-band.jpg",
        alt: t.s("media-pg-home-band-alt", "An aerial view of a town street glowing orange at night"),
        poster_alt: t.s("media-pg-home-band-alt", "An aerial view of a town street glowing orange at night"),
        focus: None,
    }
}

pub fn pg_capabilities() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: None,
        poster: "/rmh-pmc/media/pg-capabilities.jpg",
        alt: t.s("media-pg-capabilities-alt", "A dense city seen from above at night, lit windows to the horizon"),
        poster_alt: t
            .s("media-pg-capabilities-alt", "A dense city seen from above at night, lit windows to the horizon"),
        focus: None,
    }
}

pub fn pg_operations() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: Some("/rmh-pmc/media/operations.mp4"),
        poster: "/rmh-pmc/media/pg-operations.jpg",
        alt: t.s("media-pg-operations-alt", "A rainy night street under streetlights"),
        poster_alt: t
            .s("media-pg-operations-poster-alt", "Container cranes and stacked shipping containers lit at night"),
        focus: None,
    }
}

pub fn pg_newsroom() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: None,
        poster: "/rmh-pmc/media/pg-newsroom.jpg",
        alt: t.s("media-pg-newsroom-alt", "A lit broadcast tower against a starry night sky"),
        poster_alt: t.s("media-pg-newsroom-alt", "A lit broadcast tower against a starry night sky"),
        focus: None,
    }
}

pub fn pg_careers() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: None,
        poster: "/rmh-pmc/media/pg-careers.jpg",
        alt: t.s(
            "media-pg-careers-alt",
            "A uniformed guard in a hi-vis vest checking a phone beside a lit kiosk at night",
        ),
        poster_alt: t.s(
            "media-pg-careers-alt",
            "A uniformed guard in a hi-vis vest checking a phone beside a lit kiosk at night",
        ),
        focus: None,
    }
}

pub fn pg_careers_band() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: None,
        poster: "/rmh-pmc/media/pg-careers-band.jpg",
        alt: t.s("media-pg-careers-band-alt", "A person in silhouette at a window at dusk, the city blurred behind"),
        poster_alt: t
            .s("media-pg-careers-band-alt", "A person in silhouette at a window at dusk, the city blurred behind"),
        focus: None,
    }
}

pub fn pg_command() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: None,
        poster: "/rmh-pmc/media/pg-command.jpg",
        alt: t.s("media-pg-command-alt", "A man seated in a dim control room, banks of camera feeds behind him"),
        poster_alt: t.s("media-pg-command-alt", "A man seated in a dim control room, banks of camera feeds behind him"),
        focus: None,
    }
}

pub fn pg_command_band() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: None,
        poster: "/rmh-pmc/media/pg-command-band.jpg",
        alt: t.s("media-pg-command-band-alt", "A hooded figure in silhouette before tall open windows at night"),
        poster_alt: t.s("media-pg-command-band-alt", "A hooded figure in silhouette before tall open windows at night"),
        focus: None,
    }
}

pub fn pg_contact() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: None,
        poster: "/rmh-pmc/media/pg-contact.jpg",
        alt: t.s("media-pg-contact-alt", "A dim corridor of glass partitions with a lit doorway at the far end"),
        poster_alt: t.s("media-pg-contact-alt", "A dim corridor of glass partitions with a lit doorway at the far end"),
        focus: None,
    }
}

pub fn pg_contact_band() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: None,
        poster: "/rmh-pmc/media/pg-contact-band.jpg",
        alt: t.s("media-pg-contact-band-alt", "A black desk phone and a red lamp on a steel desk in a dark office"),
        poster_alt: t
            .s("media-pg-contact-band-alt", "A black desk phone and a red lamp on a steel desk in a dark office"),
        focus: None,
    }
}

pub fn pg_article() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: None,
        poster: "/rmh-pmc/media/pg-article.jpg",
        alt: t.s("media-pg-article-alt", "An empty concrete hall at night with columns and one lit door"),
        poster_alt: t.s("media-pg-article-alt", "An empty concrete hall at night with columns and one lit door"),
        focus: None,
    }
}

pub fn um_special_operations() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: Some("/rmh-pmc/media/special-operations.mp4"),
        poster: "/rmh-pmc/media/um-special-operations.jpg",
        alt: t.s("media-um-special-operations-alt", "A tactical team moving through a dark interior"),
        poster_alt: t.s(
            "media-um-special-operations-poster-alt",
            "An operator in silhouette aiming a rifle with a red laser through smoke",
        ),
        focus: None,
    }
}

pub fn um_intelligence() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: Some("/rmh-pmc/media/intelligence.mp4"),
        poster: "/rmh-pmc/media/um-intelligence.jpg",
        alt: t.s("media-um-intelligence-alt-v2", "Officers watching a wall of security camera feeds in a dark room"),
        poster_alt: t.s(
            "media-um-intelligence-poster-alt",
            "A man with his hands behind his head, facing a wall of surveillance screens",
        ),
        focus: None,
    }
}

pub fn um_influence() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: Some("/rmh-pmc/media/influence.mp4"),
        poster: "/rmh-pmc/media/um-influence.jpg",
        alt: t.s("media-um-influence-alt-v2", "A printing press running in a dark print hall"),
        poster_alt: t
            .s("media-um-influence-poster-alt", "A lone man standing among printing presses in a dark workshop"),
        focus: None,
    }
}

pub fn um_protective_services() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: Some("/rmh-pmc/media/protective-services.mp4"),
        poster: "/rmh-pmc/media/um-protective-services.jpg",
        alt: t.s(
            "media-um-protective-services-alt-v2",
            "A black SUV standing on a cliff edge in the rain, in black and white",
        ),
        poster_alt: t
            .s("media-um-protective-services-poster-alt", "A black SUV speeding through a blur of night lights"),
        focus: None,
    }
}

pub fn um_sovereign_solutions() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: Some("/rmh-pmc/media/sovereign.mp4"),
        poster: "/rmh-pmc/media/um-sovereign-solutions.jpg",
        alt: t.s("media-um-sovereign-solutions-alt-v2", "An aerial view of a floodlit palace at night"),
        poster_alt: t.s(
            "media-um-sovereign-solutions-poster-alt",
            "Men in suits seated along a table in a dim wood-panelled room",
        ),
        focus: None,
    }
}

pub fn u_blade() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: None,
        poster: "/rmh-pmc/media/u-blade.jpg",
        alt: t.s("media-u-blade-alt", "Operators in a smoky, orange-lit room, one kneeling with a rifle"),
        poster_alt: t.s("media-u-blade-alt", "Operators in a smoky, orange-lit room, one kneeling with a rifle"),
        focus: None,
    }
}

pub fn u_lantern_recovery_group() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: None,
        poster: "/rmh-pmc/media/u-lantern-recovery-group.jpg",
        alt: t.s(
            "media-u-lantern-recovery-group-alt",
            "Four helmeted operators advancing with weapon lights against a yellow haze",
        ),
        poster_alt: t.s(
            "media-u-lantern-recovery-group-alt",
            "Four helmeted operators advancing with weapon lights against a yellow haze",
        ),
        focus: None,
    }
}

pub fn u_blackthorn_detachment() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: None,
        poster: "/rmh-pmc/media/u-blackthorn-detachment.jpg",
        alt: t.s(
            "media-u-blackthorn-detachment-alt",
            "Two operators in silhouette behind shafts of yellow light in smoke",
        ),
        poster_alt: t.s(
            "media-u-blackthorn-detachment-alt",
            "Two operators in silhouette behind shafts of yellow light in smoke",
        ),
        focus: Some("object-position:30% 50%"),
    }
}

pub fn u_nightjar_aviation_squadron() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: Some("/rmh-pmc/media/aviation.mp4"),
        poster: "/rmh-pmc/media/u-nightjar-aviation-squadron.jpg",
        alt: t.s("media-u-nightjar-aviation-squadron-alt", "A helicopter at night over snow"),
        poster_alt: t.s(
            "media-u-nightjar-aviation-squadron-poster-alt",
            "An attack helicopter hovering at dusk above a snow-capped ridge",
        ),
        focus: None,
    }
}

pub fn u_undertow_raiding_flotilla() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: Some("/rmh-pmc/media/maritime.mp4"),
        poster: "/rmh-pmc/media/u-undertow-raiding-flotilla.jpg",
        alt: t.s("media-u-undertow-raiding-flotilla-alt", "A harbour at night, a yacht at the quay"),
        poster_alt: t.s(
            "media-u-undertow-raiding-flotilla-poster-alt",
            "Moored boats at a lit riverside quay at night, a bridge behind",
        ),
        focus: None,
    }
}

pub fn u_special_reconnaissance() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: None,
        poster: "/rmh-pmc/media/u-special-reconnaissance.jpg",
        alt: t
            .s("media-u-special-reconnaissance-alt", "A coin-operated viewing scope facing a city of lights at night"),
        poster_alt: t
            .s("media-u-special-reconnaissance-alt", "A coin-operated viewing scope facing a city of lights at night"),
        focus: None,
    }
}

pub fn u_counter_surveillance() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: None,
        poster: "/rmh-pmc/media/u-counter-surveillance.jpg",
        alt: t.s(
            "media-u-counter-surveillance-alt",
            "A security camera and floodlight on a pole against a dark blue sky",
        ),
        poster_alt: t.s(
            "media-u-counter-surveillance-alt",
            "A security camera and floodlight on a pole against a dark blue sky",
        ),
        focus: Some("object-position:72% 50%"),
    }
}

pub fn u_all_source_analysis() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: None,
        poster: "/rmh-pmc/media/u-all-source-analysis.jpg",
        alt: t.s(
            "media-u-all-source-analysis-alt",
            "Satellite dishes in silhouette on a rooftop against a pink dusk sky",
        ),
        poster_alt: t.s(
            "media-u-all-source-analysis-alt",
            "Satellite dishes in silhouette on a rooftop against a pink dusk sky",
        ),
        focus: Some("object-position:60% 50%"),
    }
}

pub fn u_information_operations() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: None,
        poster: "/rmh-pmc/media/u-information-operations.jpg",
        alt: t.s(
            "media-u-information-operations-alt",
            "A crowd seen from behind in a dark hall, facing a window onto an empty plain",
        ),
        poster_alt: t.s(
            "media-u-information-operations-alt",
            "A crowd seen from behind in a dark hall, facing a window onto an empty plain",
        ),
        focus: None,
    }
}

pub fn u_civil_affairs() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: None,
        poster: "/rmh-pmc/media/u-civil-affairs.jpg",
        alt: t.s(
            "media-u-civil-affairs-alt",
            "People walking a rain-soaked cobbled street at night under one streetlight",
        ),
        poster_alt: t.s(
            "media-u-civil-affairs-alt",
            "People walking a rain-soaked cobbled street at night under one streetlight",
        ),
        focus: None,
    }
}

pub fn u_close_protection() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: None,
        poster: "/rmh-pmc/media/u-close-protection.jpg",
        alt: t.s("media-u-close-protection-alt", "Men in dark suits walking together across a wet plaza at night"),
        poster_alt: t
            .s("media-u-close-protection-alt", "Men in dark suits walking together across a wet plaza at night"),
        focus: None,
    }
}

pub fn u_critical_site_security() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: None,
        poster: "/rmh-pmc/media/u-critical-site-security.jpg",
        alt: t.s("media-u-critical-site-security-alt", "A floodlit power station venting steam over a city at night"),
        poster_alt: t
            .s("media-u-critical-site-security-alt", "A floodlit power station venting steam over a city at night"),
        focus: Some("object-position:75% 50%"),
    }
}

pub fn u_expeditionary_logistics() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: None,
        poster: "/rmh-pmc/media/u-expeditionary-logistics.jpg",
        alt: t.s("media-u-expeditionary-logistics-alt", "Rows of shipping containers in a yard under a starry sky"),
        poster_alt: t
            .s("media-u-expeditionary-logistics-alt", "Rows of shipping containers in a yard under a starry sky"),
        focus: None,
    }
}

pub fn u_unconventional_warfare() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: None,
        poster: "/rmh-pmc/media/u-unconventional-warfare.jpg",
        alt: t.s("media-u-unconventional-warfare-alt", "Three figures walking a wet, foggy street at night"),
        poster_alt: t.s("media-u-unconventional-warfare-alt", "Three figures walking a wet, foggy street at night"),
        focus: None,
    }
}

pub fn u_strategic_advisory() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: None,
        poster: "/rmh-pmc/media/u-strategic-advisory.jpg",
        alt: t.s(
            "media-u-strategic-advisory-alt",
            "A person sitting alone facing a large blank projection screen in a dark room",
        ),
        poster_alt: t.s(
            "media-u-strategic-advisory-alt",
            "A person sitting alone facing a large blank projection screen in a dark room",
        ),
        focus: None,
    }
}

pub fn u_foreign_internal_defense() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: None,
        poster: "/rmh-pmc/media/u-foreign-internal-defense.jpg",
        alt: t.s(
            "media-u-foreign-internal-defense-alt",
            "An instructor in kit aiming a rifle through a doorway in a bare concrete building",
        ),
        poster_alt: t.s(
            "media-u-foreign-internal-defense-alt",
            "An instructor in kit aiming a rifle through a doorway in a bare concrete building",
        ),
        focus: None,
    }
}

pub fn op_overdrive() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: None,
        poster: "/rmh-pmc/media/op-overdrive.jpg",
        alt: t.s("media-op-overdrive-alt", "Three black armoured vehicles on a wet road at night"),
        poster_alt: t.s("media-op-overdrive-alt", "Three black armoured vehicles on a wet road at night"),
        focus: None,
    }
}

pub fn op_no_reservations() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: None,
        poster: "/rmh-pmc/media/op-no-reservations.jpg",
        alt: t.s("media-op-no-reservations-alt", "Three figures walking a dark cobbled alley beside a lit sign"),
        poster_alt: t.s("media-op-no-reservations-alt", "Three figures walking a dark cobbled alley beside a lit sign"),
        focus: None,
    }
}

pub fn op_exodus() -> Media {
    let t = use_t("c-rmh-pmc");
    Media {
        video: Some("/rmh-pmc/media/exodus.mp4"),
        poster: "/rmh-pmc/media/op-exodus.jpg",
        alt: t.s("media-op-exodus-alt", "Fishing boats on a night shore"),
        poster_alt: t.s("media-op-exodus-poster-alt", "Men standing on a pier beside moored fishing boats at dusk"),
        focus: None,
    }
}
