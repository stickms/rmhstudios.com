/**
 * RSS 2.0, RSS 1.0 (RDF) and Atom → one item shape, on `fast-xml-parser`.
 *
 * Returns the fields the site's feed readers used from `rss-parser` (same names, same meaning), so
 * `lib/news-wire`, `lib/elections/news.server.ts` and `lib/rmhark-ai/headlines.server.ts` read it unchanged:
 * `title`, `link`, `guid`, `id`, `isoDate`, `pubDate`, `content`, `contentSnippet`, `summary`, `creator`,
 * `categories`, `enclosure`, plus the `media:*`, `content:encoded` and `source` elements. An element with
 * attributes keeps them under `$` and its text under `_`, as `rss-parser` did.
 *
 * Server-only: the feeds are untrusted XML. DOCTYPE entity expansion is limited by the parser, and callers cap
 * the input size before they get here.
 */
import { XMLParser } from 'fast-xml-parser';

export interface FeedElement {
  _?: string;
  $?: Record<string, string>;
}

export interface ParsedFeedItem {
  title?: string;
  link?: string;
  guid?: string;
  id?: string;
  isoDate?: string;
  pubDate?: string;
  content?: string;
  contentSnippet?: string;
  contentEncoded?: string;
  summary?: string;
  creator?: string;
  categories?: string[];
  enclosure?: { url?: string; type?: string; length?: string };
  mediaContent?: FeedElement[];
  mediaThumbnail?: FeedElement[];
  source?: string | FeedElement;
}

export interface ParsedFeed {
  title?: string;
  items: ParsedFeedItem[];
}

const ALWAYS_ARRAY = new Set([
  'item',
  'entry',
  'category',
  'link',
  'media:content',
  'media:thumbnail',
  'enclosure',
  'dc:creator',
]);

const xml = new XMLParser({
  ignoreAttributes: false,
  attributesGroupName: '$',
  attributeNamePrefix: '',
  textNodeName: '_',
  parseTagValue: false,
  parseAttributeValue: false,
  trimValues: true,
  htmlEntities: true,
  isArray: (name) => ALWAYS_ARRAY.has(name),
});

/** The text of a node whatever its shape: a string, `{ _: text, $: attrs }`, an array of those, or a number. */
function text(node: unknown): string | undefined {
  if (node == null) return undefined;
  if (typeof node === 'string') return node || undefined;
  if (typeof node === 'number' || typeof node === 'boolean') return String(node);
  if (Array.isArray(node)) return text(node[0]);
  if (typeof node === 'object') return text((node as FeedElement)._);
  return undefined;
}

function attrs(node: unknown): Record<string, string> | undefined {
  if (Array.isArray(node)) return attrs(node[0]);
  if (node && typeof node === 'object') return (node as FeedElement).$;
  return undefined;
}

/** A tag-free, entity-decoded one-line version of markup, as `rss-parser`'s `contentSnippet`. */
function snippet(markup: string | undefined): string | undefined {
  if (!markup) return undefined;
  const out = markup
    .replace(/<[^>]*>/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();
  return out || undefined;
}

function isoOf(raw: string | undefined): string | undefined {
  if (!raw) return undefined;
  const t = Date.parse(raw);
  return Number.isFinite(t) ? new Date(t).toISOString() : undefined;
}

function elements(node: unknown): FeedElement[] | undefined {
  if (node == null) return undefined;
  const list = Array.isArray(node) ? node : [node];
  return list.map((n) => (typeof n === 'string' ? { _: n } : (n as FeedElement)));
}

/** Atom `<link>`: the `alternate` (or unlabelled) one's `href`. */
function atomLink(node: unknown): string | undefined {
  const list = Array.isArray(node) ? node : node ? [node] : [];
  const pick =
    list.find((l) => {
      const a = attrs(l);
      return a?.href && (!a.rel || a.rel === 'alternate');
    }) ?? list.find((l) => attrs(l)?.href);
  return attrs(pick)?.href;
}

function rssItem(raw: Record<string, unknown>): ParsedFeedItem {
  const description = text(raw.description);
  const encoded = text(raw['content:encoded']);
  const pubDate = text(raw.pubDate) ?? text(raw['dc:date']);
  const guid = text(raw.guid);
  const enclosure = attrs(raw.enclosure);
  const categories = (Array.isArray(raw.category) ? raw.category : [])
    .map((c) => text(c))
    .filter((c): c is string => !!c);
  return {
    title: text(raw.title),
    link: text(raw.link),
    guid,
    pubDate,
    isoDate: isoOf(pubDate),
    content: description ?? encoded,
    contentSnippet: snippet(description ?? encoded),
    contentEncoded: encoded,
    summary: text(raw.summary),
    creator: text(raw['dc:creator']) ?? text(raw.author),
    categories: categories.length ? categories : undefined,
    enclosure: enclosure ? { url: enclosure.url, type: enclosure.type, length: enclosure.length } : undefined,
    mediaContent: elements(raw['media:content']),
    mediaThumbnail: elements(raw['media:thumbnail']),
    source: raw.source == null ? undefined : (typeof raw.source === 'string' ? raw.source : (raw.source as FeedElement)),
  };
}

function atomEntry(raw: Record<string, unknown>): ParsedFeedItem {
  const published = text(raw.published);
  const updated = text(raw.updated);
  const content = text(raw.content);
  const summary = text(raw.summary);
  const author = raw.author && typeof raw.author === 'object' ? text((raw.author as Record<string, unknown>).name) : undefined;
  const categories = (Array.isArray(raw.category) ? raw.category : [])
    .map((c) => attrs(c)?.term ?? text(c))
    .filter((c): c is string => !!c);
  const enclosureLink = (Array.isArray(raw.link) ? raw.link : []).find((l) => attrs(l)?.rel === 'enclosure');
  const enc = attrs(enclosureLink);
  return {
    title: text(raw.title),
    link: atomLink(raw.link),
    id: text(raw.id),
    pubDate: published ?? updated,
    isoDate: isoOf(published ?? updated),
    content,
    contentSnippet: snippet(content ?? summary),
    summary,
    creator: author,
    categories: categories.length ? categories : undefined,
    enclosure: enc ? { url: enc.href, type: enc.type, length: enc.length } : undefined,
    mediaContent: elements(raw['media:content']),
    mediaThumbnail: elements(raw['media:thumbnail']),
  };
}

/** Throws when `source` is not an RSS or Atom document. */
export function parseFeedXml(source: string): ParsedFeed {
  const doc = xml.parse(source) as Record<string, unknown>;
  const rss = doc.rss as { channel?: Record<string, unknown> | Record<string, unknown>[] } | undefined;
  if (rss) {
    const channel = Array.isArray(rss.channel) ? rss.channel[0] : rss.channel;
    if (!channel) throw new Error('Feed has no channel');
    return {
      title: text(channel.title),
      items: ((channel.item as Record<string, unknown>[] | undefined) ?? []).map(rssItem),
    };
  }
  const rdf = doc['rdf:RDF'] as Record<string, unknown> | undefined;
  if (rdf) {
    const channel = rdf.channel as Record<string, unknown> | undefined;
    return {
      title: text(channel?.title),
      items: ((rdf.item as Record<string, unknown>[] | undefined) ?? []).map(rssItem),
    };
  }
  const atom = doc.feed as Record<string, unknown> | undefined;
  if (atom) {
    return {
      title: text(atom.title),
      items: ((atom.entry as Record<string, unknown>[] | undefined) ?? []).map(atomEntry),
    };
  }
  throw new Error('Feed is not RSS or Atom');
}
