/**
 * A page's `<title>` and description, as the words of its card. Pure, so the rules can be tested.
 */

/** What a card can carry under its title at the size an unfurl is drawn, and beside a picture. */
const LINE_MAX = 120;
export const LINE_MAX_BESIDE_ART = 76;

export interface CardWords {
  /** The small line above: the part of the site this page is in, or empty when it is in none. */
  eyebrow: string;
  title: string;
  subtitle: string;
}

const letters = (s: string) => s.toLowerCase().replace(/[^a-z0-9]/g, '');

/**
 * `X | RMH Cars` and `X — RMH Capital` are the page X, in RMH Cars or RMH Capital. The site itself is not a part, and a
 * dash is only a separator before the name of an app: one of ours, or the one the address starts with.
 */
function splitTitle(pageTitle: string, path: string): { title: string; part: string | null } {
  const bare = pageTitle.replace(/\s+[|—]\s+RMH(?: Studios)?$/, '');
  const [, title, separator, part] = /^(.+)\s+([|—])\s+([^|—]{2,32})$/.exec(bare) ?? [];
  if (!title || !part) return { title: bare, part: null };
  const named = separator === '|' || part.startsWith('RMH') || letters(part) === letters(path.split('/')[1] ?? '');
  return named ? { title, part } : { title: bare, part: null };
}

/** A game's description opens by naming the game and the site, which the card's title and brand row already say. */
const OPENING = /^(?:About|Play) .{1,60}? on RMH Studios\.\s+(?=\S)/;
/** Words a cut line must not end on. */
const DANGLING = /(?:[\s,;:.&]+(?:an?|and|at|by|for|from|in|its|of|on|or|the|to|with)?)+$/i;

/** The description's first sentences that fit, or as many whole words as do. */
export function cardLine(description: string, max = LINE_MAX): string {
  const text = description.replace(/\s+/g, ' ').trim().replace(OPENING, '');
  if (text.length <= max) return text;
  let line = '';
  for (const sentence of text.split(/(?<=[.!?])\s+/)) {
    const next = `${line} ${sentence}`.trim();
    if (next.length > max) break;
    line = next;
  }
  if (line.length >= 40) return line;
  const words = text.slice(0, max - 1);
  return `${words.slice(0, words.lastIndexOf(' ')).replace(DANGLING, '')}…`;
}

export function cardWords(
  page: { title: string; description: string },
  path: string,
  section: string | null,
): CardWords {
  const { title, part } = splitTitle(page.title, path);
  return { eyebrow: part ?? section ?? '', title, subtitle: cardLine(page.description) };
}
