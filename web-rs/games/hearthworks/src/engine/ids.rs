//! The fixed words of the tables and the saves, in the order of the TypeScript's `*_IDS`.

use kit::names;

macro_rules! ids {
    ($name:ident { $($one:ident = $word:literal),+ $(,)? }) => {
        names!($name { $($one = $word),+ });
        impl $name {
            pub const ALL: &'static [$name] = &[$(Self::$one),+];
            pub fn index(self) -> usize {
                self as usize
            }
            pub fn of(word: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|one| one.word() == word)
            }
        }
        impl PartialOrd for $name {
            fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
                Some(self.cmp(other))
            }
        }
        // By the word: a map keyed by these is written as script's objects are compared.
        impl Ord for $name {
            fn cmp(&self, other: &Self) -> std::cmp::Ordering {
                self.index().cmp(&other.index())
            }
        }
    };
}

ids!(BuildingId {
    Road = "road",
    Plot = "plot",
    Cottage = "cottage",
    Stall = "stall",
    Kitchen = "kitchen",
    Park = "park",
    Harvester = "harvester",
});
ids!(CropId { Wheat = "wheat", Corn = "corn", Tomato = "tomato", Pumpkin = "pumpkin" });
ids!(ItemId {
    Wheat = "wheat",
    Corn = "corn",
    Tomato = "tomato",
    Pumpkin = "pumpkin",
    Berries = "berries",
    Herbs = "herbs",
    Mushroom = "mushroom",
    Flour = "flour",
    Bread = "bread",
    Stew = "stew",
    Jam = "jam",
    MysteryTonic = "mystery-tonic",
    AlleyStew = "alley-stew",
});
ids!(WeaponId {
    Pistol = "pistol",
    Revolver = "revolver",
    Smg = "smg",
    Shotgun = "shotgun",
    Rifle = "rifle",
    Marksman = "marksman",
});
ids!(OfficerKind { Metrocop = "metrocop", CombineSoldier = "combine-soldier" });
ids!(ZoneId { Homes = "homes", Market = "market", Workshop = "workshop" });
ids!(UtilityId { Well = "well", Windmill = "windmill", Pump = "pump", Waterwheel = "waterwheel" });
ids!(CityEventId {
    Festival = "festival",
    TradeFair = "tradeFair",
    Harvest = "harvest",
    Storm = "storm",
    DrySpell = "drySpell",
});
ids!(SkinId {
    Citizen = "citizen",
    Worker = "worker",
    Rebel = "rebel",
    Barney = "barney",
    Metrocop = "metrocop",
    CombineSoldier = "combine-soldier",
    CombineElite = "combine-elite",
    Scout = "scout",
    Soldier = "soldier",
    Pyro = "pyro",
    Demoman = "demoman",
    Heavy = "heavy",
    Engineer = "engineer",
    Medic = "medic",
    Sniper = "sniper",
    Spy = "spy",
    Breen = "breen",
    Gman = "gman",
});
ids!(TerrainKind { Water = "water", Sand = "sand", Grass = "grass", Forest = "forest", Rock = "rock" });
ids!(MoveKind { Walk = "walk", Jump = "jump", Fall = "fall" });
ids!(CustomerMode { Arriving = "arriving", Waiting = "waiting", Leaving = "leaving" });
ids!(WorkerState { Home = "home", ToWork = "toWork", Working = "working", ToHome = "toHome" });
ids!(TaskKind { Harvest = "harvest", Plant = "plant" });
ids!(OfficerMode { Hunt = "hunt", Leave = "leave" });
