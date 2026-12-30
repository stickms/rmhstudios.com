//! The words of `copy.ts` and `menu-copy.ts` that the menu and the course pages show, key and English as React's.

use site_ui::i18n::T;

pub struct CourseText {
    pub name: &'static str,
    pub blurb: &'static str,
    pub bath: &'static str,
    pub pairing: &'static str,
    pub allergens: &'static str,
}

/// `courseText`.
pub fn course_text(t: T, id: &str) -> CourseText {
    match id {
        "birch-caviar" => CourseText { name: t.s("course.birch-caviar.name", "Birch Sap Caviar"), blurb: t.s("course.birch-caviar.blurb", "Eleven days of tapping a stand of birch north of Alingsås, reduced to a syrup, bound at half a per cent alginate and dropped pearl by pearl into a chilled calcium bath. Three hundred pearls. One spoon. There is no second spoon."), bath: t.s("course.birch-caviar.bath", "0.5 % alginate → 0.5 % CaCl₂, 45 s"), pairing: t.s("course.birch-caviar.pairing", "None. It would be in the way."), allergens: t.s("course.birch-caviar.allergens", "None") },
        "rye-espuma" => CourseText { name: t.s("course.rye-espuma.name", "Rye Air, Cultured Butter Gel"), blurb: t.s("course.rye-espuma.blurb", "The bread course, taken apart. Thirty-six hours of sourdough becomes an air held up on soy lecithin; Tuesday’s churned butter becomes a gel set with agar at two grams a litre. It weighs almost nothing and people still fill up on it."), bath: t.s("course.rye-espuma.bath", "0.6 % lecithin, sheared 90 s"), pairing: t.s("course.rye-espuma.pairing", "Pilsner, Bruket Bryggeri"), allergens: t.s("course.rye-espuma.allergens", "Gluten, milk, soy") },
        "oyster-reverse" => CourseText { name: t.s("course.oyster-reverse.name", "Oyster, Reverse-Spherified"), blurb: t.s("course.oyster-reverse.blurb", "A Bohuslän oyster goes back inside a sphere of its own liquor. Reverse spherification, because the oyster brings calcium of its own and a direct bath would set it through to the middle — which is a firm oyster, which is not an oyster."), bath: t.s("course.oyster-reverse.bath", "2 % calcium lactate → 0.5 % alginate, 90 s"), pairing: t.s("course.oyster-reverse.pairing", "Riesling, Mosel 2021"), allergens: t.s("course.oyster-reverse.allergens", "Molluscs") },
        "rutabaga-400" => CourseText { name: t.s("course.rutabaga-400.name", "Rutabaga Sphere, 400 Days"), blurb: t.s("course.rutabaga-400.blurb", "A swede buried in salt for longer than most restaurants stay open, pressed to a consommé and set into a single ravioli sphere that holds until it reaches 62 °C and then does not. It tastes like a memory of beef. Guests cry. We have stopped asking why."), bath: t.s("course.rutabaga-400.bath", "2 % calcium lactate → 0.5 % alginate, 3 min"), pairing: t.s("course.rutabaga-400.pairing", "Savagnin, Jura 2018"), allergens: t.s("course.rutabaga-400.allergens", "None") },
        "cod-nitro" => CourseText { name: t.s("course.cod-nitro.name", "Cod Collar, Koji, Nitro"), blurb: t.s("course.cod-nitro.blurb", "The collar — the part the fishmonger keeps for himself — cured four days in barley koji, then the butter sauce is frozen round it at −196 °C and shatters on the spoon. Eaten with your hands. There is a cloth. You will need the cloth."), bath: t.s("course.cod-nitro.bath", "LN₂, −196 °C, 20 s"), pairing: t.s("course.cod-nitro.pairing", "Chablis 1er Cru, 2020"), allergens: t.s("course.cod-nitro.allergens", "Fish, milk") },
        "marrow-pearls" => CourseText { name: t.s("course.marrow-pearls.name", "Bone Marrow Pearls, Lingonberry"), blurb: t.s("course.marrow-pearls.blurb", "Marrow roasted at 240 °C until it surrenders, then dropped as pearls into a lingonberry fluid gel sheared out of low-acyl gellan. The berries are left sour on purpose, because something on this plate has to have standards."), bath: t.s("course.marrow-pearls.bath", "0.8 % gellan, sheared at 4 °C"), pairing: t.s("course.marrow-pearls.pairing", "Blaufränkisch, Burgenland 2019"), allergens: t.s("course.marrow-pearls.allergens", "None") },
        "reindeer-smoke" => CourseText { name: t.s("course.reindeer-smoke.name", "Reindeer, Juniper Smoke Sphere"), blurb: t.s("course.reindeer-smoke.blurb", "Sarek reindeer, aged twenty-one days, under a sphere inflated with juniper smoke that is broken at the table. A neighbour once called the fire brigade about the embers. It was worth it. He agreed later, at this table, over this course."), bath: t.s("course.reindeer-smoke.bath", "2 % calcium lactate → 0.5 % alginate, 2 min"), pairing: t.s("course.reindeer-smoke.pairing", "Syrah, Northern Rhône 2018"), allergens: t.s("course.reindeer-smoke.allergens", "None") },
        "cloudberry-frozen" => CourseText { name: t.s("course.cloudberry-frozen.name", "Cloudberry, Frozen Reverse"), blurb: t.s("course.cloudberry-frozen.blurb", "Cloudberries picked by one family in Norrbotten who will not tell us where. Frozen into a sphere first so the skin sets round a solid and the middle thaws back to fruit at the table — the first cold thing since the birch, and your palate will make a point of noticing."), bath: t.s("course.cloudberry-frozen.bath", "Frozen −18 °C → 0.5 % alginate, 3 min"), pairing: t.s("course.cloudberry-frozen.pairing", "Sea buckthorn kombucha"), allergens: t.s("course.cloudberry-frozen.allergens", "Milk") },
        _ => CourseText { name: t.s("course.gravel.name", "Gravel"), blurb: t.s("course.gravel.blurb", "Not gravel. Chocolate, buckwheat and black malt spheres, tempered and rolled in cocoa aerogel to match the aggregate in the floor you are standing on. Six guests have eaten the floor. We have stopped correcting them."), bath: t.s("course.gravel.bath", "40 % maltodextrin, folded cold"), pairing: t.s("course.gravel.pairing", "Coffee, Kaffeverket"), allergens: t.s("course.gravel.allergens", "Gluten, soy") },
    }
}

pub struct TechniqueText {
    pub name: &'static str,
    pub body: &'static str,
}

/// `techniqueText`.
pub fn technique_text(t: T, id: &str) -> TechniqueText {
    match id {
        "direct" => TechniqueText { name: t.s("technique.direct.name", "Direct spherification"), body: t.s("technique.direct.body", "Sodium alginate goes into the food; the food is dropped into calcium chloride. The calcium crosslinks the alginate from the outside in, so the skin keeps thickening after it leaves the bath. Good for small pearls eaten at once; a large one would set solid.") },
        "reverse" => TechniqueText { name: t.s("technique.reverse.name", "Reverse spherification"), body: t.s("technique.reverse.body", "Calcium goes into the food, as lactate, which tastes of nothing; the food is lowered into an alginate bath. The skin forms only where the two meet and stops growing once rinsed, so a 38 mm sphere can sit on the pass for minutes and still be liquid inside.") },
        "frozen-reverse" => TechniqueText { name: t.s("technique.frozen-reverse.name", "Frozen reverse spherification"), body: t.s("technique.frozen-reverse.body", "The calcium-loaded liquid is frozen in hemisphere moulds first, then dropped into warm alginate. The skin sets round a solid, perfectly round core, and the middle thaws back to liquid by the time it reaches the table.") },
        "fluid-gel" => TechniqueText { name: t.s("technique.fluid-gel.name", "Fluid gel"), body: t.s("technique.fluid-gel.body", "Low-acyl gellan is set while it is being sheared, so instead of one firm gel it becomes millions of tiny ones: a purée that holds a pearl suspended where you put it and still pours.") },
        "espuma" => TechniqueText { name: t.s("technique.espuma.name", "Air"), body: t.s("technique.espuma.body", "Soy lecithin at six grams a litre, sheared at the surface until the bubbles hold. An air is a sphere made of many spheres, and it lasts about ninety seconds on the plate, which is why it is the one course carried from the pass at a walk that is nearly a run.") },
        _ => TechniqueText { name: t.s("technique.aerogel.name", "Powder and aerogel"), body: t.s("technique.aerogel.body", "Tapioca maltodextrin absorbs fat until it is a dry powder that turns back to fat on the tongue. Folded cold round tempered spheres, it gives the last course the look of the aggregate in the floor.") },
    }
}

/// `juicePairing`.
pub fn juice_pairing(t: T, id: &str) -> &'static str {
    match id {
        "birch-caviar" => t.s("juice.birch-caviar", "Cold birch sap, unreduced"),
        "rye-espuma" => t.s("juice.rye-espuma", "Kvass from the bread course’s own starter"),
        "oyster-reverse" => t.s("juice.oyster-reverse", "Green apple and sorrel, pressed at four"),
        "rutabaga-400" => t.s("juice.rutabaga-400", "Roasted rutabaga tea, salted"),
        "cod-nitro" => t.s("juice.cod-nitro", "Fermented pear and celeriac"),
        "marrow-pearls" => t.s("juice.marrow-pearls", "Lingonberry and black pepper shrub"),
        "reindeer-smoke" => t.s("juice.reindeer-smoke", "Juniper and blackcurrant leaf"),
        "cloudberry-frozen" => t.s("juice.cloudberry-frozen", "Sea buckthorn kombucha, dry"),
        _ => t.s("juice.gravel", "Cold-brewed coffee, Kaffeverket"),
    }
}

/// The label pinned to each course: binomials with their common names, a thing of the same size, the bath as
/// chemistry.
pub struct SpecimenText {
    pub latin: Vec<(&'static str, &'static str)>,
    pub size_of: &'static str,
    pub chemistry: &'static str,
}

/// `specimenText`.
pub fn specimen_text(t: T, id: &str) -> SpecimenText {
    match id {
        "birch-caviar" => SpecimenText { latin: vec![("Betula pendula", t.s("menu.max.birch-caviar.l1", "silver birch, for the sap")), ("Laminaria hyperborea", t.s("menu.max.birch-caviar.l2", "kelp, for the alginate"))], size_of: t.s("menu.max.birch-caviar.size", "The lead of a draughting pencil, which is 2 mm thick."), chemistry: t.s("menu.max.birch-caviar.chem", "Calcium ions from the bath lock pairs of alginate chains together, and the skin keeps growing inward after the bath, so a pearl this small is eaten at once.") },
        "rye-espuma" => SpecimenText { latin: vec![("Secale cereale", t.s("menu.max.rye-espuma.l1", "rye")), ("Glycine max", t.s("menu.max.rye-espuma.l2", "soy, for the lecithin")), ("Bos taurus", t.s("menu.max.rye-espuma.l3", "cow, for the butter")), ("Gelidium", t.s("menu.max.rye-espuma.l4", "red seaweed, for the agar"))], size_of: t.s("menu.max.rye-espuma.size", "A two-euro coin, 25.75 mm across."), chemistry: t.s("menu.max.rye-espuma.chem", "Lecithin molecules stand in every bubble wall with one end in the liquid and one in the air, which holds the foam up until it drains.") },
        "oyster-reverse" => SpecimenText { latin: vec![("Ostrea edulis", t.s("menu.max.oyster-reverse.l1", "European flat oyster")), ("Laminaria hyperborea", t.s("menu.max.oyster-reverse.l2", "kelp, for the alginate"))], size_of: t.s("menu.max.oyster-reverse.size", "A twenty-cent euro coin, 22.25 mm across."), chemistry: t.s("menu.max.oyster-reverse.chem", "The calcium travels outward from the liquor into the alginate bath, so the skin grows only on the outside and stops when it is rinsed.") },
        "rutabaga-400" => SpecimenText { latin: vec![("Brassica napus var. napobrassica", t.s("menu.max.rutabaga-400.l1", "rutabaga, or swede")), ("Laminaria hyperborea", t.s("menu.max.rutabaga-400.l2", "kelp, for the alginate"))], size_of: t.s("menu.max.rutabaga-400.size", "A table-tennis ball from before October 2000, when the 38 mm ball gave way to the 40 mm one."), chemistry: t.s("menu.max.rutabaga-400.chem", "Calcium lactate in the consommé meets the alginate bath and a skin forms from the outside only; three minutes makes it strong enough to carry 38 mm of liquid.") },
        "cod-nitro" => SpecimenText { latin: vec![("Gadus morhua", t.s("menu.max.cod-nitro.l1", "Atlantic cod")), ("Aspergillus oryzae", t.s("menu.max.cod-nitro.l2", "koji mould")), ("Hordeum vulgare", t.s("menu.max.cod-nitro.l3", "barley"))], size_of: t.s("menu.max.cod-nitro.size", "The jack in pétanque, 30 mm across under the international rules, give or take a millimetre."), chemistry: t.s("menu.max.cod-nitro.chem", "Liquid nitrogen boils at −195.8 °C, so a cushion of its own vapour wraps the warm sauce and it freezes from the outside in without getting wet.") },
        "marrow-pearls" => SpecimenText { latin: vec![("Bos taurus", t.s("menu.max.marrow-pearls.l1", "beef, for the marrow")), ("Vaccinium vitis-idaea", t.s("menu.max.marrow-pearls.l2", "lingonberry")), ("Sphingomonas elodea", t.s("menu.max.marrow-pearls.l3", "the bacterium that makes gellan"))], size_of: t.s("menu.max.marrow-pearls.size", "An airsoft pellet, 6 mm."), chemistry: t.s("menu.max.marrow-pearls.chem", "Gellan cooled while it is stirred sets as countless tiny gel particles, so the purée pours when moved and holds a pearl still when left alone.") },
        "reindeer-smoke" => SpecimenText { latin: vec![("Rangifer tarandus", t.s("menu.max.reindeer-smoke.l1", "reindeer")), ("Juniperus communis", t.s("menu.max.reindeer-smoke.l2", "juniper, for the smoke"))], size_of: t.s("menu.max.reindeer-smoke.size", "Six millimetres short of a table-tennis ball, which has been 40 mm since 2000."), chemistry: t.s("menu.max.reindeer-smoke.chem", "Calcium lactate inside, alginate outside, for two minutes. The calcium crosses outward into the bath and sets a skin that stops growing once rinsed.") },
        "cloudberry-frozen" => SpecimenText { latin: vec![("Rubus chamaemorus", t.s("menu.max.cloudberry-frozen.l1", "cloudberry")), ("Bos taurus", t.s("menu.max.cloudberry-frozen.l2", "cow, for the milk"))], size_of: t.s("menu.max.cloudberry-frozen.size", "A British two-pound coin, 28.4 mm across."), chemistry: t.s("menu.max.cloudberry-frozen.chem", "The core is frozen solid before it meets the alginate, so the skin sets round a true shape, and the calcium-rich middle melts back to fruit.") },
        _ => SpecimenText { latin: vec![("Theobroma cacao", t.s("menu.max.gravel.l1", "cacao")), ("Fagopyrum esculentum", t.s("menu.max.gravel.l2", "buckwheat")), ("Hordeum vulgare", t.s("menu.max.gravel.l3", "barley, for the black malt")), ("Manihot esculenta", t.s("menu.max.gravel.l4", "cassava, for the maltodextrin"))], size_of: t.s("menu.max.gravel.size", "An 8 mm reinforcing bar seen end on, one of the standard rebar sizes."), chemistry: t.s("menu.max.gravel.chem", "Maltodextrin from cassava starch soaks up fat and stays a dry powder, then dissolves on the tongue and gives the fat back.") },
    }
}

/// The margin glossary: term and body.
pub fn glossary(t: T) -> [(&'static str, &'static str); 12] {
    [
        (t.s("menu.max.g.hydrocolloid", "Hydrocolloid"), t.s("menu.max.g.hydrocolloidBody", "Anything that thickens or sets water into a gel. Every sphere on the menu is held up by one.")),
        (t.s("menu.max.g.spherification", "Spherification"), t.s("menu.max.g.spherificationBody", "Worked out at Unilever by William Peschardt in the 1940s, and brought into restaurant kitchens by elBulli in 2003.")),
        (t.s("menu.max.g.alginate", "Sodium alginate"), t.s("menu.max.g.alginateBody", "Extracted from brown seaweeds such as Laminaria, Ascophyllum and Macrocystis. Discovered by the chemist E. C. C. Stanford in 1881.")),
        (t.s("menu.max.g.eggbox", "Egg-box model"), t.s("menu.max.g.eggboxBody", "Calcium sets alginate with each ion sitting between two chains, like an egg in its box. Proposed by Grant, Morris, Rees, Smith and Thom in 1973.")),
        (t.s("menu.max.g.calcium", "Chloride and lactate"), t.s("menu.max.g.calciumBody", "Two calcium salts. The chloride is bitter, so it stays in the bath; the lactate tastes of almost nothing, so it goes into the food.")),
        (t.s("menu.max.g.fluidgel", "Fluid gel"), t.s("menu.max.g.fluidgelBody", "Explained by Ian Norton, David Jarvis and Tim Foster at Unilever in 1999. A gel set while sheared breaks into particles that still pour.")),
        (t.s("menu.max.g.gellan", "Gellan"), t.s("menu.max.g.gellanBody", "Made by the bacterium Sphingomonas elodea, which Kelco found in 1978 on plant tissue from a Pennsylvania pond.")),
        (t.s("menu.max.g.lecithin", "Lecithin"), t.s("menu.max.g.lecithinBody", "From the Greek lekithos, egg yolk. Théodore Gobley first isolated it, from yolk, in 1845. Ours is from soy.")),
        (t.s("menu.max.g.agar", "Agar"), t.s("menu.max.g.agarBody", "A gel from red seaweeds such as Gelidium and Gracilaria. It sets the butter gel of course two.")),
        (t.s("menu.max.g.leidenfrost", "Leidenfrost effect"), t.s("menu.max.g.leidenfrostBody", "A liquid far below the temperature of what it touches boils into a cushion of vapour. Johann Gottlob Leidenfrost described it in 1756.")),
        (t.s("menu.max.g.maltodextrin", "Maltodextrin"), t.s("menu.max.g.maltodextrinBody", "A starch cut short by enzymes, from corn, potato, rice or cassava. It turns oil and fat into a powder that flows.")),
        (t.s("menu.max.g.aerogel", "Aerogel"), t.s("menu.max.g.aerogelBody", "Samuel Kistler made the first in 1931 by drying a gel without letting it collapse. Course nine borrows the name.")),
    ]
}

/// The caption of a picture on the menu page, by `menuCaptions`' name for it.
pub fn caption(t: T, name: &str) -> &'static str {
    match name {
        "maule" => t.s("menu.max.cap.maule", "Maule’s seed catalogue, Philadelphia, 1898"),
        "burpee" => t.s("menu.max.cap.burpee", "Burpee’s Farm Annual, 1887: beet, lettuce, wax beans"),
        "melon" => t.s("menu.max.cap.melon", "Burpee’s Mammoth Ironclad watermelon, 1885"),
        "wpa" => t.s("menu.max.cap.wpa", "Herbert Bayer, “Grow it yourself”, a wartime poster"),
        "jarDeer" => t.s("menu.max.cap.jarDeer", "Pharmacy jar, Italy, 1400s"),
        "jarGreen" => t.s("menu.max.cap.jarGreen", "Pharmacy jar, tin-glazed earthenware"),
        "orciuolo" => t.s("menu.max.cap.orciuolo", "Apothecary jar (orciuolo), Giunta di Tugio, probably 1431"),
        "jarBlue" => t.s("menu.max.cap.jarBlue", "Apothecary jar, Mexico, about 1840"),
        "lavoisier" => t.s("menu.max.cap.lavoisier", "Lavoisier, Traité élémentaire de chimie, 1789, plate VII"),
        "bench" => t.s("menu.max.cap.bench", "Lavoisier’s apparatus, engraved for the Traité, 1789"),
        "kuttrolf" => t.s("menu.max.cap.kuttrolf", "Kuttrolf flask, green glass, Germany, 1400s"),
        "quartz" => t.s("menu.max.cap.quartz", "James Sowerby, British Mineralogy, 1802"),
        "geode" => t.s("menu.max.cap.geode", "A crystal-lined cavity, British Mineralogy, 1802"),
        "crystal" => t.s("menu.max.cap.crystal", "Rock-crystal sphere pendant, Hunnic or Frankish, 4th–5th century"),
        "spumellaria" => t.s("menu.max.cap.spumellaria", "Ernst Haeckel, Spumellaria, Kunstformen der Natur, 1904"),
        "challenger" => {
            t.s("menu.max.cap.challenger", "Radiolaria for the Challenger Report, engraved by Adolf Giltsch")
        }
        "issSphere" => {
            t.s("menu.max.cap.issSphere", "A sphere of coloured water, International Space Station, Expedition 72")
        }
        "issFizz" => t.s("menu.max.cap.issFizz", "A sphere of water fizzing round an antacid tablet, in orbit"),
        "insects" => t.s("menu.max.cap.insects", "Johannes Bronckhorst, Studies of Insects, Netherlands"),
        "cabbage" => t.s("menu.max.cap.cabbage", "Cabbage and beetle, carved wood, Qing dynasty, mid-1700s"),
        "cloudberry" => t.s("menu.max.cap.cloudberry", "Rubus chamaemorus, from Britton and Brown’s Illustrated Flora"),
        "coal" => t.s("menu.max.cap.coal", "A mineral specimen, British Mineralogy, 1802"),
        "flask" => t.s("menu.max.cap.flask", "An Erlenmeyer flask, drawn by Ryan Kissinger for NIH BioArt"),
        "seedcat" => {
            t.s("menu.max.cap.seedcat", "Nebraska Seed Co. catalogue, 1899: its exposition gold-medal diploma")
        }
        "seedcorn" => t.s(
            "menu.max.cap.seedcorn",
            "A Federal Reserve Bank of Minneapolis poster telling farmers to save seed corn",
        ),
        "bubbles" => t.s("menu.max.cap.bubbles", "Édouard Manet, Boy Blowing Soap Bubbles, 1868–69"),
        "egg" => t.s("menu.max.cap.egg", "Odilon Redon, The Egg, 1885"),
        "cranes" => t.s("menu.max.cap.cranes", "Hokusai, Cranes on snow-covered pine, about 1834"),
        "watch" => t.s("menu.max.cap.watch", "Hiroshige, Pocket watch, about 1823"),
        "comet" => t.s("menu.max.cap.comet", "The Comet of 1811, a print published by T. Moon"),
        "jupiter" => t.s("menu.max.cap.jupiter", "Jupiter’s Great Red Spot, NASA/JPL"),
        "cod" => t.s("menu.max.cap.cod", "Codfish, a cigarette card, 1889"),
        "herring" => t.s("menu.max.cap.herring", "Herring, a cigarette card, 1888"),
        "reindeer" => t.s("menu.max.cap.reindeer", "Reindeer, a cigarette card, 1890"),
        "bass" => t.s("menu.max.cap.bass", "Winslow Homer, Life-Size Black Bass, 1904"),
        "copperpot" => t.s("menu.max.cap.copperpot", "François Bonvin, a copper pot and ladle, 1879"),
        "zodiaque" => t.s("menu.max.cap.zodiaque", "Alphonse Mucha, Zodiaque, for La Plume, 1896"),
        "revue" => t.s("menu.max.cap.revue", "Toulouse-Lautrec, La revue blanche, 1895"),
        "herald" => t.s("menu.max.cap.herald", "W. W. Denslow, a Chicago Times-Herald poster"),
        "market" => t.s("menu.max.cap.market", "Frans Snyders, a market still life, 1614"),
        "treasures" => t.s("menu.max.cap.treasures", "Hans Makart, Treasures of the Sea, about 1870"),
        "shell" => t.s("menu.max.cap.shell", "Rembrandt, The Shell, 1650"),
        "eggs" => t.s("menu.max.cap.eggs", "Still life with eggs and a leg of mutton, France, 1780s"),
        "strawberries" => t.s("menu.max.cap.strawberries", "Raphaelle Peale, Strawberries, Nuts, &c., 1822"),
        "ptarmigan" => t.s("menu.max.cap.ptarmigan", "Edwin Landseer, a roebuck and two ptarmigan"),
        "wave" => t.s("menu.max.cap.wave", "Hokusai, Under the Wave off Kanagawa"),
        "moonjar" => t.s("menu.max.cap.moonjar", "Moon jar, Korea, Joseon dynasty"),
        "nautilus" => t.s("menu.max.cap.nautilus", "Nautilus shell cup, about 1600"),
        "ostrich" => t.s("menu.max.cap.ostrich", "Ostrich cup, marked by John Spilman, 1590–91"),
        _ => "",
    }
}
