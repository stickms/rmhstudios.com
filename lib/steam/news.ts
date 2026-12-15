/**
 * Steam news posts (patch notes, announcements) as plain blocks. Steam writes a game's announcements in its BBCode
 * dialect (`[p]`, `[h3]`, `[b]`, `[list][*]`, `[img]`, `[url=…]`); this turns one post's body into heads, sub-heads,
 * list items and paragraphs of plain text, dropping pictures and markup. Nothing here is ever drawn as HTML.
 * Client-safe; the read is `./news.server.ts`.
 */

export interface NewsBlock {
  /** `head` a section title, `sub` a bold lead-in line ("General:"), `item` a list line, `text` a paragraph. */
  kind: 'head' | 'sub' | 'item' | 'text';
  text: string;
}

export interface SteamNewsItem {
  id: string;
  title: string;
  /** Unix seconds. */
  date: number;
  /** The post on the Steam store. */
  url: string;
  tags: string[];
  contents: string;
}

const ENTITIES: Record<string, string> = { amp: '&', lt: '<', gt: '>', quot: '"', '#39': "'", apos: "'", nbsp: ' ' };

function clean(s: string): string {
  return s
    .replace(/\[url=[^\]]*\]([\s\S]*?)\[\/url\]/gi, '$1')
    .replace(/\[\/?[a-z0-9*]+(?:[ =][^\]]*)?\]/gi, '')
    .replace(/<[^>]*>/g, '')
    .replace(/&(amp|lt|gt|quot|#39|apos|nbsp);/g, (_, e: string) => ENTITIES[e] ?? '')
    .replace(/\s+/g, ' ')
    .trim();
}

/** A line that is nothing but a bold run, like `[b]General:[/b]`, is a sub-head. */
const BOLD_LINE = /^\s*\[b\]([\s\S]+?)\[\/b\]\s*$/i;
const ITEM_LINE = /^\s*(?:[-•*]|\[\*\])\s*/;

/** One post's BBCode body as blocks, at most `max` of them. */
export function parseNewsBody(body: string, max = 600): NewsBlock[] {
  const out: NewsBlock[] = [];
  const push = (kind: NewsBlock['kind'], raw: string) => {
    const text = clean(raw).replace(/:$/, kind === 'sub' ? '' : ':');
    if (!text || /^-{3,}$/.test(text) || out.length >= max) return;
    out.push({ kind, text: text.length > 600 ? `${text.slice(0, 599)}…` : text });
  };
  const src = body
    .replace(/\[img[^\]]*\][\s\S]*?\[\/img\]/gi, '')
    .replace(/\[img[^\]]*\]/gi, '')
    .replace(/\r\n?/g, '\n')
    // Every block-level tag starts a new line, and list items each get their own.
    .replace(/\[h[1-6]\]([\s\S]*?)\[\/h[1-6]\]/gi, '\n\u0001$1\n')
    .replace(/\[\*\]/g, '\n- ')
    .replace(/\[\/?(?:p|list|olist)\]/gi, '\n');
  for (const line of src.split('\n')) {
    if (!line.trim()) continue;
    if (line.startsWith('\u0001')) push('head', line.slice(1));
    else if (BOLD_LINE.test(line)) push('sub', line.replace(BOLD_LINE, '$1'));
    else if (ITEM_LINE.test(line)) push('item', line.replace(ITEM_LINE, ''));
    else push('text', line);
  }
  return out;
}

/** True for a post that changes the game: Valve tags those `patchnotes`, and the big ones say "Update" in the title. */
export function isPatchPost(item: Pick<SteamNewsItem, 'title' | 'tags'>): boolean {
  return item.tags.includes('patchnotes') || /\bupdate\b/i.test(item.title);
}
