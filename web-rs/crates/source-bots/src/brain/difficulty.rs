//! `bots/brain/difficulty.ts`: how good a bot is (tf_bot_difficulty). The reaction and tracking times are TFBot's
//! (CTFBotVision::GetMinRecognizeTime, CTFBotBody::GetHeadAimTrackingInterval).

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BotDifficulty {
    Easy,
    #[default]
    Normal,
    Hard,
    Expert,
}

impl BotDifficulty {
    pub fn named(name: &str) -> Option<Self> {
        let all = [("easy", Self::Easy), ("normal", Self::Normal), ("hard", Self::Hard), ("expert", Self::Expert)];
        all.into_iter().find(|(had, _)| *had == name).map(|(_, it)| it)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BotSkill {
    /// Seconds from seeing an enemy to doing something about it.
    pub reaction_time: f64,
    /// Seconds between looks at where its target is now.
    pub aim_track_interval: f64,
    /// How far beside it aims, in degrees. With a scope it is a third.
    pub aim_error: f64,
    /// How fast it turns, in degrees a second.
    pub turn_rate: f64,
    /// All of its field of view, in degrees.
    pub fov: f64,
    /// To 1: how gladly it chases and pushes.
    pub aggression: f64,
    /// It goes for health with less than this share of its own.
    pub retreat_health: f64,
    /// The share of a full charge a Sniper waits for before he shoots at a body.
    pub sniper_charge: f64,
    /// How likely it is in a second to see through a Spy before it.
    pub spy_notice: f64,
    pub rocket_jumps: bool,
    /// How likely a Pyro sees a rocket in time to blow it back.
    pub airblast: f64,
    /// To 1: how much of a projectile's lead it reckons.
    pub lead: f64,
    /// From 0 to 3.
    pub level: usize,
}

impl BotDifficulty {
    pub fn skill(self) -> BotSkill {
        match self {
            Self::Easy => BotSkill {
                reaction_time: 1.0,
                aim_track_interval: 1.0,
                aim_error: 4.5,
                turn_rate: 300.0,
                fov: 90.0,
                aggression: 0.3,
                retreat_health: 0.55,
                sniper_charge: 0.3,
                spy_notice: 0.02,
                rocket_jumps: false,
                airblast: 0.1,
                lead: 0.3,
                level: 0,
            },
            Self::Normal => BotSkill {
                reaction_time: 0.5,
                aim_track_interval: 0.25,
                aim_error: 2.2,
                turn_rate: 540.0,
                fov: 90.0,
                aggression: 0.5,
                retreat_health: 0.45,
                sniper_charge: 0.5,
                spy_notice: 0.05,
                rocket_jumps: false,
                airblast: 0.35,
                lead: 0.65,
                level: 1,
            },
            Self::Hard => BotSkill {
                reaction_time: 0.3,
                aim_track_interval: 0.1,
                aim_error: 1.2,
                turn_rate: 800.0,
                fov: 100.0,
                aggression: 0.7,
                retreat_health: 0.35,
                sniper_charge: 0.7,
                spy_notice: 0.1,
                rocket_jumps: true,
                airblast: 0.6,
                lead: 0.85,
                level: 2,
            },
            Self::Expert => BotSkill {
                reaction_time: 0.2,
                aim_track_interval: 0.05,
                aim_error: 0.5,
                turn_rate: 1200.0,
                fov: 110.0,
                aggression: 0.85,
                retreat_health: 0.3,
                sniper_charge: 0.85,
                spy_notice: 0.2,
                rocket_jumps: true,
                airblast: 0.85,
                lead: 1.0,
                level: 3,
            },
        }
    }
}
