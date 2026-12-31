/** A project: paths, its files and their history, diffs, zips in and out, and how it is stored. */
import { strToU8, unzipSync, zipSync, type Zippable } from 'fflate';
import { buildManifest, validateForCloud } from '@/lib/tf2-hud/cloud';
import { fromEditor, lineEndingOf, offsetInEditor, toEditor } from '@/lib/tf2-hud/kv/line-endings';
import { BaseCache } from '@/lib/tf2-hud/project/base';
import { diffLines, diffStats, withContext } from '@/lib/tf2-hud/project/diff';
import {
  binaryContent,
  changedFiles,
  contentBytes,
  listPaths,
  statusOf,
  textContent,
} from '@/lib/tf2-hud/project/model';
import {
  ALLOWED_HUD_EXTENSIONS,
  categoryOf,
  extOf,
  INCOMPRESSIBLE_EXTENSIONS,
  maxBytesFor,
  sanitizePath,
} from '@/lib/tf2-hud/project/paths';
import type { BaseIndex, FileContent, HudMeta, Overlay } from '@/lib/tf2-hud/project/types';
import { decodeUtf8, sha1Hex, sha1OfText } from '@/lib/tf2-hud/util/sha1';
import {
  aspectLabel,
  clampResolution,
  DEFAULT_VIEW,
  RESOLUTIONS,
  screenOf,
  virtualSize,
  widthForAspect,
} from '@/lib/tf2-hud/view';
import { buildHudZip } from '@/lib/tf2-hud/zip/build';
import { buildInfoVdf, buildReadme, slugify } from '@/lib/tf2-hud/zip/export';
import { detectRoot, importZip, ImportError } from '@/lib/tf2-hud/zip/import';
import type { Case } from '../../../../scripts/web-rs/compare';
import { FILES, base, dice } from './base';

export const KEPT = 92;
type Dice = ReturnType<typeof dice>;

// The device's storage, and the time, as the page has them.
const stored = new Map<string, string>();
const storage = {
  getItem: (key: string) => stored.get(key) ?? null,
  setItem: (key: string, value: string) => void stored.set(key, value),
  removeItem: (key: string) => void stored.delete(key),
};
const page = globalThis as { window?: unknown };
page.window = { localStorage: storage };
const { useTf2HudPrefs } = await import('@/lib/tf2-hud/prefs');
const { useEditor, baseCache, beginGesture, endGesture } = await import('@/lib/tf2-hud/store');
delete page.window;
globalThis.fetch = async () => new Response('A licence', { status: 200 });

const bytes = (text: string, at: number) => Buffer.byteLength(text.slice(0, at));
const hex = (data: Uint8Array) => Buffer.from(data).toString('hex');

const NAMES = [
  'resource',
  'Resource',
  'ui',
  'UI',
  'scripts',
  'materials',
  'hud',
  'sound',
  'a.res',
  'A.RES',
  'b2.res',
  'b10.res',
  'x.vmt',
  'x.VTF',
  'info.vdf',
  'Info.vdf',
  'font.ttf',
  'hit.wav',
  'readme',
  '.git',
  '.res',
  'run.exe',
  '__MACOSX',
  'Thumbs.db',
  'my hud',
  'é.res',
  'clientscheme.res',
  '..',
  '.',
  '',
  'C:',
  'a<b.txt',
  'nul\0.res',
  '\u{1F600}.png',
  'x\ny.res',
];
const path = (d: Dice) =>
  Array.from({ length: 1 + d.upTo(4) }, () => d.pick(NAMES)).join(d.pick(['/', '/', '/', '\\', '//']));

function paths(d: Dice): Case {
  const all = Array.from({ length: 12 }, () => path(d));
  if (d.next() < 0.2) all.push(`resource/${'é'.repeat(d.pick([228, 229, 230, 231, 232, 300]))}.res`);
  return {
    ask: { paths: all },
    got: all.map((p) => [
      sanitizePath(p),
      extOf(p),
      categoryOf(p),
      maxBytesFor(p),
      ALLOWED_HUD_EXTENSIONS.has(extOf(p)),
      INCOMPRESSIBLE_EXTENSIONS.has(extOf(p)),
    ]),
  };
}

function texts(d: Dice): Case {
  const text = Array.from({ length: d.upTo(30) }, () =>
    d.pick(['a', 'é', '\u{1F600}', '\r\n', '\n', '\r', '\t', ' ']),
  ).join('');
  const doc = toEditor(text);
  const data = Uint8Array.from({ length: d.upTo(200) }, () => (d.next() < 0.6 ? 97 + d.upTo(20) : d.upTo(256)));
  // Not in the middle of a letter: neither side is ever asked about that.
  const at = [...text].slice(0, d.upTo(31)).join('').length;
  return {
    ask: { text, at: bytes(text, at), data: [...data] },
    got: [
      lineEndingOf(text) === '\r\n',
      doc,
      fromEditor(doc, '\r\n'),
      bytes(doc, offsetInEditor(text, at)),
      sha1OfText(text),
      sha1Hex(data),
      decodeUtf8(data),
    ],
  };
}

function diff(d: Dice): Case {
  const lines = (count: number) =>
    Array.from({ length: count }, () => d.pick(['a', 'b', 'c', '', '{', '}', 'long line é', '\r']));
  let old = lines(d.upTo(25)).join(d.pick(['\n', '\r\n']));
  const file = d.next() < 0.3 ? d.pick(FILES) : undefined;
  if (file) old = base(file)!;
  const edits = Array.from({ length: d.upTo(5) }, () => ({ at: d.next(), cut: d.upTo(6), add: lines(d.upTo(4)) }));
  const split = old.split('\n');
  for (const { at, cut, add } of edits) split.splice(Math.floor(at * split.length), cut, ...add);
  const around = d.upTo(5);
  const all = diffLines(old, split.join('\n'));
  return {
    ask: { ...(file ? { file } : { old }), edits, around },
    got: [all, diffStats(all), withContext(all, around)],
  };
}

/** Nothing the same, which costs the most, and past what is compared at all. */
function longDiff(d: Dice): Case {
  const [a, b] = [d.upTo(700), d.upTo(700)].map((n) => (d.next() < 0.2 ? n * 6 : n)) as [number, number];
  const of = (n: number, by: number) => Array.from({ length: n }, (_, i) => (i * i * by) % 23).join('\n');
  const all = diffLines(of(a, 3), of(b, 5));
  return { ask: { long: [a, b] }, got: [all, diffStats(all), withContext(all, 3)] };
}

const FILE_NAMES = [
  'resource/ui/a.res',
  'resource/ui/b2.res',
  'resource/ui/b10.res',
  'resource/ui/sub/c.res',
  'resource/ui/sub/d.res',
  'resource/clientscheme.res',
  'scripts/hud.txt',
  'materials/hud/x.vtf',
  'materials/hud/x.vmt',
  'info.vdf',
];
const CONTENTS = ['', '"a" {}', '"b" {\r\n}\r\n', 'é\u{1F600}', 'x'.repeat(40)];

function index(files: [string, string][]): BaseIndex {
  return {
    version: 2,
    source: { repo: 'r', commit: 'c0', license: 'GPL' },
    files: new Map(files.map(([p, text]) => [p, { size: Buffer.byteLength(text), sha1: sha1OfText(text) }])),
  };
}

const shown = (c: FileContent | null) => (c ? [c.kind, c.sha1, hex(contentBytes(c))] : null);
const listed = (o: Overlay) => [...o].map(([p, c]) => [p, shown(c)]);
const about = (o: Overlay, i: BaseIndex | undefined) => ({
  files: listed(o),
  status: FILE_NAMES.map((p) => statusOf(o, i, p)),
  paths: listPaths(o, i),
  changed: changedFiles(o, i),
  manifest: buildManifest(o),
  refused: validateForCloud(o),
});

/** What an author does, one after the other, with the history it leaves. */
async function history(d: Dice): Promise<Case> {
  const own = FILE_NAMES.filter(() => d.next() < 0.5).map((p) => [p, d.pick(CONTENTS)] as [string, string]);
  // Files of a name are of a kind, and a binary one of the base is read as text by nobody.
  const now = { at: 1000 };
  const real = Date.now;
  Date.now = () => now.at;
  const i = index(own);
  const cache = baseCache as unknown as {
    bytes: Map<string, Uint8Array>;
    texts: Map<string, string>;
    ensure: () => Promise<void>;
  };
  cache.ensure = async () => {};
  cache.bytes.clear();
  cache.texts.clear();
  for (const [p, text] of own) cache.bytes.set(p, strToU8(text));
  const s = () => useEditor.getState();
  s().newProject();
  useEditor.setState({ baseIndex: i });
  const steps: unknown[] = [];
  const got: unknown[] = [];
  for (let n = 1 + d.upTo(12); n > 0; n--) {
    now.at += d.pick([10, 500, 899, 900, 5000]);
    const file = d.pick(FILE_NAMES);
    const text = d.pick(CONTENTS);
    const folder = d.pick(['resource/ui/', 'resource/ui/sub/', 'resource/', 'nothing/']);
    const key = d.pick([undefined, 'drag', 'k']);
    const step = d.pick<[string, ...unknown[]]>([
      ['write', file, text, key ?? null],
      ['write', file, text, key ?? null],
      ['create', d.pick([file, 'New\\b.res', '../a', 'x/y.png']), text],
      ['delete', d.pick([file, folder])],
      ['rename', file, d.pick(FILE_NAMES)],
      ['rename', folder, d.pick(['resource/hud', 'resource/ui', 'a/../b', 'resource/ui/deeper'])],
      ['revert', file],
      ['revertAll'],
      ['travel', d.upTo(7) - 3],
      ['batch', Object.entries({ [file]: text, [d.pick(FILE_NAMES)]: d.pick(CONTENTS) }), key ?? null],
      ['gesture', d.pick(['drag', null])],
    ]);
    const [what, a, b, c] = step as [string, never, never, never];
    if (what === 'write') s().writeText(a, b, c ?? undefined);
    if (what === 'create') s().createFile(a, b);
    if (what === 'delete') s().deletePath(a);
    if (what === 'rename') s().renamePath(a, b);
    if (what === 'revert') s().revertPath(a);
    if (what === 'revertAll') s().revertAll();
    if (what === 'travel') s().travel(a);
    if (what === 'batch') s().applyBatch('Several', Object.fromEntries(a), b ?? undefined);
    if (what === 'gesture') (a ? beginGesture : endGesture)(a);
    await new Promise((done) => setImmediate(done));
    steps.push([now.at, ...step]);
    const all = (list: { label: string; at: number; overlay: Overlay }[]) =>
      list.map((e) => [e.label, e.at, listed(e.overlay)]);
    got.push([all(s().past), all(s().future), FILE_NAMES.map((p) => s().readText(p) ?? null)]);
  }
  got.push(about(s().overlay, i), about(s().overlay, undefined));
  endGesture();
  Date.now = real;
  return { ask: { base: own, steps }, got };
}

const META = (d: Dice): HudMeta => ({
  name: d.pick([
    'Cool HUD!',
    '',
    '../../Évil / Name',
    'a "b" \\c\r\n\r\nd',
    'x'.repeat(60),
    'ÿ_-_ß 1',
    '\u{1F600}\u{1F600}',
  ]),
  description: d.pick(['', 'd', 'two\nlines\n\n\nand "more"']),
  author: d.pick(['', 'me', '\r\nme\n']),
  tags: d.pick([[], ['a', 'é']]),
});

const overlay = (d: Dice): Map<string, FileContent | null> =>
  new Map(
    Array.from({ length: d.upTo(6) }, () => {
      const p = d.pick([...FILE_NAMES, 'LICENSE', 'resource/_rmh_blocks.txt', 'resource/é.res', 'materials/a.png']);
      const text = d.pick([...CONTENTS, 'panel "a" '.repeat(d.upTo(900))]);
      const c = /\.(vtf|png)$/.test(p) ? binaryContent(strToU8(text)) : textContent(text);
      return [p, d.next() < 0.2 ? null : c];
    }),
  );
const record = (o: Overlay) =>
  [...o].map(([p, c]) => [p, c === null ? null : c.kind === 'text' ? c.text : [...c.bytes]]);

async function out(d: Dice): Promise<Case> {
  const meta = META(d);
  const own = FILE_NAMES.filter(() => d.next() < 0.5).map((p) => [p, d.pick(CONTENTS)] as [string, string]);
  const changed = overlay(d);
  const scope = d.pick(['full', 'changed'] as const);
  const cache = new BaseCache({
    manifest: async () => ({
      version: 2,
      source: { repo: '', commit: 'c0', license: '' },
      files: own.map(([p, text]) => [p, 1, sha1OfText(text)]),
    }),
    file: async (p) => strToU8(own.find(([name]) => name === p)![1]),
  });
  const opts = { includeInfoVdf: d.next() < 0.7, includeEditorData: d.next() < 0.4 };
  const blob = await buildHudZip({ meta, overlay: changed, base: cache, scope, ...opts });
  const files = unzipSync(new Uint8Array(await blob.arrayBuffer()));
  return {
    ask: { export: scope, meta, base: own, files: record(changed), ...opts },
    got: {
      files: Object.entries(files)
        .map(([name, data]) => [name, hex(data)])
        .sort(([a], [b]) => (a! < b! ? -1 : 1)),
      slug: slugify(meta.name),
      info: buildInfoVdf(meta),
      readme: buildReadme(meta, scope, 'c0'),
    },
  };
}

/** A zip somebody chose: a HUD, or something made to look like one, or to do harm. */
async function into(d: Dice): Promise<Case> {
  const own = FILE_NAMES.filter(() => d.next() < 0.5).map((p) => [p, d.pick(CONTENTS)] as [string, string]);
  const root = d.pick(['', '', 'my hud/', 'tf/custom/x/', '/', '../']);
  const entries: Zippable = {};
  for (let n = d.upTo(9); n >= 0; n--) {
    const name = d.next() < 0.7 ? root + d.pick([...FILE_NAMES, ...FILE_NAMES.map((p) => p.toUpperCase())]) : path(d);
    const text = d.pick([
      ...CONTENTS,
      'abcabc\n'.repeat(d.upTo(300)),
      String.fromCharCode(...Array.from({ length: 90 }, () => 32 + d.upTo(90))),
    ]);
    const data = d.next() < 0.15 ? Uint8Array.from({ length: d.upTo(60) }, () => d.upTo(256)) : strToU8(text);
    entries[name || 'x'] = [data, { level: d.pick([0, 1, 6, 9]) as 0 }];
  }
  let zip = zipSync(entries, { mtime: new Date(2020, 1, 1) });
  const harm = d.next();
  if (harm < 0.45) {
    zip = zip.slice();
    // Most of what can go wrong is in the list at the end.
    const from = harm < 0.3 ? 0 : Math.max(0, zip.length - 300);
    for (let n = 1 + d.upTo(3); n > 0; n--) zip[from + d.upTo(zip.length - from)] = d.pick([0, 1, 8, 255, d.upTo(256)]);
  } else if (harm < 0.5) zip = zip.slice(d.pick([0, 1, 30]), d.upTo(zip.length));
  else if (harm < 0.55) zip = Uint8Array.from([...zip, ...Array.from({ length: d.upTo(40) }, () => 7)]);
  const limits =
    d.next() < 0.3 ? { maxEntries: d.upTo(8), maxFileBytes: d.upTo(500), maxTotalBytes: d.upTo(1500) } : undefined;
  const ask = { zip: Buffer.from(zip).toString('base64'), base: own, limits: limits ?? null };
  try {
    const read = await importZip(zip, index(own), limits);
    return {
      ask,
      got: { ...read, overlay: listed(read.overlay), infoVdf: read.infoVdf ?? null },
    };
  } catch (error) {
    if (!(error instanceof ImportError)) throw error;
    return { ask, got: [error.code, error.message] };
  }
}

/** What the page keeps on the device, and what it finds there. */
function kept(d: Dice): Case {
  if (d.next() < 0.5) {
    // As `local-drafts.ts` puts it in the store, bytes as numbers.
    const draft = {
      id: 'd1',
      meta: META(d),
      updatedAt: d.upTo(1e9) * 1000,
      files: record(overlay(d)),
      ...(d.next() < 0.5 ? { remoteId: 'r1' } : {}),
    };
    const back = new Map(
      draft.files.map(([p, data]) => [
        p as string,
        data === null
          ? null
          : typeof data === 'string'
            ? textContent(data)
            : binaryContent(Uint8Array.from(data as number[])),
      ]),
    );
    return { ask: { draft }, got: { back: listed(back), again: draft } };
  }
  const state = {
    ...(d.next() < 0.7 ? { treeOpen: d.next() < 0.5 } : {}),
    rightTab: d.pick(['blocks', 'diff', 'assets']),
    mode: d.pick(['live', 'design']),
    ...(d.next() < 0.5
      ? { liveMap: 'cp_"é"\t', recentColors: Array.from({ length: d.upTo(14) }, (_, n) => `${n} 0 0 255`).slice(0, 12) }
      : {}),
    blockScope: d.pick(['block', 'panel']),
    treeFilter: d.pick(['all', 'modified', 'problems']),
  };
  const text =
    d.next() < 0.1
      ? d.pick(['', '{', 'null', '{"state":1}'])
      : JSON.stringify({ state, version: d.next() < 0.9 ? 1 : 2 });
  const color = `${d.upTo(14)} 0 0 255`;
  const quiet = console.error;
  console.error = () => {};
  stored.clear();
  useTf2HudPrefs.setState(useTf2HudPrefs.getInitialState(), true);
  stored.set('rmh-tf2-hud-prefs', text);
  void useTf2HudPrefs.persist.rehydrate();
  console.error = quiet;
  useTf2HudPrefs.getState().pushRecentColor(color);
  return { ask: { prefs: text, color }, got: JSON.parse(stored.get('rmh-tf2-hud-prefs')!) };
}

async function rest(d: Dice): Promise<Case> {
  if (d.next() < 0.4) {
    const [w, h] = [
      d.pick([0, 319.5, 640, 1280, 1000, 1125, 9999, d.upTo(8000), d.upTo(800000) / 100]),
      d.pick([0, 480, 1000, 720.5, 1 + d.upTo(8000)]),
    ];
    const resolution = d.pick([...RESOLUTIONS.map((r) => r.id), 'custom', 'none']);
    return {
      ask: { size: [w, h], resolution },
      got: [
        aspectLabel(w, h),
        clampResolution(w, h),
        h ? virtualSize(w, h) : null,
        widthForAspect(16 / 9, h),
        screenOf({ ...DEFAULT_VIEW, resolution, custom: { w, h } }),
        RESOLUTIONS,
        { ...DEFAULT_VIEW, zoom: null },
      ],
    };
  }
  const names = [
    ...FILE_NAMES,
    'materials/hud/a_mask.vtf',
    'materials/hud/ammo_area_x.vtf',
    'materials/vgui/message_dialog_mask.vtf',
    'materials/hud/mask.vtf',
    'materials/hud/sub/a_mask.vtf',
  ];
  const some = () => Array.from({ length: 1 + d.upTo(8) }, () => d.pick(names));
  const own = names.filter(() => d.next() < 0.4);
  const all: [string, number, string][] = own.map((p) => [p, 3, sha1OfText(p)]);
  const asked: unknown[] = [];
  const cache = new BaseCache({
    manifest: async () => ({ source: {}, files: all }),
    file: async (p, sha1) => (asked.push([p, sha1, false]), strToU8(`\ufeff${p}`)),
    bundled: async (p) => (asked.push([p, null, true]), undefined),
  });
  const rounds = [some(), some()];
  const got = [];
  for (const wanted of rounds) {
    await cache.ensure(wanted);
    got.push([
      asked.splice(0).sort((a, b) => ((a as string[])[0]! < (b as string[])[0]! ? -1 : 1)),
      names.map((p) => cache.getText(p) ?? null),
    ]);
  }
  return { ask: { files: all, rounds, names }, got };
}

export async function* cases(count: number): AsyncGenerator<Case> {
  const kinds = [paths, texts, diff, history, out, into, into, into, kept, rest, history];
  for (let i = 0; i < count; i++) {
    const d = dice(i * 6151 + 29);
    if (i % 97 === 50) yield longDiff(d);
    else if (i % 50 === 20) {
      const all = Array.from({ length: 1 + d.upTo(8) }, () => sanitizePath(path(d))).filter((p) => p !== null);
      yield { ask: { root: all }, got: detectRoot(all) };
    } else yield await kinds[i % kinds.length]!(d);
  }
}
