/**
 * THE EPOCH'S CHECKLIST (owner, 2026-12-30: "make sure this updates all of the site's visuals, everything, layout,
 * everything, no stone left unturned"; docs/design/epoch.md).
 *
 * Every page of the site stands in the space, on glass, under a poster of a title. That is the frame. A page is DONE when
 * its layout is the epoch's own too, and it is given that when it is drawn by Rust (docs/design/sets.md: "a page gets its
 * new design as it moves"). This file holds the pages that still have the layout they had before. It only gets shorter:
 * a page that is done and still listed fails, and so does a page that is neither done nor listed, so none is forgotten.
 */
import { globSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

const ROOT = process.cwd();
const read = (path: string) => readFileSync(join(ROOT, path), 'utf8');

/** By the first part of the address, what is left of it. */
const STILL_OLD: Record<string, string> = {
  account: '/connect',
  admin: [
    '/alarms /albums/$ /albums /analytics /api-keys /appeals /audit /blog/$/edit /blog /blog/new /bots',
    '/canvas /census /communities /daily-puzzles /deepseek /deletions /delight /economy /email',
    '/emoji-packs /feedback /flags . /insights /jobs /library /lookup /market /media-sweep /medschools /outbox',
    '/patch-notes /performance /predictions /qotd /reading /redemptions /release-notes /reports',
    '/rideshare /safety /security-reports /slice-it-content /slice-it /speedruns /studio-challenges',
    '/sweeps /user-builds /users /webhooks',
  ].join(' '),
  advent: '.',
  blog: '/$',
  builds: '/$ /$/issues',
  c: '/$/invite/$ /$/read/$ /$/wiki/$ /$/wiki',
  calendar: '.',
  canvas: '.',
  compete: '.',
  connections: '/mine /new /u/$',
  developer: '/explorer /webhooks',
  'emoji-packs': '.',
  exchange: '/$ .',
  feeds: '/$ .',
  groups: '/$ . /join/$',
  help: '.',
  hunt: '.',
  jams: '/$ .',
  'lights-out': '/b/$ /boards /new',
  lists: '/$',
  marathon: '/$ .',
  mjify: '.',
  moments: '/$',
  'office-hours': '/$ .',
  personas: '/$',
  'photo-of-the-day': '.',
  progress: '. /compare',
  qotd: '.',
  rings: '/$ .',
  rmexchange: '/trade/$',
  'rmhbox-packs': '.',
  roadmap: '.',
  safety: '/pile-on',
  saves: '.',
  series: '/$ .',
  settings: [
    '/blocked /cloud-saves /content /device /feedback /game-assists /keyboard /layout /lists',
    '/notifications /preview /privacy /profile /replays /security',
  ].join(' '),
  share: '.',
  'site-history': '.',
  spaces: '/$',
  study: '/$ /$/edit /$/practice /browse . /review /stats',
  thread: '/$',
  tools: [
    '/bingo /bingo/$ /calc /clip /codeformat /colorblind /compress /convert /cron-builder /cron /crop',
    '/csv /data /datauri /downloader /hash /json /locale /markdown /metadata /ocr /password /pdf /qr',
    '/regex /sql /timezones',
  ].join(' '),
  tournaments: '/$',
  translate: '.',
  trash: '.',
  wager: '/$',
  wallet: '.',
  when: '/$ .',
};

/** An address without the names of its parts, as the router and Rust's list both have it. */
const plain = (id: string) =>
  id
    .replace(/[$:][A-Za-z]+/g, '$')
    .replace(/_(?=\/|$)/g, '')
    .replace(/(?<=.)\/$/, '');

/** Every page under app/routes/_site by its address. One without a component only sends the reader on. */
const pages = globSync('app/routes/_site/**/*.tsx', { cwd: ROOT })
  .filter((file) => !file.endsWith('/route.tsx'))
  .flatMap((file) => {
    const source = read(file);
    const id = /createFileRoute\(\s*'\/_site([^']+)'/.exec(source)?.[1];
    if (!id) throw new Error(`${file} names no route`);
    return /\bcomponent\s*[:,]/.test(source) ? [plain(id)] : [];
  });

const drawn = new Set(
  [...read('web-rs/crates/ui/src/pages/mod.rs').matchAll(/^\s+path: "([^"]+)"/gm)].map(([, path]) => plain(path!)),
);
const old = new Set(
  Object.entries(STILL_OLD).flatMap(([first, rest]) =>
    rest.split(' ').map((part) => `/${first}${part === '.' ? '' : part}`),
  ),
);

describe('the pages of the epoch', () => {
  it('found the pages', () => {
    expect(pages.length).toBeGreaterThan(200);
    expect(drawn.size).toBeGreaterThan(40);
  });

  it('forgets none: every page is done or on the list', () => {
    expect(pages.filter((id) => !drawn.has(id) && !old.has(id))).toEqual([]);
  });

  it('keeps no page on the list that is done or gone', () => {
    expect([...old].filter((id) => drawn.has(id) || !pages.includes(id))).toEqual([]);
  });
});
