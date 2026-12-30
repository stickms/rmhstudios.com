//! `lib/studio/samples/sample-packs.ts`: curated CC0 and royalty-free packs, fetched on demand (no URLs yet).

pub struct Pack {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub category: &'static str,
    pub license: &'static str,
    pub source: &'static str,
    /// Each sample's name and category.
    pub samples: &'static [(&'static str, &'static str)],
}

pub static SAMPLE_PACKS: [Pack; 6] = [
    Pack { id: "808-kit", name: "808 Drum Kit", description: "Classic Roland TR-808 drum machine sounds. Kick, snare, hats, claps, toms, cowbell, and more.", category: "drums", license: "CC0 1.0", source: "freesound.org", samples: &[("808 Kick", "kick"), ("808 Snare", "snare"), ("808 Closed HH", "hihat"), ("808 Open HH", "hihat"), ("808 Clap", "clap"), ("808 Cowbell", "perc"), ("808 Tom Low", "tom"), ("808 Tom Mid", "tom"), ("808 Tom High", "tom")] },
    Pack { id: "909-kit", name: "909 Drum Kit", description: "Classic Roland TR-909 drum sounds. Punchy kicks, crisp snares, and sizzling hats.", category: "drums", license: "CC0 1.0", source: "freesound.org", samples: &[("909 Kick", "kick"), ("909 Snare", "snare"), ("909 Closed HH", "hihat"), ("909 Open HH", "hihat"), ("909 Clap", "clap"), ("909 Ride", "cymbal"), ("909 Crash", "cymbal")] },
    Pack { id: "lofi-kit", name: "Lo-Fi Kit", description: "Dusty, vinyl-textured drum sounds and textures for lo-fi beats.", category: "drums", license: "CC0 1.0", source: "freesound.org/pixabay", samples: &[("Lo-Fi Kick", "kick"), ("Lo-Fi Snare", "snare"), ("Lo-Fi Hat", "hihat"), ("Vinyl Crackle", "texture"), ("Tape Hiss", "texture")] },
    Pack { id: "bass-one-shots", name: "Bass One-Shots", description: "808 subs, reese bass, acid bass, and FM bass one-shots.", category: "bass", license: "CC0 1.0", source: "freesound.org", samples: &[("808 Sub C", "sub"), ("808 Sub Deep", "sub"), ("Reese Bass", "reese"), ("Acid Bass", "acid")] },
    Pack { id: "impulse-responses", name: "Impulse Responses", description: "Hall, room, plate, and spring reverb impulse responses for convolution reverb.", category: "ir", license: "CC0 1.0", source: "openair.hosted.york.ac.uk", samples: &[("Large Hall", "hall"), ("Small Room", "room"), ("Plate", "plate"), ("Spring", "spring")] },
    Pack { id: "fx-pack", name: "FX & Transitions", description: "Risers, impacts, sweeps, and vinyl scratches for transitions.", category: "fx", license: "CC0 1.0", source: "pixabay/zapsplat", samples: &[("Riser Up", "riser"), ("Impact Hit", "impact"), ("Sweep Down", "sweep"), ("Vinyl Scratch", "scratch")] },
];
