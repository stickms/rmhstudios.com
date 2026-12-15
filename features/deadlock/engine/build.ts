/**
 * Members' own Deadlock builds: their shape, the cleanup every write goes through, the share code, the conversion of an
 * in-game build and the plain-text export. Client-safe and pure; the store is `builds.server.ts`.
 *
 * A build is a hero, a name, a description, up to eight named phases of items (each item with an optional note) and an
 * ability order (ability ids in the order points go in, unlocks included, as the game's own builds list them).
 *
 * Export. Valve offers no way to write a build into the game, so a build leaves the site three ways: its link (when it
 * is unlisted or public), its share code (`DLB1.` and the build as compact JSON in base64url, pasted anywhere and
 * imported back here), and its text (the item list in order, to rebuild it in the game's editor). A build imported
 * from the game keeps the in-game id, which the game's build browser finds.
 */
import type { BuildPhase } from './meta';

export const BUILD_VISIBILITIES = ['PRIVATE', 'UNLISTED', 'PUBLIC'] as const;
export type BuildVisibility = (typeof BUILD_VISIBILITIES)[number];

export const BUILD_SOURCES = ['site', 'game', 'advisor', 'code'] as const;
export type BuildSource = (typeof BUILD_SOURCES)[number];

export const BUILD_LIMITS = {
  name: 80,
  description: 2000,
  phases: 8,
  phaseName: 40,
  phaseNote: 400,
  itemsPerPhase: 24,
  itemNote: 160,
  abilityOrder: 32,
} as const;

/** What a member edits: everything but the owner, the counts and the dates. */
export interface BuildDraft {
  heroId: number;
  name: string;
  description: string;
  phases: BuildPhase[];
  abilityOrder: number[];
}

/** A build as the pages show it. */
export interface MemberBuild extends BuildDraft {
  id: string;
  slug: string;
  visibility: BuildVisibility;
  source: BuildSource;
  gameBuildId: number | null;
  gameVersion: number | null;
  saveCount: number;
  forkCount: number;
  /** The build it was copied from, when that one is still visible to the reader. */
  forkOf: { slug: string; name: string } | null;
  owner: { id: string; name: string; handle: string | null; image: string | null };
  /** Whether the reader owns it, saved it, and may still change it (not removed by a moderator). */
  mine: boolean;
  saved: boolean;
  removed: boolean;
  /** Seconds since 1970. */
  createdAt: number;
  updatedAt: number;
}

/** A row in a list of builds. */
export interface MemberBuildSummary {
  slug: string;
  heroId: number;
  name: string;
  visibility: BuildVisibility;
  source: BuildSource;
  /** The first items, for a glance. */
  items: number[];
  saveCount: number;
  ownerName: string;
  ownerHandle: string | null;
  removed: boolean;
  updatedAt: number;
}

export interface MemberBuildPage {
  builds: MemberBuildSummary[];
  next: number | null;
}

/* ------------------------------------------------------------------ */
/*  Cleanup                                                            */
/* ------------------------------------------------------------------ */

type Row = Record<string, unknown>;
const isRow = (v: unknown): v is Row => !!v && typeof v === 'object' && !Array.isArray(v);
const posInt = (v: unknown): number | null =>
  typeof v === 'number' && Number.isInteger(v) && v > 0 && v <= 0xffffffff ? v : null;

/** One line of text: control characters out, runs of space folded, cut to `max`. */
export function cleanLine(v: unknown, max: number): string {
  if (typeof v !== 'string') return '';
  return Array.from(
    v
      // eslint-disable-next-line no-control-regex -- control characters are removed on purpose
      .replace(/[\u0000-\u001f\u007f]+/g, ' ')
      .replace(/\s+/g, ' ')
      .trim(),
  )
    .slice(0, max)
    .join('')
    .trim();
}

/** Text that may run over lines: control characters but newlines out, at most two blank lines together. */
export function cleanText(v: unknown, max: number): string {
  if (typeof v !== 'string') return '';
  const flat = v
    .replace(/\r\n?/g, '\n')
    // eslint-disable-next-line no-control-regex -- control characters are removed on purpose
    .replace(/[\u0000-\u0009\u000b-\u001f\u007f]+/g, ' ')
    .replace(/[ \t]+\n/g, '\n')
    .replace(/\n{3,}/g, '\n\n')
    .trim();
  return Array.from(flat).slice(0, max).join('').trim();
}

export type BuildProblem = 'hero' | 'name' | 'items';

/**
 * Any build-shaped value into a draft the store accepts, or the first problem. Phases with no items go, an item
 * repeated within a phase keeps its first place, and with `knownItems` an item the game does not have is dropped (the
 * server passes the item list; the editor, which only offers known items, need not). With `knownAbilities`, so is an
 * ability point that is not one of the hero's.
 */
export function normalizeBuild(
  raw: unknown,
  opts: { knownItems?: ReadonlySet<number>; knownAbilities?: ReadonlySet<number> } = {},
): { ok: true; draft: BuildDraft } | { ok: false; problem: BuildProblem } {
  if (!isRow(raw)) return { ok: false, problem: 'hero' };
  const heroId = posInt(raw.heroId);
  if (!heroId) return { ok: false, problem: 'hero' };
  const name = cleanLine(raw.name, BUILD_LIMITS.name);
  if (!name) return { ok: false, problem: 'name' };
  const phases: BuildPhase[] = [];
  for (const p of Array.isArray(raw.phases) ? raw.phases : []) {
    if (!isRow(p) || phases.length >= BUILD_LIMITS.phases) continue;
    const seen = new Set<number>();
    const items: BuildPhase['items'] = [];
    for (const it of Array.isArray(p.items) ? p.items : []) {
      if (!isRow(it) || items.length >= BUILD_LIMITS.itemsPerPhase) continue;
      const itemId = posInt(it.itemId);
      if (!itemId || seen.has(itemId)) continue;
      if (opts.knownItems && !opts.knownItems.has(itemId)) continue;
      seen.add(itemId);
      items.push({ itemId, note: cleanLine(it.note, BUILD_LIMITS.itemNote) || null });
    }
    if (items.length === 0) continue;
    phases.push({
      name: cleanLine(p.name, BUILD_LIMITS.phaseName),
      note: cleanText(p.note, BUILD_LIMITS.phaseNote) || null,
      items,
    });
  }
  if (phases.length === 0) return { ok: false, problem: 'items' };
  const abilityOrder = (Array.isArray(raw.abilityOrder) ? raw.abilityOrder : [])
    .map(posInt)
    .filter((a): a is number => a !== null && (!opts.knownAbilities || opts.knownAbilities.has(a)))
    .slice(0, BUILD_LIMITS.abilityOrder);
  return {
    ok: true,
    draft: { heroId, name, description: cleanText(raw.description, BUILD_LIMITS.description), phases, abilityOrder },
  };
}

/** Every item in a build, once, in the order they first appear. */
export function buildItemIds(draft: Pick<BuildDraft, 'phases'>): number[] {
  return [...new Set(draft.phases.flatMap((p) => p.items.map((i) => i.itemId)))];
}

/* ------------------------------------------------------------------ */
/*  Share code                                                         */
/* ------------------------------------------------------------------ */

export const SHARE_CODE_PREFIX = 'DLB1.';
/** Longer than any build the limits allow, so a pasted wall of text is refused before it is decoded. */
export const SHARE_CODE_MAX = 24_000;

function toBase64Url(text: string): string {
  const bytes = new TextEncoder().encode(text);
  let bin = '';
  for (const b of bytes) bin += String.fromCharCode(b);
  return btoa(bin).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

function fromBase64Url(code: string): string | null {
  if (!/^[A-Za-z0-9_-]*$/.test(code)) return null;
  try {
    const bin = atob(code.replace(/-/g, '+').replace(/_/g, '/'));
    const bytes = Uint8Array.from(bin, (c) => c.charCodeAt(0));
    return new TextDecoder('utf-8', { fatal: true }).decode(bytes);
  } catch {
    return null;
  }
}

/** A build as a share code: short keys, notes left out when empty. */
export function encodeShareCode(draft: BuildDraft): string {
  const compact = {
    h: draft.heroId,
    n: draft.name,
    ...(draft.description ? { d: draft.description } : {}),
    p: draft.phases.map((p) => {
      const items = p.items.map((i) => (i.note ? [i.itemId, i.note] : i.itemId));
      return p.note ? [p.name, items, p.note] : [p.name, items];
    }),
    ...(draft.abilityOrder.length ? { a: draft.abilityOrder } : {}),
  };
  return SHARE_CODE_PREFIX + toBase64Url(JSON.stringify(compact));
}

/** A share code back into a build-shaped value for `normalizeBuild`, or null when it is not one. */
export function decodeShareCode(code: string): unknown {
  const trimmed = code.trim();
  if (!trimmed.startsWith(SHARE_CODE_PREFIX) || trimmed.length > SHARE_CODE_MAX) return null;
  const json = fromBase64Url(trimmed.slice(SHARE_CODE_PREFIX.length));
  if (json === null) return null;
  let c: unknown;
  try {
    c = JSON.parse(json);
  } catch {
    return null;
  }
  if (!isRow(c)) return null;
  const phases = (Array.isArray(c.p) ? c.p : []).filter(Array.isArray).map((p: unknown[]) => ({
    name: p[0],
    note: p[2],
    items: (Array.isArray(p[1]) ? p[1] : []).map((i: unknown) =>
      Array.isArray(i) ? { itemId: i[0], note: i[1] } : { itemId: i },
    ),
  }));
  return { heroId: c.h, name: c.n, description: c.d, phases, abilityOrder: c.a };
}

/* ------------------------------------------------------------------ */
/*  In-game builds                                                     */
/* ------------------------------------------------------------------ */

export interface GameBuildImport {
  draft: BuildDraft;
  gameBuildId: number;
  gameVersion: number;
  authorAccountId: number;
}

/**
 * A `/v1/builds` entry (or its `hero_build`) into a draft. The ability order is the build's `currency_changes` in
 * order, one step per change, which is how the game lists unlocks and upgrades.
 */
export function gameBuildToDraft(entry: unknown): GameBuildImport | null {
  if (!isRow(entry)) return null;
  const b = isRow(entry.hero_build) ? entry.hero_build : entry;
  const gameBuildId = posInt(b.hero_build_id);
  const heroId = posInt(b.hero_id);
  if (!gameBuildId || !heroId) return null;
  const details = isRow(b.details) ? b.details : {};
  const order = isRow(details.ability_order) ? details.ability_order : {};
  const raw = {
    heroId,
    name: cleanLine(b.name, BUILD_LIMITS.name) || `Build ${gameBuildId}`,
    description: b.description,
    phases: (Array.isArray(details.mod_categories) ? details.mod_categories : []).filter(isRow).map((c) => ({
      name: c.name,
      note: c.description,
      items: (Array.isArray(c.mods) ? c.mods : [])
        .filter(isRow)
        .map((m) => ({ itemId: m.ability_id, note: m.annotation })),
    })),
    abilityOrder: (Array.isArray(order.currency_changes) ? order.currency_changes : [])
      .filter(isRow)
      .map((c) => c.ability_id),
  };
  const n = normalizeBuild(raw);
  if (!n.ok) return null;
  return {
    draft: n.draft,
    gameBuildId,
    gameVersion: posInt(b.version) ?? 0,
    authorAccountId: posInt(b.author_account_id) ?? 0,
  };
}

/* ------------------------------------------------------------------ */
/*  What a member pasted to import                                     */
/* ------------------------------------------------------------------ */

export type ImportInput =
  { kind: 'code'; code: string } | { kind: 'site'; slug: string } | { kind: 'game'; buildId: number };

export const SLUG_PATTERN = /^[a-z0-9]{6,16}$/;

/** A share code, a link to a build here, or an in-game build id (bare, or as the game and other sites write it). */
export function parseImportInput(text: string): ImportInput | null {
  const t = text.trim();
  if (!t) return null;
  if (t.startsWith(SHARE_CODE_PREFIX)) return { kind: 'code', code: t };
  const link = t.match(/\/deadlock\/b\/([a-z0-9]{6,16})(?:[/?#]|$)/);
  if (link) return { kind: 'site', slug: link[1]! };
  const id = t.match(/^(?:(?:build\s*)?(?:id)?\s*[:#]?\s*)?(\d{1,10})$/i);
  if (id) {
    const buildId = Number(id[1]);
    if (Number.isSafeInteger(buildId) && buildId > 0 && buildId <= 0xffffffff) return { kind: 'game', buildId };
  }
  return null;
}

/* ------------------------------------------------------------------ */
/*  Text export                                                        */
/* ------------------------------------------------------------------ */

export interface BuildTextNames {
  hero: string;
  item: (itemId: number) => string;
  /** The ability's slot, 1 to 4, for the order line. */
  abilitySlot: (abilityId: number) => number | null;
  phase: (index: number) => string;
  abilityLine: string;
}

/** The build as plain lines: a title, one line a phase with notes in brackets, the ability order, and the link. */
export function buildToText(draft: BuildDraft, names: BuildTextNames, url?: string): string {
  const lines = [`${names.hero}: ${draft.name}`];
  draft.phases.forEach((p, i) => {
    const items = p.items.map((it) => (it.note ? `${names.item(it.itemId)} (${it.note})` : names.item(it.itemId)));
    lines.push(`${p.name || names.phase(i)}: ${items.join(', ')}`);
  });
  const slots = draft.abilityOrder.map(names.abilitySlot).filter((s): s is number => s !== null);
  if (slots.length) lines.push(`${names.abilityLine}: ${slots.join(' ')}`);
  if (url) lines.push(url);
  return lines.join('\n');
}
