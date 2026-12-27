/** Comic archives (CBZ): a ZIP of pages with a `ComicInfo.xml` beside them, which comic readers and libraries read. */
import { joinValues, sniffImage, utf8 } from './bytes';
import { FRONT_COVER, type Engine, type FieldId, type Fields } from './types';
import { appendChild, isElement, kids, localName, make, parseXml, removeChild, rootOf, serializeXml, setText, textOf, xmlText, type XmlElement } from './xml';
import { readZip, rewriteZip, unzipEntry, tryUnzipEntry } from './zip';

const NAMES: Partial<Record<FieldId, string>> = {
  title: 'Title', series: 'Series', seriesIndex: 'Number', issueCount: 'Count', volume: 'Volume', description: 'Summary', comment: 'Notes', artist: 'Writer', penciller: 'Penciller',
  inker: 'Inker', colorist: 'Colorist', letterer: 'Letterer', coverArtist: 'CoverArtist', editor: 'Editor', translator: 'Translator', publisher: 'Publisher', genre: 'Genre',
  keywords: 'Tags', url: 'Web', language: 'LanguageISO', ageRating: 'AgeRating', manga: 'Manga',
};
/** Lists in this format are joined with commas. */
const LISTS: ReadonlySet<FieldId> = new Set(['artist', 'penciller', 'inker', 'colorist', 'letterer', 'coverArtist', 'editor', 'translator', 'genre', 'keywords']);

/** The order the format's schema asks for. Names it does not list go last, as they came. */
const ORDER = [
  'Title', 'Series', 'Number', 'Count', 'Volume', 'AlternateSeries', 'AlternateNumber', 'AlternateCount', 'Summary', 'Notes', 'Year', 'Month', 'Day', 'Writer', 'Penciller', 'Inker',
  'Colorist', 'Letterer', 'CoverArtist', 'Editor', 'Translator', 'Publisher', 'Imprint', 'Genre', 'Tags', 'Web', 'PageCount', 'LanguageISO', 'Format', 'BlackAndWhite', 'Manga', 'Characters',
  'Teams', 'Locations', 'ScanInformation', 'StoryArc', 'StoryArcNumber', 'SeriesGroup', 'AgeRating', 'Pages', 'CommunityRating', 'MainCharacterOrTeam', 'Review', 'GTIN',
];

const FILE = 'ComicInfo.xml';
const EMPTY = '<?xml version="1.0" encoding="utf-8"?>\n<ComicInfo xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:xsd="http://www.w3.org/2001/XMLSchema">\n  <PageCount>0</PageCount>\n</ComicInfo>\n';

const PAGE = /\.(jpe?g|png|webp|gif|avif|bmp)$/i;

function readFields(root: XmlElement): Fields {
  const value = (name: string) => textOf(kids(root, name)[0]).trim();
  const fields: Fields = {};
  for (const [field, name] of Object.entries(NAMES) as [FieldId, string][]) {
    const v = LISTS.has(field) ? joinValues(value(name).split(',')) : value(name);
    // -1 is how the format says a number is not known.
    if (v && v !== '-1' && v !== 'Unknown') fields[field] = v;
  }
  const [y, m, d] = ['Year', 'Month', 'Day'].map((n) => value(n));
  if (y && y !== '-1') fields.date = [y, m && m !== '-1' && m.padStart(2, '0'), d && d !== '-1' && d.padStart(2, '0')].filter(Boolean).join('-');
  return fields;
}

function editFields(root: XmlElement, edit: Fields): void {
  const set = (name: string, value: string) => {
    const el = kids(root, name)[0];
    if (el && value) setText(el, value);
    else if (el) removeChild(root, el);
    else if (value) appendChild(root, make(name, [], value));
  };
  for (const [field, name] of Object.entries(NAMES) as [FieldId, string][]) {
    const value = edit[field];
    if (value !== undefined) set(name, LISTS.has(field) ? value.split(';').map((s) => s.trim()).filter(Boolean).join(', ') : value);
  }
  if (edit.date !== undefined) {
    const m = /^(\d{4})(?:-(\d{1,2}))?(?:-(\d{1,2}))?/.exec(edit.date);
    set('Year', m?.[1] ?? '');
    set('Month', m?.[2] ? String(Number(m[2])) : '');
    set('Day', m?.[3] ? String(Number(m[3])) : '');
  }
  const rank = (el: XmlElement) => {
    const i = ORDER.indexOf(localName(el.name));
    return i === -1 ? ORDER.length : i;
  };
  const sorted = kids(root).sort((a, b) => rank(a) - rank(b));
  root.children = root.children.map((n) => (isElement(n) ? sorted.shift()! : n));
}

export const comicEngine: Engine = {
  async read(src) {
    const entries = await readZip(src);
    const info = entries.find((e) => e.name.toLowerCase().endsWith(FILE.toLowerCase()));
    const pages = entries.filter((e) => PAGE.test(e.name) && !/(^|\/)(__MACOSX|\.)/.test(e.name));
    const front = [...pages].sort((a, b) => a.name.localeCompare(b.name, 'en', { numeric: true }))[0];
    const data = front && (await tryUnzipEntry(src, front));
    const mime = data && sniffImage(data);
    return {
      tags: { fields: info ? readFields(rootOf(parseXml(xmlText(await unzipEntry(src, info))))) : {}, pictures: [], custom: [] },
      info: { format: info ? 'CBZ, ComicInfo' : 'CBZ', pages: pages.length },
      ...(data && mime ? { preview: { type: FRONT_COVER, mime, data, description: '' } } : {}),
    };
  },
  async write(src, edit) {
    const entries = await readZip(src);
    const info = entries.find((e) => e.name.toLowerCase().endsWith(FILE.toLowerCase()));
    const name = info?.name ?? FILE;
    if (edit.strip && !Object.values(edit.fields).some(Boolean)) return rewriteZip(src, entries, new Map([[name, null]]));
    const nodes = parseXml(info && !edit.strip ? xmlText(await unzipEntry(src, info)) : EMPTY);
    const root = rootOf(nodes);
    editFields(root, edit.fields);
    const count = kids(root, 'PageCount')[0];
    if (count && textOf(count) === '0') setText(count, String(entries.filter((e) => PAGE.test(e.name)).length));
    return rewriteZip(src, entries, new Map([[name, utf8(serializeXml(nodes))]]));
  },
};
