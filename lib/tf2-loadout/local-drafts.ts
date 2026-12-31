/**
 * Per-class loadout drafts in localStorage, so the builder keeps what you were
 * working on for each class without an account. Signing in adds saving,
 * sharing and the workshop; it is never needed to build.
 */

import { readJson, writeJson } from '@/lib/core/persist';
import type { LoadoutSlots, TfClass } from './catalog-types';

const KEY = 'rmh-tf2-loadout-drafts';

type Drafts = Partial<Record<TfClass, LoadoutSlots>>;

/** A list is an object too, but what is put on one by name is not in its JSON. */
const isRecord = (v: unknown) => v !== null && typeof v === 'object' && !Array.isArray(v);

function read(): Drafts {
  return readJson<Drafts>(
    KEY,
    {},
    {
      validate: (v) => (isRecord(v) ? (v as Drafts) : undefined),
    },
  );
}

export function loadDraft(cls: TfClass): LoadoutSlots {
  return read()[cls] ?? {};
}

/**
 * Whether this class has ever been edited here. A class with no draft starts from its stock
 * loadout; one the player emptied on purpose keeps an empty draft, so it stays empty.
 */
export function hasDraft(cls: TfClass): boolean {
  return read()[cls] !== undefined;
}

export function saveDraft(cls: TfClass, slots: LoadoutSlots): void {
  // Storage unavailable (private mode, quota): the draft just isn't kept.
  const all = read();
  all[cls] = slots;
  writeJson(KEY, all);
}

/* ── TF2's loadout presets, A to D ── */

const PRESETS_KEY = 'rmh-tf2-loadout-presets';

interface Presets {
  /** The one whose items are the class's draft. */
  on: number;
  /** What the others hold; a preset never opened has nothing here. */
  kept: Record<string, LoadoutSlots>;
}

const readPresets = () =>
  readJson<Partial<Record<TfClass, Presets>>>(
    PRESETS_KEY,
    {},
    {
      validate: (v) => (isRecord(v) ? (v as Partial<Record<TfClass, Presets>>) : undefined),
    },
  );

/** The class's preset in use, 0 to 3. */
export const presetOn = (cls: TfClass): number => readPresets()[cls]?.on ?? 0;

/** Puts the class on preset `to`, keeping `slots` as the one it leaves. Returns what `to` holds, null when it was never used. */
export function switchPreset(cls: TfClass, to: number, slots: LoadoutSlots): LoadoutSlots | null {
  const all = readPresets();
  const { on, kept } = all[cls] ?? { on: 0, kept: {} };
  if (to === on) return slots;
  const next = kept[to] ?? null;
  all[cls] = { on: to, kept: { ...kept, [on]: slots } };
  writeJson(PRESETS_KEY, all);
  return next;
}
