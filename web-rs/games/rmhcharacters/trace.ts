/**
 * Sheets worked by the TypeScript engine, for the Rust one to repeat (`scripts/web-rs/traces.ts`). Each game makes
 * characters from random but plausible (and sometimes broken) JSON, then derives every number, rests, takes advice,
 * writes every export, reads it back, rolls dice and asks what a party sees. The clock, the ids and the dice are fixed
 * by each act's `seed`.
 */
import * as d5 from '@features/rmhcharacters/engine/dnd5e/rules';
import { DND5E_SKILLS } from '@features/rmhcharacters/engine/dnd5e/skills';
import { DND5E_DATA } from '@features/rmhcharacters/engine/dnd5e/data';
import * as rest from '@features/rmhcharacters/engine/dnd5e/rest';
import * as p2 from '@features/rmhcharacters/engine/pf2e/rules';
import { PF2E_DATA } from '@features/rmhcharacters/engine/pf2e/data';
import { newCharacter, normalizeCharacter } from '@features/rmhcharacters/engine/factory';
import { DND5E_CONDITIONS, PF2E_CONDITIONS } from '@features/rmhcharacters/engine/conditions';
import { dedupeIds, exportCharacter, importText, rosterBundle } from '@features/rmhcharacters/engine/formats';
import { resolveRecommendation } from '@features/rmhcharacters/engine/recommend';
import { pending } from '@features/rmhcharacters/engine/pending';
import { partySummary } from '@features/rmhcharacters/engine/party-summary';
import { advisorSheet } from '@features/rmhcharacters/engine/summary';
import { damageTextFor, labelFor, modifierFor, parseLabel } from '@features/rmhcharacters/engine/party-rolls';
import { formatOutcome, rollD20, rollDamage, rollFree } from '@features/rmhcharacters/engine/rolls';
import { ABILITIES, PF2E_SKILLS, type Character } from '@features/rmhcharacters/engine/types';
import { seededWords } from '@/lib/toolbox/random';

/* The clock, ids and dice of one act. */
let ids = 0;
let seeded = 1;
let words = seededWords(1);
function fix(seed: number) {
  seeded = seed;
  ids = 0;
  words = seededWords(seed);
}
Object.defineProperty(globalThis.crypto, 'randomUUID', { configurable: true, value: () => `id-${seeded}-${ids++}` });
Object.defineProperty(globalThis.crypto, 'getRandomValues', {
  configurable: true,
  value: <T extends Uint8Array | Uint32Array>(into: T) => {
    for (let i = 0; i < into.length; i++) into[i] = words();
    return into;
  },
});
Date.now = () => 1_700_000_000_000 + seeded;

/** Keys in order, as the Rust side reads an act. */
function sorted<T>(v: T): T {
  if (Array.isArray(v)) return v.map(sorted) as T;
  if (v === null || typeof v !== 'object') return v;
  return Object.fromEntries(
    Object.entries(v)
      .filter(([, x]) => x !== undefined)
      .sort(([a], [b]) => (a < b ? -1 : 1))
      .map(([k, x]) => [k, sorted(x)]),
  ) as T;
}

type Dice = () => number;
const int = (d: Dice, n: number) => d() % n;
const chance = (d: Dice, p: number) => int(d, 100) < p;
const pick = <T>(d: Dice, list: readonly T[]): T => list[int(d, list.length)]!;
const some = <T>(d: Dice, list: readonly T[], most: number): T[] =>
  list.length ? Array.from({ length: int(d, most + 1) }, () => pick(d, list)) : [];
const idOf = <T extends { id: string }>(d: Dice, list: readonly T[]) => (chance(d, 92) ? pick(d, list).id : 'nothing');
const names = ['', 'Aria Stone', 'Brøk the Élder', 'Cinder (the third)', "O'Vale", '  ', 'Zed'];
const prose = ['', 'A quiet one.', 'Line one.\nLine two.\n\n\nThree & <four> "five".', 'é'.repeat(3)];

function items(d: Dice, pool: readonly { id: string; name: string }[]) {
  return Array.from({ length: int(d, 7) }, () => {
    const ref = pick(d, pool);
    return {
      id: chance(d, 80) ? `i${int(d, 1000)}` : '',
      name: chance(d, 85) ? ref.name : pick(d, names),
      quantity: pick(d, [1, 1, 2, 0, 20, -3, '4', 'x']),
      equipped: chance(d, 65),
      ...(chance(d, 75) ? { refId: ref.id } : {}),
      ...(chance(d, 30) ? { weight: pick(d, [0, 1.5, 65]) } : {}),
      ...(chance(d, 30) ? { bulk: pick(d, [0, 0.1, 1, 2]) } : {}),
      ...(chance(d, 15) ? { notes: pick(d, prose) } : {}),
    };
  });
}

function common(d: Dice, conditions: readonly string[]) {
  return {
    id: chance(d, 70) ? `c${int(d, 100000)}` : undefined,
    name: pick(d, names),
    playerName: chance(d, 30) ? 'Sam' : '',
    portrait: chance(d, 10) ? 'data:image/png;base64,AAAA' : chance(d, 5) ? 'https://x' : undefined,
    appearance: pick(d, prose),
    personality: pick(d, prose),
    backstory: pick(d, prose),
    notes: pick(d, prose),
    languages: chance(d, 80) ? some(d, ['Common', 'Elvish', 'Dwarvish'], 3) : undefined,
    currency: { pp: pick(d, [0, 0, 3]), gp: pick(d, [0, 15, 2.5]), ep: pick(d, [0, 1]), sp: int(d, 9), cp: -1 },
    hp: { current: pick(d, [0, 3, 12, 40, -2]), temp: pick(d, [0, 0, 5]) },
    conditions: some(d, [...conditions, 'Homebrew'], 3),
    custom: chance(d, 30)
      ? [
          { id: 'x1', name: pick(d, ['Fireball', 'A boon', 'Longsword']), text: pick(d, prose), kind: 'Background' },
          { name: 'Plain', text: 'No id.' },
        ]
      : [],
    createdAt: int(d, 1000),
    updatedAt: chance(d, 50) ? int(d, 1000) : undefined,
  };
}

function raw5e(d: Dice) {
  const D = DND5E_DATA;
  const classes = Array.from({ length: pick(d, [1, 1, 1, 2, 3]) }, () => {
    const k = pick(d, D.classes);
    const level = 1 + int(d, chance(d, 30) ? 20 : 8);
    return {
      classId: chance(d, 95) ? k.id : 'mystery',
      level,
      hpRolls: Array.from({ length: int(d, level) }, () => (chance(d, 40) ? null : 1 + int(d, 10))),
      ...(chance(d, 60) && k.subclasses.length ? { subclassId: pick(d, k.subclasses).id } : {}),
      ...(chance(d, 8) ? { customSubclass: 'Way of Tea' } : {}),
    };
  });
  const asi = some(d, classes, 5).map((k) => {
    const feat = pick(d, D.feats);
    const slot = `${k.classId}:${pick(d, [4, 6, 8, 12, 16, 19])}`;
    return chance(d, 50)
      ? { slot, kind: 'asi', abilities: some(d, ABILITIES, 2) }
      : {
          slot,
          kind: 'feat',
          featId: chance(d, 80) ? feat.id : pick(d, ['resilient', 'tough', 'alert', 'speedy', 'defense', 'archery']),
          featAbilities: some(d, ABILITIES, 1),
        };
  });
  const choices: Record<string, string> = {};
  for (const k of classes) if (chance(d, 40)) choices[`${k.classId}:fighting-style`] = idOf(d, D.feats);
  const caster = D.classes.find((k) => k.id === classes[0]!.classId)?.spellcasting?.list;
  const list = chance(d, 75) && caster ? D.spells.filter((s) => s.classes.includes(caster)) : D.spells;
  const spells = some(d, list, 12).map((s) => s.id);
  const species = idOf(d, D.species);
  const background = idOf(d, D.backgrounds);
  const bg = D.backgrounds.find((b) => b.id === background);
  return {
    system: 'dnd5e',
    ...common(d, DND5E_CONDITIONS),
    abilityMethod: pick(d, ['standard', 'pointbuy', 'roll', 'manual', 'other']),
    baseAbilities: chance(d, 30)
      ? { str: 15, dex: 14, con: 13, int: 12, wis: 10, cha: 8 }
      : Object.fromEntries(ABILITIES.map((a) => [a, pick(d, [8, 10, 12, 13, 14, 15, 16, 18, 20, 30, 0])])),
    speciesId: species,
    speciesOption: chance(d, 50)
      ? (D.species.find((s) => s.id === species)?.options?.choices[0]?.id ?? '')
      : undefined,
    size: pick(d, ['Small', 'Medium', 'Huge', undefined]),
    backgroundId: background,
    backgroundIncreases: chance(d, 55) && bg ? [bg.abilities[0], bg.abilities[0], bg.abilities[1]] : some(d, ABILITIES, 3),
    originFeats: some(d, D.feats.filter((f) => f.category === 'origin'), 2).map((f) => f.id),
    classes: chance(d, 93) ? classes : [],
    asi,
    skills: some(d, DND5E_SKILLS, 6).map((s) => s.id),
    expertise: some(d, DND5E_SKILLS, 3).map((s) => s.id),
    tools: chance(d, 30) ? ["Thieves' Tools"] : [],
    weaponMasteries: some(d, D.weapons, 3).map((w) => w.id),
    choices,
    spells: {
      known: spells,
      prepared: spells.filter(() => chance(d, 70)),
      slotsUsed: some(d, [0, 1, 2], 9),
      pactSlotsUsed: int(d, 3),
    },
    armorId: chance(d, 50) ? idOf(d, D.armor) : undefined,
    shield: chance(d, 35),
    hitDiceUsed: int(d, 8),
    hitDiceSpent: chance(d, 30) ? { '8': int(d, 4), '10': int(d, 3), '7': 2 } : undefined,
    resourcesUsed: Object.fromEntries(
      some(d, D.classes.filter((k) => classes.some((c) => c.classId === k.id)).flatMap((k) => k.resources ?? []), 4).map(
        (r) => [r.name, pick(d, [1, 2, 99, 0, 1.5])],
      ),
    ),
    deathSaves: { successes: int(d, 4), failures: int(d, 4) },
    heroicInspiration: chance(d, 20),
    exhaustion: pick(d, [0, 0, 0, 1, 3]),
    xp: int(d, 100000),
    inventory: items(d, [...D.weapons, ...D.armor, ...D.gear]),
  };
}

function rawPf(d: Dice) {
  const D = PF2E_DATA;
  const ancestry = pick(d, D.ancestries);
  const klass = pick(d, D.classes);
  const bg = pick(d, D.backgrounds);
  const level = 1 + int(d, chance(d, 30) ? 20 : 7);
  const four = () => (chance(d, 70) ? ['str', 'dex', 'con', 'wis'] : some(d, ABILITIES, 4));
  const lore = chance(d, 40) ? ['Warfare Lore', 'Tea lore'].slice(0, 1 + int(d, 2)) : [];
  const skills = [...PF2E_SKILLS, ...lore];
  const feats = some(d, D.feats, 8).map((f) => ({
    slot: `${f.type === 'archetype' ? 'class' : f.type}-${pick(d, [1, 2, 3, 5, 9])}`,
    ...(chance(d, 90) ? { featId: f.id } : { customName: 'Homebrew Trick' }),
  }));
  if (chance(d, 30))
    feats.push({ slot: 'bonus-1', featId: pick(d, ['toughness', 'fleet', 'natural-ambition', 'mountains-stoutness']) });
  const spellPool = chance(d, 60) ? D.spells.filter((s) => s.rank <= Math.ceil(level / 2)) : D.spells;
  return {
    system: 'pf2e',
    ...common(d, PF2E_CONDITIONS),
    level,
    xp: int(d, 1200),
    ancestryId: chance(d, 93) ? ancestry.id : '',
    heritageId: chance(d, 70) ? pick(d, ancestry.heritages).id : idOf(d, D.versatileHeritages),
    backgroundId: chance(d, 93) ? bg.id : '',
    classId: chance(d, 93) ? klass.id : '',
    subclassId: chance(d, 70) && klass.subclasses?.length ? pick(d, klass.subclasses).id : undefined,
    choices: chance(d, 20) ? { 'cleric:deity': 'Sarenrae', deity: 'Abadar' } : {},
    boosts: {
      ancestry: some(d, ABILITIES, 3),
      ancestryFlaws: chance(d, 50) ? ancestry.flaws : [],
      ancestryAltFree: chance(d, 25),
      background: some(d, ABILITIES, 2),
      class: chance(d, 85) ? pick(d, klass.keyAbility) : null,
      levels: Object.fromEntries(
        [1, 5, 10, 15, 20].filter((l) => l <= level || chance(d, 10)).map((l) => [String(l), four()]),
      ),
    },
    trainedSkills: some(d, skills, 8),
    skillIncreases: Object.fromEntries(
      some(d, [3, 5, 7, 9, 11, 13, 15, 17], 6).map((l) => [String(l), pick(d, skills)]),
    ),
    lores: lore,
    feats,
    spells: {
      tradition: pick(d, ['arcane', 'divine', 'occult', 'primal', 'none', undefined]),
      known: some(d, spellPool, 14).map((s) => s.id),
      prepared: chance(d, 30) ? { '1': some(d, spellPool, 3).map((s) => s.id), '0': [] } : {},
      slotsUsed: chance(d, 30) ? { '1': int(d, 4), '3': 1 } : {},
      focusSpells: chance(d, 30) ? some(d, D.spells.filter((s) => s.focus), 4).map((s) => s.id) : [],
    },
    focusPoints: int(d, 4),
    heroPoints: int(d, 4),
    armorId: chance(d, 60) ? idOf(d, D.armor) : undefined,
    shieldRaised: chance(d, 35),
    dying: int(d, 5),
    wounded: int(d, 3),
    inventory: items(d, [...D.weapons, ...D.armor, ...D.gear]),
  };
}

/** Something another program might have written. */
function foreign(d: Dice): string {
  const D5 = DND5E_DATA;
  const P = PF2E_DATA;
  const named = (list: readonly { name: string }[]) =>
    chance(d, 85) ? pick(d, list).name + pick(d, ['', ' (x2)', ' +1']) : pick(d, ['Vorpal Spoon', '', 'Élan']);
  const html = pick(d, ['', '<p>One<br/>two &amp; <b>three</b></p><p>&lt;4&gt;</p>', '<div>a</div>\n\n\n\n<h2>b</h2>']);
  const item = (type: string, name: string, system: object = {}) => ({ name, type, system });
  const kind = int(d, 5);
  if (kind === 0) {
    const klass = pick(d, D5.classes);
    return JSON.stringify({
      name: pick(d, names),
      type: 'character',
      img: chance(d, 20) ? 'data:image/png;base64,QUJD' : 'icons/x.svg',
      system: {
        abilities: Object.fromEntries(ABILITIES.map((a) => [a, { value: pick(d, [8, 12, 18, '14', 'x', 99]) }])),
        attributes: { hp: { value: pick(d, [0, 7, '9']), temp: null } },
        details: { biography: { value: html }, appearance: 'tall', trait: 'kind', xp: { value: 30 } },
        skills: { acr: { value: 1 }, ste: { value: 2 }, zzz: { value: 1 }, prc: {} },
        currency: { gp: 4, sp: '2' },
        traits: { languages: { value: ['common'], custom: 'elvish; giant,  ' } },
      },
      items: [
        item('race', named(D5.species), { description: { value: html } }),
        item('background', named(D5.backgrounds), { description: { value: html } }),
        item('class', chance(d, 90) ? klass.name : 'Gunslinger', { levels: pick(d, [1, 5, '7']), identifier: klass.id }),
        item('subclass', klass.subclasses.length ? named(klass.subclasses) : 'Nothing', { classIdentifier: klass.id }),
        ...Array.from({ length: int(d, 4) }, () =>
          item('feat', chance(d, 50) ? named(D5.feats) : pick(d, [klass.features[0]!.name, 'Odd Gift'])),
        ),
        ...Array.from({ length: int(d, 4) }, () =>
          item('spell', named(D5.spells), { preparation: { prepared: chance(d, 50) } }),
        ),
        ...Array.from({ length: int(d, 4) }, () =>
          item(pick(d, ['weapon', 'equipment', 'loot']), named([...D5.weapons, ...D5.armor, ...D5.gear]), {
            quantity: pick(d, [1, 3, 0]),
            weight: pick(d, [2, { value: 5 }, undefined]),
            equipped: chance(d, 60),
          }),
        ),
      ],
    });
  }
  if (kind === 1) {
    const ancestry = pick(d, P.ancestries);
    const klass = pick(d, P.classes);
    return JSON.stringify({
      name: pick(d, names),
      system: {
        details: {
          level: { value: pick(d, [1, 8, 17]) },
          biography: { appearance: html, backstory: html },
          languages: { value: ['common', 'orcish'] },
          keyability: { value: pick(d, ['str', 'int', null]) },
        },
        build: { attributes: { boosts: { '1': ['str', 'dexterity', 'zz'], '5': ['con', 'wis', 'cha', 'int'] } } },
        skills: { athletics: { rank: pick(d, [0, 1, 4]) }, arcana: { rank: pick(d, [2, 3]) } },
        resources: { heroPoints: { value: int(d, 4) } },
      },
      items: [
        item('ancestry', ancestry.name),
        item('heritage', named(ancestry.heritages)),
        item('background', named(P.backgrounds), {
          boosts: { '0': { selected: 'str' }, '1': { selected: 'con' }, '2': {} },
        }),
        item('class', klass.name),
        item('lore', 'Sailing Lore'),
        ...Array.from({ length: int(d, 5) }, () =>
          item('feat', named(P.feats), {
            location: pick(d, ['', 'class-2', 'abcdefghij012345']),
            category: pick(d, ['', 'classfeature', 'bonus']),
          }),
        ),
        ...Array.from({ length: int(d, 4) }, () => item('spell', named(P.spells), { description: { value: html } })),
        ...Array.from({ length: int(d, 4) }, () =>
          item(pick(d, ['weapon', 'armor', 'equipment']), named([...P.weapons, ...P.armor, ...P.gear]), {
            quantity: pick(d, [1, 2]),
            bulk: pick(d, [{ value: 1 }, 2, undefined]),
            equipped: pick(d, [{ inSlot: true }, { carryType: 'held' }, {}]),
          }),
        ),
        item('treasure', pick(d, ['Gold Pieces', 'Silver Pieces', 'Platinum', 'Copper bits', 'Gem']), { quantity: 7 }),
      ],
    });
  }
  if (kind === 2) {
    const ancestry = pick(d, P.ancestries);
    const klass = pick(d, P.classes);
    const some3 = (list: readonly { name: string }[]) => Array.from({ length: int(d, 4) }, () => named(list));
    return JSON.stringify({
      success: true,
      build: {
        name: pick(d, names),
        level: pick(d, [1, 4, 12, 25]),
        ancestry: ancestry.name,
        heritage: named(ancestry.heritages),
        background: named(P.backgrounds),
        class: klass.name,
        languages: ['Common', 'Elven'],
        deity: pick(d, ['Not set', 'Desna', '']),
        keyability: pick(d, ['str', 'wis', '']),
        abilities: {
          str: 18,
          dex: 14,
          con: pick(d, [9, 12]),
          ...(chance(d, 60)
            ? {
                breakdown: {
                  ancestryBoosts: ['Str'],
                  ancestryFree: ['Dex', 'Zz'],
                  ancestryFlaws: chance(d, 50) ? ['Con'] : [],
                  backgroundBoosts: ['Wis', 'Str'],
                  classBoosts: chance(d, 60) ? ['Str'] : [],
                  mapLevelledBoosts: { '1': ['Str', 'Dex', 'Con', 'Wis'], '5': ['Str', 'Int', 'Cha', 'Dex'] },
                },
              }
            : {}),
        },
        proficiencies: { athletics: pick(d, [2, 6, 8]), stealth: 4, arcana: 0 },
        lores: [['Warfare', 2], ['Tea Lore', 4], []],
        feats: Array.from({ length: int(d, 6) }, () => [
          named(P.feats),
          null,
          pick(d, ['Ancestry Feat', 'Class Feat', 'Skill Feat', 'General Feat', 'Awarded Feat', 'Archetype Feat']),
          pick(d, [1, 2, 3]),
          pick(d, ['', 'Background Feat']),
        ]),
        equipment: some3(P.gear).map((n) => [n, pick(d, [1, 4])]),
        weapons: some3(P.weapons).map((n) => ({ name: n, qty: 1, display: pick(d, ['', 'Old Faithful']) })),
        armor: some3(P.armor).map((n) => ({ name: n, worn: chance(d, 50) })),
        money: { gp: 12, sp: 3 },
        spellCasters: [{ magicTradition: pick(d, ['arcane', 'x']), spells: [{ spellLevel: 0, list: some3(P.spells) }] }],
        focus: { arcane: { int: { focusCantrips: some3(P.spells), focusSpells: some3(P.spells) } } },
        focusPoints: int(d, 5),
      },
    });
  }
  if (kind === 3) {
    const species = pick(d, D5.species);
    const klass = pick(d, D5.classes);
    const spell = () => ({ definition: { name: named(D5.spells) }, prepared: chance(d, 50) });
    return JSON.stringify({
      data: {
        name: pick(d, names),
        stats: ABILITIES.map((_, i) => ({ id: i + 1, value: pick(d, [8, 13, 16, null]) })),
        bonusStats: [{ id: 2, value: 1 }],
        overrideStats: [{ id: 3, value: pick(d, [19, null]) }],
        modifiers: {
          race: [
            { type: 'bonus', subType: 'strength-score', value: 2 },
            { type: 'proficiency', subType: 'stealth' },
            { type: 'expertise', subType: 'arcana' },
            { type: 'language', friendlySubtypeName: 'Gnomish' },
          ],
        },
        race: {
          baseRaceName: chance(d, 80) ? species.name : 'Owlin',
          fullName: `${species.options?.choices[0]?.name ?? 'Deep'} ${species.name}`,
        },
        background: { definition: { name: named(D5.backgrounds), description: html } },
        classes: [
          { level: 3, definition: { name: pick(d, D5.classes).name } },
          {
            level: 5,
            isStartingClass: true,
            definition: { name: chance(d, 90) ? klass.name : 'Artificer' },
            subclassDefinition: klass.subclasses.length ? { name: named(klass.subclasses) } : null,
          },
        ],
        feats: Array.from({ length: int(d, 3) }, () => ({ definition: { name: named(D5.feats), description: html } })),
        classSpells: [{ spells: [spell(), spell()] }],
        spells: { race: [spell()], item: null },
        inventory: Array.from({ length: int(d, 4) }, () => ({
          definition: { name: named([...D5.weapons, ...D5.armor, ...D5.gear]), weight: 3 },
          quantity: 2,
          equipped: chance(d, 50),
        })),
        currencies: { gp: 9 },
        notes: { backstory: html, allies: 'Friends', otherNotes: 'More' },
        traits: { personalityTraits: 'Bold', flaws: 'Rash' },
        hair: 'red',
        eyes: 'green',
        currentXp: 500,
        temporaryHitPoints: 4,
        inspiration: chance(d, 50),
        deathSaves: { successCount: 1, failCount: null },
      },
    });
  }
  return pick(d, ['not json', '{}', '[1,2]', '{"format":"rmhcharacters","characters":[null,{"system":"x"}]}']);
}

const kinds = [
  'spell',
  'feat',
  'item',
  'weapon',
  'armor',
  'class',
  'subclass',
  'species',
  'ancestry',
  'background',
  'heritage',
  'archetype',
  'other',
];

function advice(d: Dice, c: Character) {
  const data = c.system === 'dnd5e' ? DND5E_DATA : PF2E_DATA;
  const pf = PF2E_DATA;
  const lists: { name: string }[][] = [
    data.spells,
    data.feats,
    data.weapons,
    data.armor,
    data.gear,
    data.classes,
    data.classes.flatMap((k): { name: string }[] => k.subclasses ?? []),
    data.backgrounds,
    c.system === 'dnd5e' ? DND5E_DATA.species : pf.ancestries,
    pf.versatileHeritages,
  ];
  const at = int(d, lists.length);
  const kind = ['spell', 'feat', 'weapon', 'armor', 'item', 'class', 'subclass', 'background', 'species', 'heritage'][at]!;
  return {
    kind: chance(d, 75) ? kind : pick(d, kinds),
    name: chance(d, 85) ? pick(d, lists[at]!).name : pick(d, ['Bag of Holding', '']),
    why: 'It fits.',
  };
}

function request(d: Dice, c: Character) {
  const ability = pick(d, ABILITIES);
  return pick(d, [
    { kind: 'skill' as const, key: pick(d, [...PF2E_SKILLS, ...DND5E_SKILLS.map((s) => s.id), 'Warfare Lore']) },
    { kind: 'check' as const, ability },
    { kind: 'save' as const, ability: pick(d, [ability, 'fortitude' as const, 'will' as const, 'reflex' as const]) },
    { kind: 'attack' as const, index: int(d, 3) },
    { kind: 'damage' as const, index: int(d, 3), critical: chance(d, 50) },
    { kind: 'initiative' as const },
    { kind: 'perception' as const },
    { kind: 'strike' as const, index: int(d, c.system === 'pf2e' ? 4 : 2), map: pick(d, [0, 1, 2] as const) },
    { kind: 'free' as const, notation: '2d6', ...(chance(d, 50) ? { as: 'hitDie' as const } : {}) },
  ]);
}

function derived(c: Character) {
  const common = { pending: pending(c, c.system === 'dnd5e' ? DND5E_DATA : PF2E_DATA) };
  if (c.system === 'dnd5e') {
    const D = DND5E_DATA;
    const scores = d5.abilityScores(c, D);
    return {
      ...common,
      summary: partySummary(c, D),
      scores,
      level: d5.totalLevel(c),
      cost: d5.pointBuyCost(c.baseAbilities),
      saves: d5.saveProficiencies(c, D),
      skills: d5.skillLines(c, D),
      hp: d5.maxHp(c, D),
      hitDice: d5.hitDice(c, D),
      ac: d5.armorClass(c, D),
      speed: d5.speed(c, D),
      initiative: d5.initiative(c, D),
      casters: d5.casters(c, D).map(({ casting, ...k }) => ({ ...k, list: casting.list })),
      slots: d5.spellSlots(c, D),
      pact: d5.pactSlots(c),
      maxSpell: d5.maxSpellLevel(c, D),
      always: d5.alwaysPreparedSpells(c, D),
      attacks: d5.attacks(c, D),
      features: d5.features(c, D),
      resources: d5.resources(c, D),
      tracked: rest.trackableResources(c, D),
      used: rest.clampResourcesUsed(c, D),
      left: rest.hitDiceLeft(c, D),
      previews: D.classes.map((k) => d5.previewLevelUp(c, D, k.id)),
      multi: D.classes.filter((k) => d5.meetsMulticlass(c, D, k)).map((k) => k.id),
      feats: d5.eligibleFeats(c, D, ['general', 'epic-boon', 'origin']).map((f) => f.id),
      asiSlots: d5.asiSlots(c, D),
      issues: d5.validate(c, D),
    };
  }
  const D = PF2E_DATA;
  return {
    ...common,
    summary: partySummary(c, D),
    mods: p2.attributeMods(c),
    partial: p2.partialBoosts(c),
    skills: p2.skillLines(c, D),
    hp: p2.maxHp(c, D),
    fortitude: p2.save(c, D, 'fortitude'),
    reflex: p2.save(c, D, 'reflex'),
    will: p2.save(c, D, 'will'),
    perception: p2.perception(c, D),
    classDc: p2.classDc(c, D),
    ac: p2.armorClass(c, D),
    speed: p2.speed(c, D),
    bulk: p2.bulk(c),
    strikes: p2.strikes(c, D),
    casting: p2.spellcasting(c, D),
    focus: p2.focusPointsMax(c),
    slots: p2.featSlots(c, D),
    increases: p2.skillIncreaseLevels(c, D),
    eligible: p2.featSlots(c, D).map((s) => p2.eligibleFeats(c, D, s).map((f) => f.id)),
    preview: p2.previewLevelUp(c, D),
    issues: p2.validate(c, D),
  };
}

type State = { c: unknown; out: unknown };
type Act = Record<string, unknown> & { seed: number };

async function after(state: State, act: Act): Promise<State | null> {
  fix(act.seed);
  const c = state.c as Character | null;
  const keep = (out: unknown, next: unknown = state.c): State => ({ c: next, out });
  if ('new' in act) return keep(null, newCharacter(act.new as 'dnd5e'));
  if ('normalize' in act) {
    const next = normalizeCharacter(act.normalize);
    return next && keep(null, next);
  }
  if ('import' in act) {
    try {
      const { characters, source } = await importText(act.import as string);
      const all = dedupeIds(characters, c ? [c] : []);
      return keep({ source, all }, all[0]);
    } catch (e) {
      return keep({ error: (e as Error).message });
    }
  }
  if ('free' in act) {
    const r = rollFree(act.free as string, words);
    if (!r.ok) return keep({ error: r.error });
    return keep({ outcome: r.outcome, text: formatOutcome(r.outcome, { exhaustion: 'tired' }) });
  }
  if ('d20' in act) {
    const o = rollD20(act.d20 as { bonus: number }, words);
    return keep({ outcome: o, text: formatOutcome(o, { exhaustion: 'tired' }) });
  }
  if ('damage' in act) {
    const { text, critical, double } = act.damage as { text: string; critical: boolean; double: boolean };
    const o = rollDamage(text, { critical, doubleTotal: double }, words);
    return o && keep({ outcome: o, text: formatOutcome(o) });
  }
  if (!c) return null;
  if ('derive' in act) return keep(derived(c));
  if ('export' in act) {
    try {
      const f = await exportCharacter(c, act.export as 'native');
      const body = f.mime === 'application/json' ? JSON.parse(f.body) : f.body;
      return keep({ filename: f.filename, mime: f.mime, body });
    } catch (e) {
      return keep({ error: (e as Error).message });
    }
  }
  if ('back' in act) {
    // Out to another format and in again.
    try {
      const f = await exportCharacter(c, act.back as 'native');
      let body = f.body;
      if (act.bare && f.mime === 'application/json') {
        const json = JSON.parse(body);
        delete json.flags;
        body = JSON.stringify(json);
      }
      const { characters, source } = await importText(body);
      return keep({ source }, characters[0]);
    } catch (e) {
      return keep({ error: (e as Error).message });
    }
  }
  if ('bundle' in act) return keep(JSON.parse(rosterBundle([c, c]).body));
  if ('sheet' in act) return keep(await advisorSheet(c));
  if ('ask' in act) {
    const req = act.ask as Parameters<typeof modifierFor>[1];
    const data = c.system === 'dnd5e' ? DND5E_DATA : PF2E_DATA;
    const label = labelFor(req);
    return keep({
      modifier: modifierFor(c, req, data),
      damage: damageTextFor(c, req, data),
      label,
      parsed: parseLabel(label),
    });
  }
  if ('advice' in act) {
    const rec = act.advice as { kind: 'spell'; name: string; why: string };
    const data = c.system === 'dnd5e' ? DND5E_DATA : PF2E_DATA;
    const found = resolveRecommendation(rec, c, data);
    const action = found.action && { label: found.action.label, done: found.action.done };
    return keep({ ...found, action }, found.action ? found.action.apply(c) : c);
  }
  if (c.system !== 'dnd5e') return null;
  const D = DND5E_DATA;
  if ('long' in act) return keep(null, rest.applyLongRest(c, D));
  if ('short' in act) {
    const input = act.short as { spent: [number, number][]; healing: number };
    const spent = Object.fromEntries(input.spent);
    return keep(rest.spendable(c, D, spent), rest.applyShortRest(c, D, { spent, healing: input.healing }));
  }
  if ('uses' in act) {
    const { at, left } = act.uses as { at: number; left: number };
    const r = rest.trackableResources(c, D)[at];
    if (!r) return null;
    const next = rest.setUsesLeft(c, r, left);
    return keep(rest.usesLeft(next, r), next);
  }
  return null;
}

function acts(d: Dice, c: Character | null): Record<string, unknown> {
  const formats = ['native', 'foundry', 'pathbuilder', 'markdown'];
  const roll = int(d, 100);
  if (!c || roll < 9) {
    if (chance(d, 8)) return { new: pick(d, ['dnd5e', 'pf2e']) };
    return { normalize: chance(d, 55) ? raw5e(d) : chance(d, 96) ? rawPf(d) : { system: 'other' } };
  }
  if (roll < 24) return { derive: true };
  if (roll < 30) return { export: pick(d, formats) };
  if (roll < 37) return { back: pick(d, formats), bare: chance(d, 70) };
  if (roll < 39) return { bundle: true };
  if (roll < 44) return { sheet: true };
  if (roll < 56) return { advice: advice(d, c) };
  if (roll < 64) return { ask: request(d, c) };
  if (roll < 70) return { long: true };
  if (roll < 77)
    return { short: { spent: [[pick(d, [6, 8, 10, 12]), int(d, 4)]], healing: int(d, 30) } };
  if (roll < 82) return { uses: { at: int(d, 4), left: int(d, 6) - 1 } };
  if (roll < 90) return { import: foreign(d) };
  if (roll < 93)
    return {
      free: pick(d, ['d20', '4d6kh3', '2d20kl1+5-2', '3d10!', 'd%', '8d6dl2+1d4', '2d8dh1', '60d6', '1d200', 'x', '', '5d2!+3', '0d6', '1d6+', '21d1', '4d6kh5']),
    };
  if (roll < 96)
    return {
      d20: {
        bonus: int(d, 14) - 3,
        mode: pick(d, ['normal', 'advantage', 'disadvantage']),
        exhaustion: int(d, 3),
        attack: chance(d, 50),
        ...(chance(d, 50) ? { dc: 5 + int(d, 25) } : {}),
      },
    };
  return {
    damage: {
      text: pick(d, ['1d8 +3 Slashing (1d10 two-handed)', '4 Bludgeoning', '1d6 -1 P', '2d6+1d4 + 2 Fire', 'none', '30d6 B', '1d4 S']),
      critical: chance(d, 40),
      double: chance(d, 40),
    },
  };
}

/** `trace-lines.ts` asks for a generator that is not async: each game is played first. */
async function play(seed: number) {
  const d = seededWords(seed * 7919 + 13);
  for (let i = 0; i < 8; i++) d();
  let state: State = { c: null, out: null };
  const played: [unknown, unknown][] = [[state, undefined]];
  for (let i = 0; i < 60; i++) {
    const act = sorted({ ...acts(d, state.c as Character | null), seed: seed * 1000 + i + 1 }) as Act;
    const next = await after(state, act);
    if (next) state = next;
    played.push([act, next]);
  }
  return played;
}

const games = new Map<number, [unknown, unknown][]>();
const [, , , count = '12', from] = process.argv;
const step = from ? (await import('node:os')).availableParallelism() : 1;
for (let seed = from ? Number(from) : 1; seed <= Number(count); seed += step) games.set(seed, await play(seed));

export function* trace(seed: number): Generator<[act: unknown, state: unknown] | [start: unknown]> {
  const [start, ...rest] = games.get(seed)!;
  yield [start![0]];
  yield* rest as [unknown, unknown][];
}
