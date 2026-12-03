/**
 * Wikipedia article HTML → the markup the Wiki Race board may render.
 *
 * An allowlist serializer over `node-html-parser`: the output is built from the parsed tree, never copied from the
 * input, so it contains only the tags and attributes named here and every text and attribute value is escaped again.
 * It replaces `sanitize-html` for this one caller and keeps the rules that call used:
 *
 *  - a tag outside the list is dropped but its children stay (`<center>x</center>` → `x`), except `script`, `style`,
 *    `textarea`, `option` and `noscript`, whose content is dropped with them;
 *  - `nav`, `footer`, edit-section links and reference markers are removed with their content;
 *  - an internal link (`./Title`) becomes `<a class="wiki-link" data-wiki-target="Title">`; every other link becomes a
 *    `<span class="stripped-link">`, so the board has no outbound navigation and no `javascript:` URL;
 *  - an image keeps `src`, `alt`, `width` and `height`, with `src` forced to https (and dropped if it is not http(s)).
 */
import { parse, HTMLElement, TextNode, type Node } from 'node-html-parser';

const TEXT_TAGS = new Set([
  'address', 'article', 'aside', 'header', 'h1', 'h2', 'h3', 'h4', 'h5', 'h6', 'hgroup', 'main', 'section',
  'blockquote', 'dd', 'div', 'dl', 'dt', 'figcaption', 'figure', 'hr', 'li', 'ol', 'p', 'pre', 'ul', 'a', 'abbr',
  'b', 'bdi', 'bdo', 'br', 'cite', 'code', 'data', 'dfn', 'em', 'i', 'kbd', 'mark', 'q', 'rb', 'rp', 'rt', 'rtc',
  'ruby', 's', 'samp', 'small', 'span', 'strong', 'sub', 'sup', 'time', 'u', 'var', 'wbr', 'caption', 'col',
  'colgroup', 'table', 'tbody', 'td', 'tfoot', 'th', 'thead', 'tr', 'img',
]);
const VOID_TAGS = new Set(['br', 'hr', 'img', 'wbr', 'col']);
/** Dropped together with their content. */
const DROP_WITH_CONTENT = new Set(['script', 'style', 'textarea', 'option', 'noscript', 'nav', 'footer']);
const ALLOWED_ATTRS: Record<string, readonly string[]> = {
  a: ['data-wiki-target', 'class'],
  img: ['src', 'alt', 'width', 'height'],
  span: ['class'],
  td: ['colspan', 'rowspan'],
  th: ['colspan', 'rowspan'],
};

const escapeText = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
const escapeAttr = (s: string) => escapeText(s).replace(/"/g, '&quot;');

/** The internal-link rule shared with link extraction: `./Title`, no fragment, no namespace. */
export function wikiLinkTarget(href: string): string | null {
  const match = href.match(/^\.\/([^#:]+)$/);
  if (!match?.[1]) return null;
  try {
    return decodeURIComponent(match[1]);
  } catch {
    return null;
  }
}

function httpsSrc(src: string): string | null {
  if (src.startsWith('//')) src = `https:${src}`;
  else if (src.startsWith('http://')) src = `https://${src.slice('http://'.length)}`;
  return /^https:\/\//i.test(src) ? src : null;
}

function serialize(node: Node): string {
  if (node instanceof TextNode) return escapeText(node.text);
  if (!(node instanceof HTMLElement)) return '';
  const original = node.rawTagName?.toLowerCase() ?? '';
  // The document root has no tag: serialize its children.
  if (!original) return node.childNodes.map(serialize).join('');
  if (DROP_WITH_CONTENT.has(original)) return '';

  let tag = original;
  let attrs: Record<string, string> = node.attributes;
  if (original === 'a') {
    const target = wikiLinkTarget(attrs.href ?? '');
    if (target === null) {
      tag = 'span';
      attrs = { class: 'stripped-link' };
    } else {
      attrs = { 'data-wiki-target': target, class: 'wiki-link' };
    }
  } else if (original === 'img') {
    const src = httpsSrc(attrs.src ?? '');
    attrs = { ...attrs };
    if (src) attrs.src = src;
    else delete attrs.src;
  }

  const allowed = ALLOWED_ATTRS[tag] ?? [];
  const kept = Object.entries(attrs).filter(([name]) => allowed.includes(name));
  const cls = kept.find(([name]) => name === 'class')?.[1] ?? '';
  // Edit links and reference markers carry these classes; they leave with their content.
  if (cls.includes('mw-editsection') || cls.includes('reference')) return '';

  const inner = VOID_TAGS.has(tag) ? '' : node.childNodes.map(serialize).join('');
  if (!TEXT_TAGS.has(tag)) return inner;
  const attrText = kept.map(([name, value]) => ` ${name}="${escapeAttr(value)}"`).join('');
  return VOID_TAGS.has(tag) ? `<${tag}${attrText}>` : `<${tag}${attrText}>${inner}</${tag}>`;
}

/** Parse once with `parseWikiHtml`, read the links off the tree, then serialize the same tree. */
export function parseWikiHtml(html: string): HTMLElement {
  // `blockTextElements: {}` parses inside <pre> too; <script>/<style> are dropped by `serialize` either way.
  return parse(html, { comment: false, blockTextElements: {} });
}

export function sanitizeWikiHtml(root: HTMLElement): string {
  return serialize(root);
}
