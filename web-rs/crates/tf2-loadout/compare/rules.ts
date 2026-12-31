/** A catalog, a loadout and everything the page asks of them. */
import { Group, Mesh, MeshStandardMaterial, Texture } from 'three';
import { applyFestive, applyTeam, applyTint, applyPaintTexture } from '@/components/tf2-hud/loadout/model-utils';
import { isHeldSlot, tauntEffectOf, tauntItemOf, tauntWeaponOf, wornItems } from '@/components/tf2-hud/loadout/worn';
import { ASSISTANT_LIMITS, heuristicSuggest, validateActions, wordsOf } from '@/lib/tf2-loadout/ai-core';
import { bodygroupsOf, classVariant, merge } from '@/lib/tf2-loadout/bodygroups';
import {
  ITEM_SLOTS,
  MAX_SEED,
  QUALITIES,
  RARITIES,
  TF_CLASSES,
  cosmeticSlotKeys,
  effectsForItem,
  iconUrl,
  itemsForSlot,
  modelItemId,
  qualityAccent,
  slotFor,
  syncedIconUrl,
  weaponSlotsFor,
  type Bodygroups,
  type Catalog,
  type LoadoutSlots,
} from '@/lib/tf2-loadout/catalog-types';
import { compactPlacement, resolvePlacement } from '@/lib/tf2-loadout/fx';
import { KILLSTREAKER_SYSTEMS, killstreakerSystem, sheenColor } from '@/lib/tf2-loadout/killstreak';
import { hasDraft, loadDraft, presetOn, saveDraft, switchPreset } from '@/lib/tf2-loadout/local-drafts';
import { rarityBackground, rarityColor, tierName } from '@/lib/tf2-loadout/rarity';
import {
  clashesWithWorn,
  equipInto,
  loadoutWarnings,
  stockLoadout,
  withSupportedOptions,
  type LoadoutWarning,
} from '@/lib/tf2-loadout/rules';
import { sampleInventory } from '@/lib/tf2-loadout/sample';
import { teamTextureIndexes } from '@/lib/tf2-loadout/team-skins';
import { animUrl, classClips, clipLabel, stanceClipFor, tauntClip, type AnimIndex } from '@/lib/tf2-loadout/use-anims';
import type { CatalogIndex } from '@/lib/tf2-loadout/use-catalog';
import { classModel, modelUrl, pickModel } from '@/lib/tf2-loadout/use-models';
import { slotProblem } from '@/lib/tf2-loadout/validate';
import type { Case } from '../../../../scripts/web-rs/compare';
import { catalogOf, dice, near, slotsOf, type Dice } from './base';

export const KEPT = 12;

const kept = new Map<string, string>();
Object.assign(globalThis, {
  localStorage: { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => void kept.set(k, v) },
});

const byId = <T extends { id: number }>(all: readonly T[] | undefined) => {
  const map = new Map((all ?? []).map((one) => [one.id, one]));
  return (id: number) => map.get(id);
};
const indexOf = (catalog: Catalog): CatalogIndex => ({
  catalog,
  item: byId(catalog.items),
  paint: byId(catalog.paints),
  effect: byId(catalog.effects),
  kit: byId(catalog.kits),
});
const rows = (slots: LoadoutSlots) => Object.entries(slots);
const warning = (w: LoadoutWarning) =>
  w.kind === 'cosmetic-limit'
    ? ['many', w.count]
    : w.kind === 'overlap'
      ? ['over', w.a, w.b]
      : w.kind === 'duplicate'
        ? ['twice', w.item]
        : ['class', w.item];

const PARTS = [0.2, 0.5, 1];
/** A material's notes as the converter writes them. */
function extrasOf(d: Dice) {
  const maybe = (key: string, chance: number, value: () => unknown) => (d.odds(chance) ? { [key]: value() } : {});
  const color = () => (d.odds(0.1) ? [1, 1] : PARTS.map(() => d.next()));
  const tints = () => ({ ...maybe('tintDefault', 0.5, color), ...maybe('tintReplace', 0.5, () => d.next()) });
  return {
    ...maybe('tint', 0.7, () => true),
    ...tints(),
    ...maybe('tintWhole', 0.2, () => true),
    ...maybe('festive', 0.2, () => true),
    ...maybe('attachment', 0.3, () => true),
    ...maybe('blu', 0.6, () => ({
      name: 'x_blue',
      ...maybe('baseColorTexture', 0.6, () => d.upTo(4)),
      ...maybe('emissiveTexture', 0.3, () => d.upTo(4)),
      ...tints(),
      ...maybe('baseColor', 0.4, color),
    })),
  };
}

function dress(
  extras: ReturnType<typeof extrasOf>[],
  maps: boolean[],
  blu: boolean,
  ready: number[],
  tint?: string,
  festive?: boolean,
) {
  const own = { map: new Texture(), emissive: new Texture() };
  const materials = extras.map(
    (userData, i) => new MeshStandardMaterial({ map: maps[i] ? own.map : null, emissiveMap: own.emissive, userData }),
  );
  const root = new Group();
  materials.forEach((material) => root.add(new Mesh(undefined, material)));
  const textures = new Map(ready.map((at) => [at, new Texture()]));
  const at = (texture: Texture | null) => [...textures].find(([, had]) => had === texture)?.[0] ?? null;
  const asked = teamTextureIndexes(root);
  applyTeam(root, blu ? 'blu' : 'red', textures);
  applyTint(root, tint);
  applyFestive(root, festive);
  const looks = materials.map((m) => {
    const u = m.userData.paintUniforms as
      | {
          uPaint: { value: { toArray(): number[] } };
          uPaintReplace: { value: number };
          uPaintMasked: { value: number };
        }
      | undefined;
    return [
      at(m.map),
      at(m.emissiveMap),
      m.color.toArray().map(near),
      u ? [u.uPaint.value.toArray().map(near), near(u.uPaintReplace.value), u.uPaintMasked.value === 1] : null,
      m.visible,
    ];
  });
  // Which one a war paint goes on, asked of the file as it was.
  const fresh = extras.map(
    (userData, i) =>
      new MeshStandardMaterial({ map: maps[i] ? own.map : null, userData: { attachment: userData.attachment } }),
  );
  const plain = new Group();
  fresh.forEach((material) => plain.add(new Mesh(undefined, material)));
  const paint = new Texture();
  applyPaintTexture(plain, paint);
  const painted = fresh.findIndex((m) => m.map === paint);
  return [asked, looks, painted < 0 ? null : painted];
}

const CLIPS = [
  'idle',
  'stand_melee',
  'stand_secondary',
  'stand_primary',
  'taunt_rps',
  'taunt1',
  'taunt_a_b',
  'pyro_taunt_x',
  'run2',
  'run_2',
  'run10',
  'tauntx',
  'notaunt',
];

export function* cases(count: number): Generator<Case> {
  for (let i = 0; i < count; i++) {
    const d = dice(i * 7919 + 13);
    const catalog = catalogOf(d);
    const idx = indexOf(catalog);
    const cls = d.pick(TF_CLASSES);
    const slots = slotsOf(d, catalog);
    const key = d.pick(['cosmetic1', 'cosmetic3', 'cosmetic12', 'primary', 'melee', 'taunt1', 'taunt2']);
    const item = idx.item(d.pick(catalog.items).id)!;
    const held = d.pick([null, 'primary', 'secondary', 'melee'] as const);
    const keeps = d.pick([undefined, 'none', 'primary', 'secondary', 'melee'] as const);
    const known = cosmeticSlotKeys(slots, d.upTo(9));
    const message = d.pick([
      'a RED team hat and the gibus',
      'Spooky dog of-doom!',
      'x_ray gun',
      'the best class',
      'élite wrench 12 scatter',
      'ghastly ghastly PYRO pyro',
    ]);
    const wishes = Array.from({ length: d.upTo(15) }, () => ({
      ...(d.odds(0.9) ? { item: d.odds(0.1) ? 5 : d.pick(catalog.items).id } : {}),
      ...(d.odds(0.6)
        ? {
            slot: d.pick([
              ...ITEM_SLOTS,
              'cosmetic1',
              'cosmetic0',
              'cosmetic99',
              'cosmetic123',
              'cosmetic',
              'taunt1',
              'taunt9',
              'taunt12',
            ]),
          }
        : {}),
      ...(d.odds(0.4) ? { paint: d.pick([7, 8, 9]) } : {}),
      ...(d.odds(0.4) ? { effect: 10 + d.upTo(7) } : {}),
    }));
    const models = catalog.items.flatMap((it) =>
      ['', `_${cls}`, `_${cls}_s1`, '_s1', '_s2'].filter(() => d.odds(0.3)).map((end) => it.id + end),
    );
    if (d.odds(0.5)) models.push(`class_${cls}`);
    const ids = new Set(models);
    const clips = CLIPS.filter(() => d.odds(0.6));
    const anims: AnimIndex = { idle: 'idle', clips: { [cls]: clips }, taunts: { [item.id]: { [cls]: d.pick(CLIPS) } } };
    const picked = d.pick([null, ...CLIPS]);
    const extras = [0, 1, 2].map(() => extrasOf(d));
    const maps = extras.map(() => d.odds(0.7));
    const [blu, ready, tint, festive] = [
      d.odds(0.6),
      [0, 1, 2, 3].filter(() => d.odds(0.6)),
      d.pick([undefined, '#ff69b4', '#0a0b0c']),
      d.odds(0.5),
    ];
    const other = d.pick(TF_CLASSES);
    const [first, second] = [d.upTo(4), d.upTo(4)];
    const place = { x: d.range(-3, 3), y: d.pick([0, 0.0005, 0.25]), z: d.range(-3, 3), s: d.pick([1, 0.1, 9, 1.5]) };
    const alpha = d.pick([1, 0.5, 0.35, 0.125]);

    const worn = wornItems(idx, cls, slots, known, held, keeps);
    const { slots: equipped, removed } = equipInto(catalog, slots, key, item, false);
    const suggested = heuristicSuggest(catalog, cls, message, slots);
    let applied = { ...slots };
    for (const a of suggested.actions) {
      applied = equipInto(catalog, applied, a.slot, idx.item(a.item)!, true).slots;
      applied[a.slot] = {
        item: a.item,
        ...(a.paint !== undefined ? { paint: a.paint } : {}),
        ...(a.effect !== undefined ? { effect: a.effect } : {}),
      };
    }
    const sample = sampleInventory(catalog, cls, (id) => ids.has(String(id)));
    const allClips = classClips(anims, cls);
    const taunting = tauntClip(anims, item.id, cls);
    const stance = worn.find((w) => w.stance)?.stance;

    kept.clear();
    if (d.odds(0.1)) kept.set('rmh-tf2-loadout-drafts', d.pick(['{', 'null', '7']));
    const had = kept.get('rmh-tf2-loadout-drafts') ?? null;
    const drafts: unknown[] = [hasDraft(cls)];
    saveDraft(cls, slots);
    saveDraft(other, equipped);
    drafts.push(
      hasDraft(cls),
      rows(loadDraft(cls)),
      rows(loadDraft(other)),
      rows(switchPreset(cls, first, slots) ?? {}),
    );
    drafts.push(
      rows(switchPreset(other, second, equipped) ?? {}),
      presetOn(cls),
      rows(switchPreset(cls, second, equipped) ?? {}),
      presetOn(cls),
    );
    // As text too: each version reads what the other wrote.
    const texts = [...kept.values()].map((text) => JSON.parse(text) as unknown);

    yield {
      ask: {
        catalog: JSON.stringify(catalog),
        slots: JSON.stringify(slots),
        ...{
          cls,
          key,
          item: item.id,
          held,
          keeps,
          known,
          message,
          wishes,
          models,
          anims: JSON.stringify(anims),
          picked,
        },
        ...{
          extras: JSON.stringify(extras),
          maps,
          blu,
          ready,
          tint,
          festive,
          other,
          first,
          second,
          place,
          alpha,
          had,
          constants: i === 0,
        },
      },
      got: {
        class: {
          stock: rows(stockLoadout(catalog, cls)),
          weapons: weaponSlotsFor(catalog, cls),
          items: itemsForSlot(catalog, cls, key).map((it) => it.id),
          sample: [rows(sample.slots), sample.cosmeticKeys, sample.backpack.map((it) => it.id)],
          variant: classVariant(cls),
        },
        items: catalog.items.map((it) => [
          [iconUrl(it), modelItemId(it), slotFor(it, cls), tierName(it), qualityAccent(it.q)],
          effectsForItem(catalog, it, cls).map((e) => e.id),
          [undefined, 0, 1, 7].map((style) => bodygroupsOf(it, style) ?? null),
          clashesWithWorn(catalog, slots, key)(it),
          pickModel(ids, it.id, cls, 1),
          pickModel(ids, it.id, undefined, 2),
          pickModel(ids, it.id, cls, 0),
        ]),
        slots: {
          warnings: loadoutWarnings(catalog, cls, slots).map(warning),
          problem: slotProblem(catalog, cls, slots),
          supported: rows(withSupportedOptions(catalog, slots)),
          keys: cosmeticSlotKeys(slots),
          equip: [rows(equipped), removed.map((it) => it.id)],
          taunt: [tauntItemOf(slots) ?? null, tauntWeaponOf(idx, item.id), tauntEffectOf(idx, slots)?.id ?? null],
          groups: merge(worn.map((w) => w.bodygroups as Bodygroups | undefined)),
          worn: worn.map((w) => [
            ...[
              w.slotKey,
              w.itemId,
              w.stance ?? null,
              w.style ?? null,
              w.bodygroups ?? null,
              w.tint ?? null,
              w.paint ?? null,
              !!w.festive,
            ],
            w.effect ? [w.effect.id, w.effect.suffix ?? null, Object.values(w.effect.placement).map(near)] : null,
          ]),
        },
        assistant: {
          words: wordsOf(message),
          wishes: validateActions(catalog, cls, wishes, slots),
          suggested: suggested.actions,
          applied: rows(applied),
        },
        models: [
          classModel(ids, cls),
          taunting,
          allClips,
          clipLabel(picked ?? ''),
          (picked && allClips.includes(picked) ? picked : null) ?? taunting ?? stanceClipFor(allClips, cls, stance),
        ],
        dress: dress(extras, maps, blu, ready, tint, festive),
        drafts,
        texts,
        fx: [
          compactPlacement(resolvePlacement(place, 'misc'), 'misc') ?? null,
          Object.values(resolvePlacement(place, 'misc')).map(near),
        ],
        constants: i
          ? null
          : [
              RARITIES.map((r) => [rarityColor(r, alpha), rarityBackground(r)]),
              [0, 1, 4, 7, 8].map((id) => [2, 3].map((team) => sheenColor(id, team)?.map(near) ?? null)),
              [2001, 2002, 2008].map((id) => [4, 5, 9, 10].map((kills) => killstreakerSystem(id, kills) ?? null)),
              KILLSTREAKER_SYSTEMS,
              [modelUrl('5'), animUrl('spy', 'x'), syncedIconUrl(5)],
              [
                MAX_SEED,
                ASSISTANT_LIMITS.message,
                ASSISTANT_LIMITS.history,
                ASSISTANT_LIMITS.historyChars,
                QUALITIES.length,
              ],
              ITEM_SLOTS.map((key) => isHeldSlot(key)),
            ],
      },
    };
  }
}
