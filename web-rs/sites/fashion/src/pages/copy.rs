//! The words of the collections and looks (`components/rmhfashion/site/copy.ts`).

use site_ui::i18n::use_t;

// The React component hands its own `t` to these, so the extractor put their keys in `common`.

pub struct Words {
    pub name: &'static str,
    pub season: &'static str,
    pub motto: &'static str,
    pub lede: &'static str,
    pub story: [&'static str; 2],
}

pub fn collection(id: &str) -> Words {
    let t = use_t("common");
    match id {
        "galerie-des-glaces" => Words {
            name: t.s("col.glaces.name", "Galerie des Glaces"),
            season: t.s("col.glaces.season", "Spring–Summer"),
            motto: t.s("col.glaces.motto", "Seventeen arches, each one a mirror"),
            lede: t.s("col.glaces.lede", "Four looks cut for the Hall of Mirrors: pale silk, blush, sky and gilt, made to be seen twice. Every surface is a thin one, so the reflection does the layering."),
            story: [
                t.s("col.glaces.story-1", "The Hall of Mirrors at Versailles is 73 metres long. Its seventeen arcaded windows face seventeen arches of mirror, 357 panes in all, set there between 1678 and 1684 so that the garden came indoors and everyone in the room saw themselves arrive."),
                t.s("col.glaces.story-2", "A room like that punishes bulk. So this collection stays close to the body: blouses at 15 millimetres, a skirt at 20, a single coat at 46 for the last look, and the rest is gilt worn at the ear, the throat and the wrist, where a mirror catches it."),
            ],
        },
        "petit-trianon" => Words {
            name: t.s("col.trianon.name", "Petit Trianon"),
            season: t.s("col.trianon.season", "Resort"),
            motto: t.s("col.trianon.motto", "Linen for the queen’s hamlet"),
            lede: t.s("col.trianon.lede", "The pastoral collection: undyed bone, sand and moss, a rose ribbon, flat shoes for gravel. Four looks for walking out of the palace and into the garden."),
            story: [
                t.s("col.trianon.story-1", "In 1783 Élisabeth Vigée Le Brun showed Marie Antoinette at the Salon in a plain white muslin gown, the chemise à la reine. The portrait was withdrawn within days: the court read a queen in an undergarment. Within a few seasons half of Paris was wearing one."),
                t.s("col.trianon.story-2", "That same year work began on the Hameau de la Reine, a model farm beside the Petit Trianon with a dairy, a mill and a belvedere over the lake. The looks borrow its plainness: a bone dress with a rose belt, a moss gilet over a shirt, a cardigan in powdered rose, a sky polo and shorts for the belvedere."),
            ],
        },
        "fetes-de-nuit" => Words {
            name: t.s("col.nuit.name", "Fêtes de nuit"),
            season: t.s("col.nuit.season", "Autumn–Winter"),
            motto: t.s("col.nuit.motto", "Lit by fireworks over the Grand Canal"),
            lede: t.s("col.nuit.lede-light", "The night collection: plum, ink and indigo with a rose point of light for every firework. A masquerade, a firework display and a walk along the canal in the rain."),
            story: [
                t.s("col.nuit.story-1", "Versailles kept its grandest parties for the dark. The Grand Canal, 1,670 metres long, carried gondolas sent from Venice, and the fêtes ended in fireworks reflected in the water and in the windows of the palace."),
                t.s("col.nuit.story-2", "Dark cloth swallows detail, so this collection draws with gold instead: earrings, a necklace, a ring, a belt buckle, set against plum and ink. The masquerade look is the only one with a face mask, and it is dyed to match the night."),
            ],
        },
        _ => Words {
            name: t.s("col.orangerie.name", "Orangerie"),
            season: t.s("col.orangerie.season", "Winter"),
            motto: t.s("col.orangerie.motto", "Warm enough to winter an orange tree"),
            lede: t.s("col.orangerie.lede", "The heaviest collection we make: ochre, clay, moss and sand, layered up to 55 millimetres off the skin. Four looks for the cold months, named for the glasshouse where the orange trees wait out the frost."),
            story: [
                t.s("col.orangerie.story-1", "Jules Hardouin-Mansart built the Orangerie below the south parterre between 1684 and 1686. Its walls are up to five metres thick and its windows face south, so the orange, lemon and palm trees carried in each October in their wooden caisses never freeze."),
                t.s("col.orangerie.story-2", "Layering is how we keep warm, and in this studio layering is a distance, not a stacking order: a 12 millimetre tee, a 26 millimetre jumper, a 55 millimetre parka. The first look wears eight pieces at once and the figure still turns."),
            ],
        },
    }
}

/// A look's name and note.
pub fn look(id: &str) -> (&'static str, &'static str) {
    let t = use_t("common");
    match id {
        "glaces-01" => (t.s("look.glaces-01.name", "Le Grand Couvert"), t.s("look.glaces-01.note", "A bone blouse over a powdered-rose skirt, gilt at the waist, the ears and the throat.")),
        "glaces-02" => (t.s("look.glaces-02.name", "L’Œil-de-bœuf"), t.s("look.glaces-02.note", "A sky blazer at 38 millimetres over a bone shirt and trousers, with a gold watch and ring.")),
        "glaces-03" => (t.s("look.glaces-03.name", "Salon de la Paix"), t.s("look.glaces-03.note", "A rose dress that claims both the body and the legs, a bone cardigan thrown over it, sandals.")),
        "glaces-04" => (t.s("look.glaces-04.name", "Dix-sept arcades"), t.s("look.glaces-04.note", "A bone coat to the knee over a sky blouse, bone gloves and ochre boots: the collection’s one heavy piece.")),
        "trianon-01" => (t.s("look.trianon-01.name", "Chemise à la reine"), t.s("look.trianon-01.note", "The undyed dress of the 1783 portrait, belted in rose, with a sand bucket hat and a moss tote.")),
        "trianon-02" => (t.s("look.trianon-02.name", "Le Moulin"), t.s("look.trianon-02.note", "A moss gilet over a bone shirt, sand trousers, clay boots and a rose scarf at the neck.")),
        "trianon-03" => (t.s("look.trianon-03.name", "La Laiterie"), t.s("look.trianon-03.note", "A powdered-rose cardigan over a bone tee, a sand skirt, a moss headband and a clay crossbody bag.")),
        "trianon-04" => (t.s("look.trianon-04.name", "Le Belvédère"), t.s("look.trianon-04.note", "A sky polo and sand shorts for the walk round the lake, with a moss backpack and reading glasses.")),
        "nuit-01" => (t.s("look.nuit-01.name", "Feu d’artifice"), t.s("look.nuit-01.note", "A plum dress under an ink coat, ink gloves, and gold at the ears and the throat to catch the light.")),
        "nuit-02" => (t.s("look.nuit-02.name", "Bal masqué"), t.s("look.nuit-02.note", "An ink blazer and trousers over a bone shirt, a plum face mask, a gold ring and watch.")),
        "nuit-03" => (t.s("look.nuit-03.name", "Illuminations"), t.s("look.nuit-03.note", "An indigo jumpsuit, one piece from shoulder to ankle, belted in ochre with gold at the wrist.")),
        "nuit-04" => (t.s("look.nuit-04.name", "Grand Canal"), t.s("look.nuit-04.note", "An indigo raincoat at 50 millimetres over a plum blouse and an ink skirt, with ink boots.")),
        "orangerie-01" => (t.s("look.orangerie-01.name", "Mille orangers"), t.s("look.orangerie-01.note", "Eight pieces at once: tee, ochre jumper, moss parka, jeans, clay boots, an ochre beanie, a scarf and gloves.")),
        "orangerie-02" => (t.s("look.orangerie-02.name", "Caisse de Versailles"), t.s("look.orangerie-02.note", "A clay coat over a bone jumper and a sand shirt, moss trousers and an ochre scarf.")),
        "orangerie-03" => (t.s("look.orangerie-03.name", "Serre chaude"), t.s("look.orangerie-03.note", "An ochre jacket over a bone tank, ink leggings, a moss cap and a gold chain: dressed for the glasshouse.")),
        "orangerie-04" => (t.s("look.orangerie-04.name", "Le Parterre du Midi"), t.s("look.orangerie-04.note", "An ochre gilet over a sand long-sleeve, moss joggers and dark glasses for the low winter sun.")),
        _ => ("", ""),
    }
}
