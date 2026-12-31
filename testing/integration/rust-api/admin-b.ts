/**
 * The desk's removals that reach the file store, the media sweep, the on-call alarms and a story's suggestions. A
 * removal is sent twice at once, as every write is, and asked again of what is already gone.
 */
import type { Case, Domain, World } from './cases';
import { insert } from './insert';

const id = ({ ids }: World, name: string) => `${ids.member.replace(/[^A-Za-z0-9]/g, '')}ab${name}`;
const day = (n: number) => new Date(Date.UTC(2026, 1, n)).toISOString();

const audit = ({ ids }: World) => ({
  text: `select "adminId", action, "targetType", "targetId", detail from admin_audit_log
    where "adminId" = $1 and (action like 'album.%' or action = 'library.delete' or action like 'media\\_%'
      or action like 'oncall.%') order by action, "targetId", detail`,
  values: [ids.admin],
});
async function forget({ db, ids }: World) {
  await db.query('delete from admin_audit_log where "adminId" = $1', [ids.admin]);
}

/** An album of two slides, whose files need not be there: a removal goes on without them. */
async function album(world: World) {
  const { db } = world;
  await forget(world);
  await db.query('delete from album where id = $1', [id(world, 'album')]);
  await insert(db, 'album', [
    {
      id: id(world, 'album'),
      slug: id(world, 'album').toLowerCase(),
      title: 'A é "q"',
      updatedAt: day(1),
    },
  ]);
  const slide = (name: string, position: number) => ({
    id: id(world, name),
    albumId: id(world, 'album'),
    type: 'image',
    position,
    fullKey: `albums/${id(world, 'album')}/${name}-full.webp`,
    srcKey: `albums/${id(world, 'album')}/${name}-src.webp`,
    thumbKey: `albums/${id(world, 'album')}/${name}-thumb.webp`,
  });
  await insert(db, 'album_slide', [slide('s1', 0), slide('s2', 1)]);
}

async function book(world: World) {
  const { db } = world;
  await forget(world);
  await db.query('delete from library_document where id = $1', [id(world, 'book')]);
  await insert(db, 'library_document', [
    {
      id: id(world, 'book'),
      slug: id(world, 'book').toLowerCase(),
      title: `Gone 🎈 ${'long '.repeat(30)}`,
      pdfKey: `library/${id(world, 'book')}.pdf`,
      coverKey: `library/covers/${id(world, 'book')}.jpg`,
      createdAt: day(2),
    },
  ]);
}

const albumRows = (world: World) => [
  { text: 'select id from album where id = $1', values: [id(world, 'album')] },
  {
    text: 'select id from album_slide where "albumId" = $1 order by id',
    values: [id(world, 'album')],
  },
  audit(world),
];

/** A stale upload that nothing names, one that a build still shows, and a fresh one. */
async function media(world: World) {
  const { db, ids } = world;
  await forget(world);
  const row = (name: string, createdAt: string) => ({
    id: id(world, `m${name}`),
    userId: ids.member,
    key: `rmharks/${id(world, name)}.webp`,
    url: `/api/rmharks/image/${id(world, name)}.webp`,
    contentType: 'image/webp',
    bytes: 1,
    status: 'PENDING',
    createdAt,
  });
  await db.query('delete from "Media" where id like $1', [`${id(world, 'm')}%`]);
  await insert(db, 'Media', [row('stale', day(1)), row('named', day(2)), row('fresh', new Date().toISOString())]);
  await db.query('delete from site_era where id = $1', [id(world, 'era')]);
  await insert(db, 'site_era', [
    {
      id: id(world, 'era'),
      eraDate: day(1),
      title: 'Era',
      body: 'b',
      imageUrl: `/api/rmharks/image/${id(world, 'named')}.webp`,
    },
  ]);
}

const sweepBodies = [{ kind: 'media' }, { kind: 'clips' }, { kind: 'all' }, {}, [], 'x'];
const sweepRows = (world: World) => [
  {
    text: 'select id from "Media" where id like $1 order by id',
    values: [`${id(world, 'm')}%`],
  },
  audit(world),
];

async function story(world: World) {
  const { db, ids } = world;
  const article = (name: string, tags: string[], date: string) => ({
    id: id(world, `a${name}`),
    slug: id(world, `a${name}`).toLowerCase(),
    title: `Article ${name} é`,
    date,
    tags,
    description: 'd',
    content: 'c',
    category: 'news',
    status: 'PUBLISHED',
    sourceTitle: 's',
    sourceUrl: 'https://example.com/a',
    sourcePublisher: 'p',
    updatedAt: day(1),
  });
  const [one, two] = [`${id(world, 't1')}`, `${id(world, 't2')}`];
  await insert(db, 'news_article', [
    article('in', [one, two], '2026-02-01'),
    article('both', [one, two], '2026-02-02'),
    article('one', [two], '2026-02-04'),
    article('none', [], '2026-02-05'),
  ]);
  await insert(db, 'news_story', [
    {
      id: id(world, 'story'),
      slug: id(world, 'story').toLowerCase(),
      title: 'S',
      summary: '',
      createdById: ids.admin,
      updatedAt: day(1),
    },
  ]);
  await insert(db, 'news_story_article', [
    {
      id: id(world, 'link'),
      storyId: id(world, 'story'),
      articleSlug: id(world, 'ain').toLowerCase(),
    },
  ]);
}

const cases: Case[] = [
  {
    endpoint: 'DELETE /api/admin/albums/$id',
    paths: (w) => [`/api/admin/albums/${id(w, 'album')}`, '/api/admin/albums/nothing'],
    before: album,
    rows: albumRows,
  },
  {
    endpoint: 'DELETE /api/admin/albums/$id/slides/$slideId',
    paths: (w) => [
      `/api/admin/albums/${id(w, 'album')}/slides/${id(w, 's1')}`,
      `/api/admin/albums/nothing/slides/${id(w, 's1')}`,
      `/api/admin/albums/${id(w, 'album')}/slides/nothing`,
    ],
    before: album,
    rows: albumRows,
  },
  {
    endpoint: 'DELETE /api/admin/library/$id',
    paths: (w) => [`/api/admin/library/${id(w, 'book')}`, '/api/admin/library/nothing', '/api/admin/library/no_such'],
    before: book,
    rows: (w) => [
      {
        text: 'select id from library_document where id = $1',
        values: [id(w, 'book')],
      },
      audit(w),
    ],
  },
  {
    endpoint: 'GET /api/admin/library/storage-health',
    paths: ['/api/admin/library/storage-health'],
    before: book,
    // Asked eight at a time, so named in whatever order the store answers.
    anyOrder: ['missing'],
  },
  {
    endpoint: 'POST /api/admin/media-sweep/preview',
    paths: ['/api/admin/media-sweep/preview'],
    bodies: sweepBodies,
    before: media,
    rows: sweepRows,
    // How long it took.
    unstable: ['durationMs'],
  },
  {
    endpoint: 'POST /api/admin/media-sweep/run',
    paths: ['/api/admin/media-sweep/run'],
    bodies: sweepBodies,
    before: media,
    rows: sweepRows,
    unstable: ['durationMs'],
  },
  { endpoint: 'GET /api/admin/oncall', paths: ['/api/admin/oncall'] },
  {
    endpoint: 'POST /api/admin/oncall/alarm',
    paths: ['/api/admin/oncall/alarm'],
    bodies: [
      { key: 'A07:rmhbox', action: 'ack' },
      { key: 'A07', action: 'resolve' },
      { key: ':no', action: 'ack' },
      { key: 'A07', action: 'page' },
      { key: 'k'.repeat(81), action: 'ack' },
      {},
    ],
    before: forget,
    rows: (w) => [audit(w)],
  },
  {
    endpoint: 'GET /api/admin/reading/stories/$id/suggest',
    paths: (w) => [`/api/admin/reading/stories/${id(w, 'story')}/suggest`, '/api/admin/reading/stories/none/suggest'],
    before: story,
  },
];

export const adminB: Domain = { name: 'admin-b', cases };
