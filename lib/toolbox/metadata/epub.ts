/** EPUB: the book's tags are in its package file (OPF), and its cover is one of the pictures that file lists. */
import { fromUtf8, joinValues, sniffImage, splitValues, utf8 } from './bytes';
import { FRONT_COVER, MetadataError, type Engine, type FieldId, type Fields, type Source, type TagEdit } from './types';
import { appendChild, attr, findDeep, kids, localName, make, parseXml, prefixFor, removeChild, rootOf, serializeXml, setAttr, setText, textOf, xmlText, type XmlElement, type XmlNode } from './xml';
import { readZip, rewriteZip, unzipEntry, type ZipEntry } from './zip';

const DC = 'http://purl.org/dc/elements/1.1/';
const OPF = 'http://www.idpf.org/2007/opf';

interface Book {
  entries: ZipEntry[];
  opfPath: string;
  nodes: XmlNode[];
  root: XmlElement;
  metadata: XmlElement;
  manifest: XmlElement;
  /** EPUB 3 describes an element with separate `refines` lines; EPUB 2 with `opf:` attributes. */
  v3: boolean;
}

async function open(src: Source): Promise<Book> {
  const entries = await readZip(src);
  const load = async (name: string) => {
    const e = entries.find((x) => x.name === name);
    if (!e) throw new MetadataError('damaged', name);
    return xmlText(await unzipEntry(src, e));
  };
  const container = rootOf(parseXml(await load('META-INF/container.xml')));
  const rootfile = findDeep(container, 'rootfile');
  const opfPath = decodeURI(rootfile ? attr(rootfile, 'full-path') : '');
  const nodes = parseXml(await load(opfPath));
  const root = rootOf(nodes);
  const [metadata, manifest] = [kids(root, 'metadata')[0], kids(root, 'manifest')[0]];
  if (!metadata || !manifest) throw new MetadataError('damaged', 'OPF');
  return { entries, opfPath, nodes, root, metadata, manifest, v3: Number.parseFloat(attr(root, 'version')) >= 3 };
}

/** An attribute by its name without a prefix ("opf:role" or "role"). */
const local = (el: XmlElement, name: string): string => el.attrs.find(([k]) => localName(k) === name)?.[1] ?? '';

const refines = (m: XmlElement, el: XmlElement, property?: string): XmlElement[] => {
  const id = attr(el, 'id');
  return id ? kids(m, 'meta').filter((x) => attr(x, 'refines') === `#${id}` && (!property || attr(x, 'property') === property)) : [];
};

const roleOf = (m: XmlElement, el: XmlElement): string => local(el, 'role') || textOf(refines(m, el, 'role')[0]).trim();
const fileAs = (m: XmlElement, el: XmlElement): string => local(el, 'file-as') || textOf(refines(m, el, 'file-as')[0]).trim();
const named = (m: XmlElement, name: string): XmlElement | undefined => kids(m, 'meta').find((x) => attr(x, 'name') === name);

const people = (m: XmlElement, role: string): XmlElement[] =>
  [...kids(m, 'creator'), ...kids(m, 'contributor')].filter((el) => {
    const r = roleOf(m, el);
    return r === role || (role === 'aut' && !r && localName(el.name) === 'creator');
  });

const isIsbn = (el: XmlElement): boolean => /^isbn$/i.test(local(el, 'scheme')) || /^(urn:)?isbn:/i.test(textOf(el).trim());

function collection(m: XmlElement): { el: XmlElement; index: string } | null {
  for (const el of kids(m, 'meta')) {
    if (attr(el, 'property') !== 'belongs-to-collection') continue;
    const type = textOf(refines(m, el, 'collection-type')[0]).trim();
    if (!type || type === 'series') return { el, index: textOf(refines(m, el, 'group-position')[0]).trim() };
  }
  return null;
}

/** The date the book came out, not the one its file was last changed on. */
const publicationDate = (m: XmlElement): XmlElement | undefined => {
  const list = kids(m, 'date');
  return list.find((d) => local(d, 'event') === 'publication') ?? list.find((d) => !['modification', 'creation'].includes(local(d, 'event')));
};

function readFields(m: XmlElement): Fields {
  const fields: Fields = {};
  const put = (field: FieldId, value: string) => {
    if (value.trim()) fields[field] = value.trim();
  };
  const all = (name: string) => kids(m, name).map(textOf);
  const title = kids(m, 'title')[0];
  put('title', textOf(title));
  put('titleSort', (title && fileAs(m, title)) || attr(named(m, 'calibre:title_sort') ?? make('x', []), 'content'));
  const authors = people(m, 'aut');
  put('artist', joinValues(authors.map(textOf)));
  put('authorSort', joinValues(authors.map((a) => fileAs(m, a))));
  put('translator', joinValues(people(m, 'trl').map(textOf)));
  put('illustrator', joinValues(people(m, 'ill').map(textOf)));
  put('editor', joinValues(people(m, 'edt').map(textOf)));
  put('publisher', all('publisher')[0] ?? '');
  put('date', textOf(publicationDate(m)));
  put('language', all('language')[0] ?? '');
  put('description', all('description')[0] ?? '');
  put('keywords', joinValues(all('subject')));
  put('copyright', all('rights')[0] ?? '');
  const isbn = kids(m, 'identifier').find(isIsbn);
  put('isbn', isbn ? textOf(isbn).trim().replace(/^(urn:)?isbn:/i, '') : '');
  const series = collection(m);
  const old = named(m, 'calibre:series');
  put('series', series ? textOf(series.el) : old ? attr(old, 'content') : '');
  const index = named(m, 'calibre:series_index');
  put('seriesIndex', (series?.index || (index ? attr(index, 'content') : '')).replace(/\.0+$/, ''));
  return fields;
}

function editFields(book: Book, edit: Fields): void {
  const { metadata: m, root, v3 } = book;
  const dc = prefixFor(root.attrs.some(([, v]) => v === DC) ? root : m, DC, 'dc');
  const before = readFields(m);
  const remove = (el: XmlElement) => {
    for (const r of refines(m, el)) removeChild(m, r);
    removeChild(m, el);
  };
  let serial = 0;
  const ids = new Set<string>();
  const collect = (el: XmlElement) => {
    ids.add(attr(el, 'id'));
    kids(el).forEach(collect);
  };
  collect(root);
  const newId = (base: string): string => {
    for (;;) {
      const id = `${base}${++serial}`;
      if (!ids.has(id)) {
        ids.add(id);
        return id;
      }
    }
  };
  const meta = (attrs: [string, string][], value = '') => appendChild(m, value ? make('meta', attrs, value) : make('meta', attrs));
  /** Say `property` about `el`, in the way this book's version says such things. */
  const describe = (el: XmlElement, property: string, value: string) => {
    if (!value) return;
    if (!v3) {
      setAttr(el, `${prefixFor(m, OPF, 'opf')}:${property}`, value);
      return;
    }
    if (!attr(el, 'id')) setAttr(el, 'id', newId('meta-'));
    meta([['refines', `#${attr(el, 'id')}`], ['property', property], ...(property === 'role' ? [['scheme', 'marc:relators'] as [string, string]] : [])], value);
  };
  const single = (field: FieldId, name: string, el = kids(m, name)[0]) => {
    const value = edit[field];
    if (value === undefined) return;
    if (el && value) setText(el, value);
    else if (el) remove(el);
    else if (value) appendChild(m, make(`${dc}:${name}`, [], value));
  };

  // A book must have a title and a language; clearing either leaves it as it was.
  if (edit.title) single('title', 'title');
  if (edit.language) single('language', 'language');
  single('publisher', 'publisher');
  single('date', 'date', publicationDate(m));
  single('description', 'description');
  single('copyright', 'rights');
  if (edit.titleSort !== undefined) {
    const title = kids(m, 'title')[0];
    const old = named(m, 'calibre:title_sort');
    if (old) removeChild(m, old);
    if (title) {
      for (const r of refines(m, title, 'file-as')) removeChild(m, r);
      for (const [k] of [...title.attrs]) if (localName(k) === 'file-as') setAttr(title, k, null);
      if (v3) describe(title, 'file-as', edit.titleSort);
      else if (edit.titleSort) meta([['name', 'calibre:title_sort'], ['content', edit.titleSort]]);
    }
  }
  if (edit.keywords !== undefined) {
    kids(m, 'subject').forEach(remove);
    for (const s of splitValues(edit.keywords.replace(/,/g, ';'))) appendChild(m, make(`${dc}:subject`, [], s));
  }
  for (const [field, role, element] of [['artist', 'aut', 'creator'], ['translator', 'trl', 'contributor'], ['illustrator', 'ill', 'contributor'], ['editor', 'edt', 'contributor']] as const) {
    if (edit[field] === undefined && !(field === 'artist' && edit.authorSort !== undefined)) continue;
    people(m, role).forEach(remove);
    const sorts = field === 'artist' ? splitValues(edit.authorSort ?? before.authorSort ?? '') : [];
    splitValues(edit[field] ?? before[field] ?? '').forEach((name, i) => {
      const el = make(`${dc}:${element}`, [], name);
      appendChild(m, el);
      describe(el, 'role', role);
      describe(el, 'file-as', sorts[i] ?? '');
    });
  }
  if (edit.isbn !== undefined) {
    const old = kids(m, 'identifier').find(isIsbn);
    const code = edit.isbn.replace(/[\s-]/g, '');
    if (old && code) setText(old, /^urn:/i.test(textOf(old).trim()) || v3 ? `urn:isbn:${code}` : code);
    // The identifier the book is known by stays, whatever it is.
    else if (old && attr(old, 'id') !== attr(root, 'unique-identifier')) remove(old);
    else if (!old && code) appendChild(m, v3 ? make(`${dc}:identifier`, [], `urn:isbn:${code}`) : make(`${dc}:identifier`, [[`${prefixFor(m, OPF, 'opf')}:scheme`, 'ISBN']], code));
  }
  if (edit.series !== undefined || edit.seriesIndex !== undefined) {
    const name = edit.series ?? before.series ?? '';
    const index = edit.seriesIndex ?? before.seriesIndex ?? '';
    const old = collection(m);
    if (old) remove(old.el);
    for (const n of ['calibre:series', 'calibre:series_index']) {
      const el = named(m, n);
      if (el) removeChild(m, el);
    }
    if (name) {
      if (v3) {
        const el = make('meta', [['property', 'belongs-to-collection'], ['id', newId('series-')]], name);
        appendChild(m, el);
        describe(el, 'collection-type', 'series');
        describe(el, 'group-position', index);
      }
      // Most reading apps and calibre look here, in books of either version.
      meta([['name', 'calibre:series'], ['content', name]]);
      if (index) meta([['name', 'calibre:series_index'], ['content', index]]);
    }
  }
}

/* The cover. */

const folderOf = (path: string): string => path.slice(0, path.lastIndexOf('/') + 1);

/** `href` from the package file as a name in the ZIP. */
function resolve(opfPath: string, href: string): string {
  const parts: string[] = [];
  for (const p of (folderOf(opfPath) + safeDecode(href.split('#')[0]!)).split('/')) {
    if (p === '..') parts.pop();
    else if (p && p !== '.') parts.push(p);
  }
  return parts.join('/');
}

const safeDecode = (s: string): string => {
  try {
    return decodeURIComponent(s);
  } catch {
    return s;
  }
};

function coverItem(book: Book): XmlElement | undefined {
  const items = kids(book.manifest, 'item');
  const isImage = (el: XmlElement) => attr(el, 'media-type').startsWith('image/');
  const id = named(book.metadata, 'cover');
  return (
    items.find((el) => attr(el, 'properties').split(/\s+/).includes('cover-image')) ??
    (id && items.find((el) => isImage(el) && (attr(el, 'id') === attr(id, 'content') || attr(el, 'href') === attr(id, 'content')))) ??
    items.find((el) => isImage(el) && /cover/i.test(`${attr(el, 'id')} ${attr(el, 'href')}`))
  );
}

async function setCover(src: Source, book: Book, picture: { mime: string; data: Uint8Array } | null, changes: Map<string, Uint8Array | null>): Promise<void> {
  const { manifest, metadata, v3, opfPath } = book;
  let item = coverItem(book);
  const mark = named(metadata, 'cover');
  if (!picture) {
    // The picture may be on a page, so it stays in the book and is only no longer its cover.
    if (mark) removeChild(metadata, mark);
    if (item && attr(item, 'properties')) setAttr(item, 'properties', attr(item, 'properties').split(/\s+/).filter((p) => p !== 'cover-image').join(' ') || null);
    return;
  }
  const ext = picture.mime === 'image/png' ? 'png' : picture.mime === 'image/gif' ? 'gif' : picture.mime === 'image/webp' ? 'webp' : 'jpg';
  const taken = new Set(book.entries.map((e) => e.name.toLowerCase()));
  const fresh = (dir: string): string => {
    for (let i = 0; ; i++) {
      const href = `${dir}cover${i ? `-${i + 1}` : ''}.${ext}`;
      if (!taken.has(resolve(opfPath, href).toLowerCase())) return href;
    }
  };
  if (item && attr(item, 'media-type').replace('jpg', 'jpeg') === picture.mime) changes.set(resolve(opfPath, attr(item, 'href')), picture.data);
  else if (item) {
    // Another kind of picture needs another name, and the pages that show the old one must follow it.
    const old = attr(item, 'href');
    const next = fresh(folderOf(old));
    changes.set(resolve(opfPath, old), null);
    changes.set(resolve(opfPath, next), picture.data);
    setAttr(item, 'href', next);
    setAttr(item, 'media-type', picture.mime);
    await renameInPages(src, book, old.slice(old.lastIndexOf('/') + 1), next.slice(next.lastIndexOf('/') + 1), changes);
  } else {
    const href = fresh('');
    item = make('item', [['id', 'cover-image'], ['href', href], ['media-type', picture.mime]]);
    let n = 1;
    while (kids(manifest, 'item').some((x) => attr(x, 'id') === attr(item!, 'id'))) setAttr(item, 'id', `cover-image-${++n}`);
    appendChild(manifest, item);
    changes.set(resolve(opfPath, href), picture.data);
  }
  if (v3 && !attr(item, 'properties').split(/\s+/).includes('cover-image')) setAttr(item, 'properties', `${attr(item, 'properties')} cover-image`.trim());
  if (mark) setAttr(mark, 'content', attr(item, 'id'));
  else appendChild(metadata, make('meta', [['name', 'cover'], ['content', attr(item, 'id')]]));
}

async function renameInPages(src: Source, book: Book, from: string, to: string, changes: Map<string, Uint8Array | null>): Promise<void> {
  for (const el of kids(book.manifest, 'item')) {
    if (!/xhtml|css|dtbncx/.test(attr(el, 'media-type'))) continue;
    const name = resolve(book.opfPath, attr(el, 'href'));
    const entry = book.entries.find((e) => e.name === name);
    if (!entry || entry.size > 4_000_000) continue;
    const page = fromUtf8(await unzipEntry(src, entry));
    // Only as a whole file name: "cover.png" and not the end of "back-cover.png".
    const next = page.replace(new RegExp(`(["'(/])${from.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}(?=["')#])`, 'g'), `$1${to}`);
    if (next !== page) changes.set(name, utf8(next));
  }
}

export const epubEngine: Engine = {
  async read(src) {
    const book = await open(src);
    const item = coverItem(book);
    const entry = item && book.entries.find((e) => e.name === resolve(book.opfPath, attr(item, 'href')));
    const data = entry && (await unzipEntry(src, entry).catch(() => null));
    const mime = data ? (sniffImage(data) ?? attr(item!, 'media-type')) : '';
    return {
      tags: { fields: readFields(book.metadata), custom: [], pictures: data ? [{ type: FRONT_COVER, mime, data, description: '' }] : [] },
      info: { format: `EPUB ${attr(book.root, 'version') || '2.0'}` },
    };
  },
  async write(src, edit: TagEdit) {
    const book = await open(src);
    const changes = new Map<string, Uint8Array | null>();
    editFields(book, edit.fields);
    if (edit.pictures) await setCover(src, book, edit.pictures.find((p) => p.type === FRONT_COVER) ?? edit.pictures[0] ?? null, changes);
    const xml = serializeXml(book.nodes);
    changes.set(book.opfPath, utf8(xml.startsWith('<?xml') ? xml : `<?xml version="1.0" encoding="utf-8"?>\n${xml}`));
    return rewriteZip(src, book.entries, changes);
  },
};
