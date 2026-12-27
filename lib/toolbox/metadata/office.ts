/** Word, Excel and PowerPoint files, and OpenDocument ones: their properties are small XML parts in a ZIP. */
import { joinValues, splitValues, utf8 } from './bytes';
import { MetadataError, type Engine, type FieldId, type Fields, type Source } from './types';
import { appendChild, attr, findDeep, kids, make, parseXml, prefixFor, removeChild, rootOf, serializeXml, setText, textOf, xmlText, type XmlElement, type XmlNode } from './xml';
import { readZip, rewriteZip, unzipEntry, type ZipEntry } from './zip';

const NS = {
  cp: 'http://schemas.openxmlformats.org/package/2006/metadata/core-properties',
  dc: 'http://purl.org/dc/elements/1.1/',
  dcterms: 'http://purl.org/dc/terms/',
  xsi: 'http://www.w3.org/2001/XMLSchema-instance',
} as const;

const CORE: Partial<Record<FieldId, readonly [ns: keyof typeof NS, name: string]>> = {
  title: ['dc', 'title'], subject: ['dc', 'subject'], artist: ['dc', 'creator'], keywords: ['cp', 'keywords'], comment: ['dc', 'description'], category: ['cp', 'category'],
  lastModifiedBy: ['cp', 'lastModifiedBy'], date: ['dcterms', 'created'], modified: ['dcterms', 'modified'], language: ['dc', 'language'],
};
const APP: Partial<Record<FieldId, string>> = { company: 'Company', manager: 'Manager' };

const CORE_TYPE = 'application/vnd.openxmlformats-package.core-properties+xml';
const APP_TYPE = 'application/vnd.openxmlformats-officedocument.extended-properties+xml';
const CORE_REL = 'http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties';
const APP_REL = 'http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties';
const HEADER = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n';
const EMPTY_CORE = `${HEADER}<cp:coreProperties xmlns:cp="${NS.cp}" xmlns:dc="${NS.dc}" xmlns:dcterms="${NS.dcterms}" xmlns:dcmitype="http://purl.org/dc/dcmitype/" xmlns:xsi="${NS.xsi}"></cp:coreProperties>`;
const EMPTY_APP = `${HEADER}<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties"></Properties>`;
const EMPTY_CUSTOM = `${HEADER}<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/custom-properties"/>`;

/** A date and time as W3CDTF asks for it, filled out from as little as a year. */
function fullDate(value: string): string {
  const m = /^(\d{4})(?:-(\d\d))?(?:-(\d\d))?(?:T(\d\d:\d\d)(:\d\d)?(?:\.\d+)?(Z|[+-]\d\d:\d\d)?)?$/.exec(value.trim());
  return m ? `${m[1]}-${m[2] ?? '01'}-${m[3] ?? '01'}T${m[4] ?? '00:00'}${m[5] ?? ':00'}${m[6] ?? 'Z'}` : '';
}

const partName = (target: string): string => target.replace(/^\//, '');

interface Part {
  name: string;
  nodes: XmlNode[];
  isNew: boolean;
}

async function open(src: Source) {
  const entries = await readZip(src);
  const load = async (name: string): Promise<XmlNode[] | null> => {
    const e = entries.find((x) => x.name.toLowerCase() === name.toLowerCase());
    return e ? parseXml(xmlText(await unzipEntry(src, e))) : null;
  };
  const rels = await load('_rels/.rels');
  if (!rels) throw new MetadataError('damaged', '_rels');
  const part = async (rel: string, fallback: string, empty: string): Promise<Part> => {
    const el = kids(rootOf(rels), 'Relationship').find((r) => attr(r, 'Type').endsWith(rel.slice(rel.lastIndexOf('/'))));
    const name = el ? partName(attr(el, 'Target')) : fallback;
    const nodes = await load(name);
    return { name, nodes: nodes ?? parseXml(empty), isNew: !nodes };
  };
  return { entries, load, rels, core: await part(CORE_REL, 'docProps/core.xml', EMPTY_CORE), app: await part(APP_REL, 'docProps/app.xml', EMPTY_APP) };
}

const KIND: [RegExp, string][] = [[/^word\//, 'Word'], [/^xl\//, 'Excel'], [/^ppt\//, 'PowerPoint']];

export const officeEngine: Engine = {
  async read(src) {
    const { entries, core, app } = await open(src);
    const fields: Fields = {};
    const put = (field: FieldId, el: XmlElement | undefined) => {
      const value = textOf(el).trim();
      if (value) fields[field] = value;
    };
    for (const [field, [, name]] of Object.entries(CORE) as [FieldId, readonly [string, string]][]) put(field, kids(rootOf(core.nodes), name)[0]);
    for (const [field, name] of Object.entries(APP) as [FieldId, string][]) put(field, kids(rootOf(app.nodes), name)[0]);
    const pages = Number(textOf(kids(rootOf(app.nodes), 'Pages')[0]) || textOf(kids(rootOf(app.nodes), 'Slides')[0]));
    return { tags: { fields, pictures: [], custom: [] }, info: { format: KIND.find(([re]) => entries.some((e) => re.test(e.name)))?.[1] ?? 'Office', ...(pages ? { pages } : {}) } };
  },
  async write(src, edit) {
    const { entries, load, rels, core, app } = await open(src);
    const changes = new Map<string, Uint8Array | null>();
    const root = rootOf(core.nodes);
    if (edit.strip) root.children = [];
    for (const [field, [ns, name]] of Object.entries(CORE) as [FieldId, readonly [keyof typeof NS, string]][]) {
      const raw = edit.fields[field];
      if (raw === undefined) continue;
      const value = ns === 'dcterms' ? fullDate(raw) : raw;
      const el = kids(root, name)[0];
      if (el && value) setText(el, value);
      else if (el) removeChild(root, el);
      else if (value) appendChild(root, make(`${prefixFor(root, NS[ns], ns)}:${name}`, ns === 'dcterms' ? [[`${prefixFor(root, NS.xsi, 'xsi')}:type`, `${prefixFor(root, NS.dcterms, 'dcterms')}:W3CDTF`]] : [], value));
    }
    const appRoot = rootOf(app.nodes);
    // Only what says who made the file. The counts and the program's version are how Office reads it back.
    if (edit.strip) for (const el of kids(appRoot)) if (['Company', 'Manager', 'Template', 'TotalTime', 'HyperlinkBase'].includes(el.name)) removeChild(appRoot, el);
    for (const [field, name] of Object.entries(APP) as [FieldId, string][]) {
      const value = edit.fields[field];
      if (value === undefined) continue;
      const el = kids(appRoot, name)[0];
      if (el && value) setText(el, value);
      else if (el) removeChild(appRoot, el);
      else if (value) appendChild(appRoot, make(name, [], value));
    }
    const write = (p: Part) => changes.set(p.name, utf8(serializeXml(p.nodes)));
    write(core);
    const appChanged = edit.strip || (Object.keys(APP) as FieldId[]).some((f) => edit.fields[f] !== undefined);
    if (appChanged && (!app.isNew || kids(appRoot).length)) write(app);
    if (edit.strip && entries.some((e) => e.name === 'docProps/custom.xml')) changes.set('docProps/custom.xml', utf8(EMPTY_CUSTOM));

    // A new part has to be announced in two places before Office will open the file.
    const added = [[core, CORE_TYPE, CORE_REL], [app, APP_TYPE, APP_REL]].filter(([p]) => (p as Part).isNew && changes.has((p as Part).name)) as [Part, string, string][];
    if (added.length) {
      const types = await load('[Content_Types].xml');
      if (!types) throw new MetadataError('damaged', 'content types');
      added.forEach(([p, type, rel], i) => {
        appendChild(rootOf(types), make('Override', [['PartName', `/${p.name}`], ['ContentType', type]]));
        appendChild(rootOf(rels), make('Relationship', [['Id', `rIdMeta${i + 1}`], ['Type', rel], ['Target', p.name]]));
      });
      changes.set('[Content_Types].xml', utf8(serializeXml(types)));
      changes.set('_rels/.rels', utf8(serializeXml(rels)));
    }
    return rewriteZip(src, entries, changes);
  },
};

/* OpenDocument. */

const ODF_NS = { dc: NS.dc, meta: 'urn:oasis:names:tc:opendocument:xmlns:meta:1.0', office: 'urn:oasis:names:tc:opendocument:xmlns:office:1.0' } as const;
const ODF: Partial<Record<FieldId, readonly [ns: 'dc' | 'meta', name: string]>> = {
  title: ['dc', 'title'], subject: ['dc', 'subject'], comment: ['dc', 'description'], artist: ['meta', 'initial-creator'], lastModifiedBy: ['dc', 'creator'], keywords: ['meta', 'keyword'],
  date: ['meta', 'creation-date'], modified: ['dc', 'date'], language: ['dc', 'language'],
};

async function openOdf(src: Source): Promise<{ entries: ZipEntry[]; nodes: XmlNode[]; root: XmlElement; meta: XmlElement }> {
  const entries = await readZip(src);
  const entry = entries.find((e) => e.name === 'meta.xml');
  if (!entry) throw new MetadataError('layout', 'no meta.xml');
  const nodes = parseXml(xmlText(await unzipEntry(src, entry)));
  const root = rootOf(nodes);
  let meta = findDeep(root, 'meta');
  if (!meta) {
    meta = make(`${prefixFor(root, ODF_NS.office, 'office')}:meta`, []);
    root.children.push(meta);
  }
  return { entries, nodes, root, meta };
}

export const odfEngine: Engine = {
  async read(src) {
    const { entries, meta } = await openOdf(src);
    const fields: Fields = {};
    for (const [field, [, name]] of Object.entries(ODF) as [FieldId, readonly [string, string]][]) {
      const value = joinValues(kids(meta, name).map(textOf));
      if (value) fields[field] = value;
    }
    const kind = entries.find((e) => e.name === 'mimetype');
    const mime = kind ? new TextDecoder().decode(await unzipEntry(src, kind)) : '';
    const stats = kids(meta, 'document-statistic')[0];
    const pages = Number(stats?.attrs.find(([k]) => k.endsWith(':page-count'))?.[1] ?? 0);
    const format = mime.includes('spreadsheet') ? 'OpenDocument spreadsheet' : mime.includes('presentation') ? 'OpenDocument presentation' : 'OpenDocument text';
    return { tags: { fields, pictures: [], custom: [] }, info: { format, ...(pages ? { pages } : {}) } };
  },
  async write(src, edit) {
    const { entries, nodes, root, meta } = await openOdf(src);
    if (edit.strip) meta.children = [];
    for (const [field, [ns, name]] of Object.entries(ODF) as [FieldId, readonly ['dc' | 'meta', string]][]) {
      const raw = edit.fields[field];
      if (raw === undefined) continue;
      for (const el of kids(meta, name)) removeChild(meta, el);
      const values = field === 'keywords' ? splitValues(raw.replace(/,/g, ';')) : [field === 'date' || field === 'modified' ? fullDate(raw).replace(/Z$/, '') : raw];
      for (const v of values) if (v) appendChild(meta, make(`${prefixFor(root, ODF_NS[ns], ns)}:${name}`, [], v));
    }
    return rewriteZip(src, entries, new Map([['meta.xml', utf8(serializeXml(nodes))]]));
  },
};
