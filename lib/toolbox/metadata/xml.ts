/**
 * A small XML tree that writes back exactly what it read, except where it was changed. Books, Office files and photos
 * keep their tags as XML that other programs also read, so spacing, comments, prefixes and unknown parts must survive.
 * It reads well-formed XML only and never resolves an external entity.
 */
import { fromUtf16, fromUtf8 } from './bytes';
import { MetadataError } from './types';

export interface XmlElement {
  name: string;
  /** Attribute names and their values, decoded. */
  attrs: [name: string, value: string][];
  children: XmlNode[];
  /** The start tag as it was read, used while `attrs` is untouched. */
  open?: string;
}
/** Text (still escaped), a comment, a CDATA section, a declaration or a doctype, as it is in the file. */
export type XmlNode = XmlElement | string;

const NAMED: Record<string, string> = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'" };

export function unescapeXml(s: string): string {
  return s.replace(/&(#x[\da-f]+|#\d+|\w+);/gi, (whole, ref: string) => {
    if (ref[0] !== '#') return NAMED[ref] ?? whole;
    const code = ref[1] === 'x' || ref[1] === 'X' ? parseInt(ref.slice(2), 16) : Number(ref.slice(1));
    return code > 0 && code <= 0x10ffff ? String.fromCodePoint(code) : whole;
  });
}

/** Escaped, and without the control characters XML 1.0 has no way to write. */
export function escapeXml(s: string): string {
  // eslint-disable-next-line no-control-regex -- control characters are what is being removed
  return s.replace(/[\u0000-\u0008\u000b\u000c\u000e-\u001f\ufffe\uffff]/g, '').replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
}

const TAG = /^<([^\s/>]+)((?:\s+[^\s=/>]+\s*=\s*(?:"[^"]*"|'[^']*'))*)\s*(\/?)>/;
const ATTR = /([^\s=]+)\s*=\s*(?:"([^"]*)"|'([^']*)')/g;

/** The document's top-level nodes: declarations, comments and the root element. */
export function parseXml(source: string): XmlNode[] {
  const top: XmlNode[] = [];
  const stack: XmlElement[] = [];
  const add = (node: XmlNode) => (stack.at(-1)?.children ?? top).push(node);
  const fail = (at: number): never => {
    throw new MetadataError('damaged', `XML at ${at}`);
  };
  const until = (mark: string, from: number): number => {
    const end = source.indexOf(mark, from);
    return end === -1 ? fail(from) : end + mark.length;
  };
  let at = 0;
  while (at < source.length) {
    if (source[at] !== '<') {
      const next = source.indexOf('<', at);
      const end = next === -1 ? source.length : next;
      add(source.slice(at, end));
      at = end;
      continue;
    }
    let end: number;
    if (source.startsWith('<!--', at)) end = until('-->', at + 4);
    else if (source.startsWith('<![CDATA[', at)) end = until(']]>', at);
    else if (source.startsWith('<?', at)) end = until('?>', at);
    else if (source.startsWith('<!', at)) {
      const subset = source.indexOf('[', at);
      const close = until('>', at);
      end = subset !== -1 && subset < close ? until('>', until(']', subset)) : close;
    } else if (source.startsWith('</', at)) {
      end = until('>', at);
      const name = source.slice(at + 2, end - 1).trim();
      if (stack.pop()?.name !== name) fail(at);
      at = end;
      continue;
    } else {
      // The tag is matched on its own slice, so a large document is not scanned again for each one.
      let close = at;
      let quote = '';
      for (; close < source.length; close++) {
        const c = source[close]!;
        if (quote) {
          if (c === quote) quote = '';
        } else if (c === '"' || c === "'") quote = c;
        else if (c === '>') break;
      }
      const open = source.slice(at, close + 1);
      const m = TAG.exec(open) ?? fail(at);
      const attrs = [...m[2]!.matchAll(ATTR)].map((a): [string, string] => [a[1]!, unescapeXml(a[2] ?? a[3] ?? '')]);
      const el: XmlElement = { name: m[1]!, attrs, children: [], open: m[3] ? open.replace(/\s*\/>$/, '>') : open };
      add(el);
      if (!m[3]) stack.push(el);
      at = close + 1;
      continue;
    }
    add(source.slice(at, end));
    at = end;
  }
  if (stack.length) fail(source.length);
  return top;
}

export function serializeXml(nodes: readonly XmlNode[]): string {
  return nodes
    .map((n) => {
      if (typeof n === 'string') return n;
      const open = n.open ?? `<${n.name}${n.attrs.map(([k, v]) => ` ${k}="${escapeXml(v)}"`).join('')}>`;
      return n.children.length ? `${open}${serializeXml(n.children)}</${n.name}>` : `${open.slice(0, -1)}/>`;
    })
    .join('');
}

export const isElement = (n: XmlNode): n is XmlElement => typeof n !== 'string';

/** An XML file's text, by its byte order mark. */
export function xmlText(b: Uint8Array): string {
  const wide = (b[0] === 0xff && b[1] === 0xfe) || (b[0] === 0xfe && b[1] === 0xff);
  return wide ? fromUtf16(b, true).replace(/^(<\?xml[^>]*encoding=["'])[^"']+/i, '$1utf-8') : fromUtf8(b).replace(/^\ufeff/, '');
}

export const localName = (name: string): string => name.slice(name.indexOf(':') + 1);

export function attr(el: XmlElement, name: string): string {
  return el.attrs.find(([k]) => k === name)?.[1] ?? '';
}

export function setAttr(el: XmlElement, name: string, value: string | null): void {
  delete el.open;
  const at = el.attrs.findIndex(([k]) => k === name);
  if (value === null) {
    if (at !== -1) el.attrs.splice(at, 1);
  } else if (at === -1) el.attrs.push([name, value]);
  else el.attrs[at] = [name, value];
}

/** The text of an element and everything in it. */
export function textOf(el: XmlElement | undefined): string {
  if (!el) return '';
  return el.children
    .map((n) => {
      if (isElement(n)) return textOf(n);
      if (n.startsWith('<![CDATA[')) return n.slice(9, -3);
      return n[0] === '<' ? '' : unescapeXml(n);
    })
    .join('');
}

export function make(name: string, attrs: [string, string][], ...children: (XmlElement | string)[]): XmlElement {
  return { name, attrs, children: children.map((c) => (typeof c === 'string' ? escapeXml(c) : c)) };
}

export const setText = (el: XmlElement, value: string): void => {
  el.children = [escapeXml(value)];
};

/** The child elements, matched by name without their prefix. */
export function kids(el: XmlElement, name?: string): XmlElement[] {
  return el.children.filter((n): n is XmlElement => isElement(n) && (name === undefined || localName(n.name) === name));
}

/** The document's root element. */
export function rootOf(nodes: readonly XmlNode[]): XmlElement {
  const root = nodes.find(isElement);
  if (!root) throw new MetadataError('damaged', 'empty XML');
  return root;
}

/** The first element of this local name anywhere under `el`, itself included. */
export function findDeep(el: XmlElement, name: string): XmlElement | undefined {
  if (localName(el.name) === name) return el;
  for (const c of kids(el)) {
    const found = findDeep(c, name);
    if (found) return found;
  }
  return undefined;
}

/** Take `child` out of `parent`, with the line break and indent before it. */
export function removeChild(parent: XmlElement, child: XmlElement): void {
  const at = parent.children.indexOf(child);
  if (at === -1) return;
  const before = parent.children[at - 1];
  const blank = typeof before === 'string' && /^\s*$/.test(before) && before !== '';
  parent.children.splice(blank ? at - 1 : at, blank ? 2 : 1);
}

/** Add `child` at the end of `parent`, on its own line when the others are. */
export function appendChild(parent: XmlElement, child: XmlElement): void {
  const last = parent.children.at(-1);
  const firstText = parent.children[0];
  if (typeof last === 'string' && /^\s*$/.test(last) && typeof firstText === 'string' && /^\s*$/.test(firstText) && parent.children.length > 1)
    parent.children.splice(parent.children.length - 1, 0, firstText, child);
  else parent.children.push(child);
}

/** The prefix `uri` has on `el`, or `fallback`, declared there when it is missing. */
export function prefixFor(el: XmlElement, uri: string, fallback: string): string {
  const found = el.attrs.find(([k, v]) => k.startsWith('xmlns:') && v === uri);
  if (found) return found[0].slice(6);
  setAttr(el, `xmlns:${fallback}`, uri);
  return fallback;
}
