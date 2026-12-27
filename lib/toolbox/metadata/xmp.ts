/** XMP: the XML packet that photos and PDFs keep beside their older tags, and that newer programs trust first. */
import { formatPlace, parsePlace } from './geo';
import { joinValues, splitValues } from './bytes';
import { attr, appendChild, findDeep, kids, localName, make, parseXml, prefixFor, removeChild, rootOf, serializeXml, setAttr, textOf, type XmlElement, type XmlNode } from './xml';
import type { FieldId, Fields } from './types';

const NS = {
  rdf: 'http://www.w3.org/1999/02/22-rdf-syntax-ns#',
  dc: 'http://purl.org/dc/elements/1.1/',
  xmp: 'http://ns.adobe.com/xap/1.0/',
  photoshop: 'http://ns.adobe.com/photoshop/1.0/',
  exif: 'http://ns.adobe.com/exif/1.0/',
  tiff: 'http://ns.adobe.com/tiff/1.0/',
  pdf: 'http://ns.adobe.com/pdf/1.3/',
  aux: 'http://ns.adobe.com/exif/1.0/aux/',
} as const;
type Prefix = keyof typeof NS;

type Shape = 'text' | 'alt' | 'seq' | 'bag';
type Property = readonly [prefix: Prefix, name: string, shape: Shape];

/** The property each field is written as, then the others that say the same and are dropped when it changes. */
export type XmpMap = Partial<Record<FieldId, readonly Property[]>>;

export const PHOTO_XMP: XmpMap = {
  title: [['dc', 'title', 'alt'], ['photoshop', 'Headline', 'text']],
  description: [['dc', 'description', 'alt'], ['tiff', 'ImageDescription', 'alt']],
  artist: [['dc', 'creator', 'seq'], ['tiff', 'Artist', 'text']],
  copyright: [['dc', 'rights', 'alt'], ['tiff', 'Copyright', 'alt']],
  keywords: [['dc', 'subject', 'bag']],
  rating: [['xmp', 'Rating', 'text']],
  date: [['photoshop', 'DateCreated', 'text'], ['exif', 'DateTimeOriginal', 'text'], ['xmp', 'CreateDate', 'text']],
  software: [['xmp', 'CreatorTool', 'text'], ['tiff', 'Software', 'text']],
  make: [['tiff', 'Make', 'text']],
  model: [['tiff', 'Model', 'text']],
  lens: [['aux', 'Lens', 'text']],
};

export const PDF_XMP: XmpMap = {
  title: [['dc', 'title', 'alt']],
  artist: [['dc', 'creator', 'seq']],
  subject: [['dc', 'description', 'alt']],
  keywords: [['pdf', 'Keywords', 'text'], ['dc', 'subject', 'bag']],
  software: [['xmp', 'CreatorTool', 'text']],
  producer: [['pdf', 'Producer', 'text']],
  date: [['xmp', 'CreateDate', 'text']],
  modified: [['xmp', 'ModifyDate', 'text']],
  copyright: [['dc', 'rights', 'alt']],
  language: [['dc', 'language', 'bag']],
};

const GPS_TAGS = /^GPS/;

function descriptions(nodes: readonly XmlNode[]): { rdf: XmlElement; list: XmlElement[] } | null {
  const rdf = findDeep(rootOf(nodes), 'RDF');
  return rdf ? { rdf, list: kids(rdf, 'Description') } : null;
}

/** The namespace each prefix means on `el` or the elements around it. Photos rarely redeclare one, so names suffice. */
const matches = (el: XmlElement, name: string, [prefix, local]: Property): boolean => {
  const at = name.indexOf(':');
  if (name.slice(at + 1) !== local) return false;
  const uri = attr(el, `xmlns:${name.slice(0, at)}`);
  return uri ? uri === NS[prefix] : name.slice(0, at) === prefix;
};

function propertyText(el: XmlElement): string {
  const list = kids(el).find((c) => ['Alt', 'Seq', 'Bag'].includes(localName(c.name)));
  if (!list) return textOf(el).trim();
  const items = kids(list, 'li').map((li) => textOf(li).trim());
  if (localName(list.name) !== 'Alt') return joinValues(items);
  const index = kids(list, 'li').findIndex((li) => attr(li, 'xml:lang') === 'x-default');
  return items[Math.max(0, index)] ?? '';
}

/** Degrees as XMP writes them: "40,42.768N". */
function xmpDegrees(text: string): number | null {
  const m = /^(\d+),(\d+(?:\.\d+)?)(?:,(\d+(?:\.\d+)?))?([NSEW])$/i.exec(text.trim());
  if (!m) return null;
  const n = Number(m[1]) + Number(m[2]) / 60 + Number(m[3] ?? 0) / 3600;
  return /[SW]/i.test(m[4]!) ? -n : n;
}

export function readXmp(packet: string, map: XmpMap): Fields {
  const fields: Fields = {};
  let found: ReturnType<typeof descriptions>;
  try {
    found = descriptions(parseXml(packet));
  } catch {
    return fields;
  }
  if (!found) return fields;
  const value = (p: Property): string => {
    for (const d of found.list) {
      const el = kids(d).find((c) => matches(d, c.name, p));
      const text = el ? propertyText(el) : (d.attrs.find(([k]) => matches(d, k, p))?.[1] ?? '');
      if (text) return text;
    }
    return '';
  };
  for (const [field, props] of Object.entries(map) as [FieldId, readonly Property[]][]) {
    for (const p of props) fields[field] ||= value(p);
    if (!fields[field]) delete fields[field];
  }
  if (map === PHOTO_XMP) {
    const lat = xmpDegrees(value(['exif', 'GPSLatitude', 'text']));
    const lon = xmpDegrees(value(['exif', 'GPSLongitude', 'text']));
    if (lat !== null && lon !== null) fields.gps = formatPlace({ lat, lon });
  }
  return fields;
}

const EMPTY = `<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="${NS.rdf}"><rdf:Description rdf:about=""></rdf:Description></rdf:RDF></x:xmpmeta>`;

/** `packet` (or a new one) with the changed fields set. Null when nothing is left in it. */
export function editXmp(packet: string | null, fields: Fields, map: XmpMap): string | null {
  let nodes: XmlNode[];
  try {
    nodes = parseXml(packet?.trim() || EMPTY);
    if (!descriptions(nodes)) nodes = parseXml(EMPTY);
  } catch {
    // A packet that cannot be read cannot be edited, and leaving it would contradict the new tags.
    nodes = parseXml(EMPTY);
  }
  const { rdf, list } = descriptions(nodes)!;
  if (!list.length) {
    const d = make('rdf:Description', [['rdf:about', '']]);
    rdf.children.push(d);
    list.push(d);
  }
  const drop = (test: (el: XmlElement, name: string) => boolean) => {
    for (const d of list) {
      for (const [k] of [...d.attrs]) if (!k.startsWith('xmlns') && test(d, k)) setAttr(d, k, null);
      for (const c of kids(d)) if (test(d, c.name)) removeChild(d, c);
    }
  };
  const target = list[0]!;
  const rdfPrefix = rdf.name.slice(0, Math.max(0, rdf.name.indexOf(':'))) || 'rdf';
  for (const [field, value] of Object.entries(fields) as [FieldId, string][]) {
    const props = map[field];
    if (field === 'gps' && map === PHOTO_XMP) {
      drop((_, name) => GPS_TAGS.test(localName(name)));
      const place = value ? parsePlace(value) : null;
      if (place) {
        const prefix = prefixFor(target, NS.exif, 'exif');
        const part = (n: number, marks: string) => `${Math.floor(Math.abs(n))},${((Math.abs(n) % 1) * 60).toFixed(6)}${marks[n < 0 ? 1 : 0]}`;
        appendChild(target, make(`${prefix}:GPSLatitude`, [], part(place.lat, 'NS')));
        appendChild(target, make(`${prefix}:GPSLongitude`, [], part(place.lon, 'EW')));
      }
    }
    if (!props) continue;
    drop((el, name) => props.some((p) => matches(el, name, p)));
    if (!value) continue;
    const [prefix, name, shape] = props[0]!;
    const own = prefixFor(target, NS[prefix], prefix);
    const values = shape === 'seq' || shape === 'bag' ? splitValues(value.replace(/,/g, field === 'keywords' ? ';' : ',')) : [value];
    const body =
      shape === 'text'
        ? value
        : make(
            `${rdfPrefix}:${{ alt: 'Alt', seq: 'Seq', bag: 'Bag' }[shape]}`,
            [],
            ...values.map((v) => make(`${rdfPrefix}:li`, shape === 'alt' ? [['xml:lang', 'x-default']] : [], v)),
          );
    appendChild(target, make(`${own}:${name}`, [], body));
  }
  const empty = list.every((d) => !kids(d).length && d.attrs.every(([k]) => k.startsWith('xmlns') || localName(k) === 'about'));
  return empty ? null : serializeXml(nodes);
}

/** `xml` in the wrapper that lets other programs find and edit it in place. */
export function wrapXmp(xml: string): string {
  if (xml.includes('<?xpacket')) return xml;
  return `<?xpacket begin="\ufeff" id="W5M0MpCehiHzreSzNTczkc9d"?>\n${xml}\n<?xpacket end="w"?>`;
}
