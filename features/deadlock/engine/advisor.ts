/**
 * The build advisor's pure half: which heroes a question is about, the facts block the model reads, and the model's
 * reply turned into an answer and, when it suggested one, a build the member can save. Client-safe; the endpoint and
 * the reads are in `advisor.server.ts`.
 *
 * The model is given numbers, never asked for them: every rate in an answer comes from the facts block, and an item
 * it names is kept only when the game has an item of that name (a made-up one is dropped, not shown).
 */
import { normalizeBuild, type BuildDraft } from './build';

export interface AdvisorTurn {
  role: 'user' | 'assistant';
  content: string;
}

export interface AdvisorAnswer {
  /** Plain text: paragraphs, `- ` bullets and `## ` heads, drawn as text (never HTML). */
  answer: string;
  /** A build the model suggested, checked against the game's items, or null. */
  build: BuildDraft | null;
  /** The heroes the facts were about: the subject first, then the enemies. */
  heroes: number[];
}

export const ADVISOR_LIMITS = { question: 600, turns: 6, turnChars: 1200 } as const;

export interface NamedHero {
  id: number;
  name: string;
}

const fold = (s: string) =>
  s
    .toLowerCase()
    .normalize('NFKD')
    .replace(/[̀-ͯ]/g, '')
    .replace(/&/g, ' and ')
    .replace(/[^a-z0-9]+/g, ' ')
    .trim();

/**
 * The names a member may use for each hero: the full name, and each word of four letters or more that no other hero's
 * name shares ("Geist" for Lady Geist, "Talon" for Grey Talon, "Krill" for Mo & Krill).
 */
export function heroAliases(heroes: readonly NamedHero[]): Map<string, number> {
  const out = new Map<string, number>();
  const wordCount = new Map<string, number>();
  for (const h of heroes)
    for (const w of new Set(fold(h.name).split(' '))) wordCount.set(w, (wordCount.get(w) ?? 0) + 1);
  for (const h of heroes) {
    const full = fold(h.name);
    if (full) out.set(full, h.id);
    for (const w of full.split(' ')) if (w.length >= 4 && wordCount.get(w) === 1 && !out.has(w)) out.set(w, h.id);
  }
  return out;
}

const AGAINST = /\b(?:vs|versus|against|counter|counters|countering|beat|beats|into|facing|laning)\b/;

/**
 * The heroes a question names, in the order they first appear, and which of them come after a word like "against"
 * or "counter" (the enemies). With a subject picked on the page, every named hero but it is an enemy.
 */
export function readQuestion(
  question: string,
  heroes: readonly NamedHero[],
  pickedHeroId: number | null,
): { subject: number | null; enemies: number[] } {
  const text = ` ${fold(question)} `;
  const aliases = [...heroAliases(heroes)].sort((a, b) => b[0].length - a[0].length);
  const found: { id: number; at: number }[] = [];
  const taken: [number, number][] = [];
  for (const [alias, id] of aliases) {
    let from = 0;
    for (;;) {
      const at = text.indexOf(` ${alias} `, from);
      if (at < 0) break;
      from = at + 1;
      const end = at + alias.length + 1;
      if (taken.some(([s, e]) => at < e && end > s)) continue;
      taken.push([at, end]);
      if (!found.some((f) => f.id === id)) found.push({ id, at });
      else found.find((f) => f.id === id)!.at = Math.min(found.find((f) => f.id === id)!.at, at);
    }
  }
  found.sort((a, b) => a.at - b.at);
  const cue = text.search(AGAINST);
  if (pickedHeroId) {
    return {
      subject: pickedHeroId,
      enemies: found
        .map((f) => f.id)
        .filter((id) => id !== pickedHeroId)
        .slice(0, 5),
    };
  }
  // "As Haze", "playing Haze", "for Haze" names the subject wherever it stands.
  const marked = found.find((f) => /\b(?:as|playing|for|with|on)\s*$/.test(text.slice(0, f.at)));
  // "What counters Haze": no subject, the named hero is the one to beat.
  const before = found.filter((f) => cue < 0 || f.at < cue);
  const after = found.filter((f) => cue >= 0 && f.at > cue);
  const subject = marked?.id ?? before[0]?.id ?? null;
  const enemies = [...after, ...before].map((f) => f.id).filter((id) => id !== subject);
  return { subject, enemies: [...new Set(enemies)].slice(0, 5) };
}

/* ------------------------------------------------------------------ */
/*  The reply                                                          */
/* ------------------------------------------------------------------ */

export interface ReplyContext {
  /** Item name (folded) to id, every item the game has. */
  itemsByName: ReadonlyMap<string, number>;
  /** The subject hero's ability ids by slot 1 to 4, to turn a slot order into ability ids. */
  abilityBySlot: ReadonlyMap<number, number>;
  subject: number | null;
}

export function itemNameIndex(items: readonly { id: number; name: string }[]): Map<string, number> {
  const out = new Map<string, number>();
  for (const it of items) {
    const k = fold(it.name);
    if (k && !out.has(k)) out.set(k, it.id);
  }
  return out;
}

type Row = Record<string, unknown>;
const isRow = (v: unknown): v is Row => !!v && typeof v === 'object' && !Array.isArray(v);

/** The JSON object in a reply, fenced or not, or null. */
function jsonOf(raw: string): Row | null {
  const unfenced = raw.replace(/^\s*```(?:json)?\s*/i, '').replace(/\s*```\s*$/, '');
  const start = unfenced.indexOf('{');
  const end = unfenced.lastIndexOf('}');
  if (start < 0 || end <= start) return null;
  try {
    const v = JSON.parse(unfenced.slice(start, end + 1));
    return isRow(v) ? v : null;
  } catch {
    return null;
  }
}

/** Markup the page does not draw (bold, tables, links) flattened to plain text. */
export function plainAnswer(text: string): string {
  return text
    .replace(/\r\n?/g, '\n')
    .replace(/\*\*([^*]+)\*\*/g, '$1')
    .replace(/__([^_]+)__/g, '$1')
    .replace(/`([^`]+)`/g, '$1')
    .replace(/\[([^\]]+)\]\([^)]*\)/g, '$1')
    .replace(/^#{3,}\s+/gm, '## ')
    .replace(/^\s*[*+]\s+/gm, '- ')
    .replace(/^\|.*\|\s*$/gm, '')
    .replace(/\n{3,}/g, '\n\n')
    .trim()
    .slice(0, 4000);
}

/**
 * The model's reply into an answer. It is asked for `{ answer, build }` JSON; anything else is taken as the answer
 * with no build. A build keeps only items whose names the game has, and its ability order only slots 1 to 4.
 */
export function readReply(raw: string, ctx: ReplyContext): { answer: string; build: BuildDraft | null } {
  const obj = jsonOf(raw);
  if (!obj) return { answer: plainAnswer(raw), build: null };
  const answer = plainAnswer(typeof obj.answer === 'string' ? obj.answer : '');
  const b = isRow(obj.build) ? obj.build : null;
  const heroId = typeof b?.heroId === 'number' ? b.heroId : ctx.subject;
  if (!b || !heroId) return { answer, build: null };
  const phases = (Array.isArray(b.phases) ? b.phases : []).filter(isRow).map((p) => ({
    name: p.name,
    note: p.note ?? null,
    items: (Array.isArray(p.items) ? p.items : [])
      .map((it) => {
        const name = typeof it === 'string' ? it : isRow(it) ? (it.item ?? it.name) : null;
        const itemId = typeof name === 'string' ? ctx.itemsByName.get(fold(name)) : undefined;
        return itemId ? { itemId, note: isRow(it) ? (it.note ?? null) : null } : null;
      })
      .filter((x) => x !== null),
  }));
  const abilityOrder = (Array.isArray(b.abilityOrder) ? b.abilityOrder : [])
    .map((s) => (typeof s === 'number' ? ctx.abilityBySlot.get(s) : undefined))
    .filter((a): a is number => a !== undefined);
  const n = normalizeBuild({
    heroId,
    name: typeof b.name === 'string' && b.name.trim() ? b.name : 'Advisor build',
    description: answer.slice(0, 600),
    phases,
    abilityOrder,
  });
  return { answer: answer || (n.ok ? n.draft.name : ''), build: n.ok ? n.draft : null };
}

/** The conversation so far, capped, as the model reads it. */
export function trimHistory(history: readonly AdvisorTurn[] | undefined): AdvisorTurn[] {
  return (history ?? [])
    .filter((t) => (t.role === 'user' || t.role === 'assistant') && typeof t.content === 'string')
    .slice(-ADVISOR_LIMITS.turns)
    .map((t) => ({ role: t.role, content: t.content.slice(0, ADVISOR_LIMITS.turnChars) }));
}
