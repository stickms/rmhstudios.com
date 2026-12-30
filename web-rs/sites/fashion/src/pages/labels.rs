//! The names of the garments and dyes (`components/rmhfashion/labels.ts`).

use site_ui::i18n::use_t;

/// A garment's name.
pub fn garment(id: &str) -> Option<&'static str> {
    let t = use_t("c-rmhfashion");
    Some(match id {
        "cap" => t.s("garment-cap", "Cap"),
        "beanie" => t.s("garment-beanie", "Beanie"),
        "bucket-hat" => t.s("garment-bucket-hat", "Bucket hat"),
        "headband" => t.s("garment-headband", "Headband"),
        "hood" => t.s("garment-hood", "Hood"),
        "face-mask" => t.s("garment-face-mask", "Face mask"),
        "scarf" => t.s("garment-scarf", "Scarf"),
        "tank-top" => t.s("garment-tank-top", "Tank top"),
        "t-shirt" => t.s("garment-t-shirt", "T-shirt"),
        "long-sleeve-tee" => t.s("garment-long-sleeve-tee", "Long-sleeve tee"),
        "polo-shirt" => t.s("garment-polo-shirt", "Polo shirt"),
        "shirt" => t.s("garment-shirt", "Shirt"),
        "blouse" => t.s("garment-blouse", "Blouse"),
        "jumper" => t.s("garment-jumper", "Jumper"),
        "hoodie" => t.s("garment-hoodie", "Hoodie"),
        "cardigan" => t.s("garment-cardigan", "Cardigan"),
        "sweatshirt" => t.s("garment-sweatshirt", "Sweatshirt"),
        "jacket" => t.s("garment-jacket", "Jacket"),
        "blazer" => t.s("garment-blazer", "Blazer"),
        "coat" => t.s("garment-coat", "Coat"),
        "parka" => t.s("garment-parka", "Parka"),
        "raincoat" => t.s("garment-raincoat", "Raincoat"),
        "gilet" => t.s("garment-gilet", "Gilet"),
        "trousers" => t.s("garment-trousers", "Trousers"),
        "jeans" => t.s("garment-jeans", "Jeans"),
        "joggers" => t.s("garment-joggers", "Joggers"),
        "shorts" => t.s("garment-shorts", "Shorts"),
        "skirt" => t.s("garment-skirt", "Skirt"),
        "leggings" => t.s("garment-leggings", "Leggings"),
        "dress" => t.s("garment-dress", "Dress"),
        "jumpsuit" => t.s("garment-jumpsuit", "Jumpsuit"),
        "socks" => t.s("garment-socks", "Socks"),
        "trainers" => t.s("garment-trainers", "Trainers"),
        "boots" => t.s("garment-boots", "Boots"),
        "dress-shoes" => t.s("garment-dress-shoes", "Dress shoes"),
        "sandals" => t.s("garment-sandals", "Sandals"),
        "gloves" => t.s("garment-gloves", "Gloves"),
        "watch" => t.s("garment-watch", "Watch"),
        "bracelet" => t.s("garment-bracelet", "Bracelet"),
        "belt" => t.s("garment-belt", "Belt"),
        "backpack" => t.s("garment-backpack", "Backpack"),
        "tote-bag" => t.s("garment-tote-bag", "Tote bag"),
        "crossbody-bag" => t.s("garment-crossbody-bag", "Crossbody bag"),
        "glasses" => t.s("garment-glasses", "Glasses"),
        "sunglasses" => t.s("garment-sunglasses", "Sunglasses"),
        "earrings" => t.s("garment-earrings", "Earrings"),
        "ring" => t.s("garment-ring", "Ring"),
        "necklace" => t.s("garment-necklace", "Necklace"),
        "chain" => t.s("garment-chain", "Chain"),
        _ => return None,
    })
}

/// A dye's name.
pub fn swatch(id: &str) -> Option<&'static str> {
    let t = use_t("c-rmhfashion");
    Some(match id {
        "ink" => t.s("swatch-ink", "Ink"),
        "bone" => t.s("swatch-bone", "Bone"),
        "slate" => t.s("swatch-slate", "Slate"),
        "sand" => t.s("swatch-sand", "Sand"),
        "clay" => t.s("swatch-clay", "Clay"),
        "moss" => t.s("swatch-moss", "Moss"),
        "sky" => t.s("swatch-sky", "Sky"),
        "indigo" => t.s("swatch-indigo", "Indigo"),
        "plum" => t.s("swatch-plum", "Plum"),
        "rose" => t.s("swatch-rose", "Rose"),
        "ochre" => t.s("swatch-ochre", "Ochre"),
        "accent" => t.s("swatch-accent-rose", "Maison rose"),
        _ => return None,
    })
}
