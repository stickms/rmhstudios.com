/**
 * The desk's mail composer, release note drafts, studio challenges, publishing, "view as" and the made pages' pictures.
 * No model and no mail service is set here, so the AI routes answer that they are not configured, and a test mail is
 * logged.
 */
import type { Case, Domain, World } from './cases';
import { insert } from './insert';

const id = ({ ids }: World, name: string) => `${ids.member.replace(/[^A-Za-z0-9]/g, '')}dk${name}`.slice(-38);
const day = (n: number) => new Date(Date.UTC(2026, 0, n)).toISOString();

const design = {
  theme: 'dark',
  accent: 'purple',
  logo: true,
  eyebrow: 'News é',
  preheader: '"quoted" <tag> {{name}}',
  extra: 'dropped',
  blocks: [
    { type: 'divider' },
    { type: 'heading', text: 'Hello {{ name }} & all' },
    {
      type: 'text',
      text: 'One\ntwo https://rmhstudios.com/a).\r\n\r\n\r\nThree 😀',
    },
    { type: 'button', label: 'Open', url: '/games' },
    { type: 'button', label: 'Said', url: 'https://example.com/x' },
    { type: 'button', label: 'Not said', url: 'https://evil.example/x' },
    { type: 'callout', title: 'T', text: 'c' },
    { type: 'list', items: ['a', 'b http://x.y/z,'] },
    { type: 'image', image: 0 },
    { type: 'image', image: 3 },
    { type: 'divider' },
  ],
};
const draft = {
  subject: 'Hi {{name}} <b>',
  body: "See https://example.com/x, now.\n\nIt's {{name}}.\r\nBye",
  category: 'announcements',
};
const picture = '/api/feed/image/u1-2-3.webp';
const drafts = [
  draft,
  { ...draft, category: 'product', imageUrls: [picture], design },
  { ...draft, category: 'service', design: null },
  { ...draft, imageUrls: ['https://evil.example/a.png'] },
  { ...draft, design: { ...design, blocks: [] } },
  { ...draft, category: 'digest' },
  { ...draft, subject: '  ' },
  {},
];

const audiences = [
  { mode: 'all' },
  { mode: 'filter', filters: {} },
  {
    mode: 'filter',
    filters: {
      search: 'a_%',
      emailDomain: ' Example.TEST ',
      includeBanned: true,
    },
  },
  {
    mode: 'filter',
    filters: {
      joinedAfter: '2026-01-01',
      joinedBefore: '2026-01-02',
      minFollowers: 0,
      minPosts: 1,
    },
  },
  {
    mode: 'filter',
    filters: {
      activeWithinDays: 30,
      emailVerified: false,
      role: 'non-admins',
      verifiedBadge: 'no',
    },
  },
  {
    mode: 'filter',
    filters: {
      inactiveForDays: 30,
      emailVerified: true,
      membership: 'members',
    },
  },
  { mode: 'filter', filters: { membership: 'non-members', role: 'admins' } },
  { mode: 'filter', filters: { unknown: 1 } },
  { mode: 'filter', filters: { joinedAfter: '2026-02-30' } },
  { mode: 'manual', userIds: ['nobody-at-all'] },
  { mode: 'manual', userIds: [] },
];

const made = async ({ db, ids }: World) => {
  await db.query("delete from vibe_page where id like '%dk%'");
  await db.query('delete from admin_audit_log where "adminId" = $1 and action = \'vibe.backfill-thumbs\'', [ids.admin]);
};

async function pages(world: World) {
  await made(world);
  await insert(
    world.db,
    'vibe_page',
    ['ready', 'failed', 'generating'].map((status) => ({
      id: id(world, status),
      slug: id(world, status),
      prompt: 'p',
      html: '',
      status,
      thumbnailStale: false,
      conversationHistory: [],
      updatedAt: day(1),
    })),
  );
}

const viewed = async ({ db, ids }: World) => {
  await db.query('delete from admin_audit_log where "adminId" = $1 and action = \'user.view_as\'', [ids.admin]);
};

const VIEW = '/api/admin/view-as';
const challenge = {
  title: 'T',
  sampleKey: 'studio-challenge/not-there.mp3',
  sampleName: 'n',
  startsAt: '2027-01-01T00:00:00Z',
  endsAt: '2027-01-02T00:00:00.5Z',
  votingEndsAt: '2027-01-03T00:00:00Z',
};

const cases: Case[] = [
  {
    endpoint: 'POST /api/admin/email/preview',
    paths: ['/api/admin/email/preview'],
    bodies: [
      ...audiences.map((audience) => ({ audience, category: 'announcements' })),
      { audience: { mode: 'all' }, ...draft, category: 'product', design },
      {
        audience: { mode: 'all' },
        category: 'service',
        subject: 's',
        body: 'b',
        ignoreFrequencyCap: true,
      },
      {},
    ],
  },
  {
    endpoint: 'POST /api/admin/email/render',
    paths: ['/api/admin/email/render'],
    bodies: drafts,
  },
  {
    endpoint: 'POST /api/admin/email/test',
    paths: ['/api/admin/email/test'],
    bodies: drafts,
  },
  {
    endpoint: 'POST /api/admin/email/ai/rewrite',
    paths: ['/api/admin/email/ai/rewrite'],
    bodies: [{ text: ' a ', action: 'fix', subject: 's' }, { text: '', action: 'fix' }, { text: 'a', action: 'x' }, {}],
  },
  {
    endpoint: 'POST /api/admin/release-notes/draft',
    paths: ['/api/admin/release-notes/draft'],
    bodies: [{ prs: 'a pull request that did something' }, { prs: 'short' }, {}],
  },
  {
    endpoint: 'POST /api/admin/studio-challenges',
    paths: ['/api/admin/studio-challenges'],
    bodies: [
      challenge,
      { ...challenge, sampleKey: 'elsewhere/a.mp3' },
      { ...challenge, startsAt: '2027-01-01T00:00Z' },
      { ...challenge, startsAt: '2027-02-30T00:00:00Z' },
      { ...challenge, endsAt: challenge.startsAt },
      { ...challenge, votingEndsAt: challenge.endsAt },
      { ...challenge, brief: null },
      {},
    ],
    rows: () => [
      {
        text: 'select title, "sampleKey" from studio_challenge order by "createdAt", id',
      },
    ],
  },
  { endpoint: 'GET /api/admin/publishing', paths: ['/api/admin/publishing'] },
  {
    endpoint: `GET ${VIEW}`,
    paths: ({ ids }) => [
      `${VIEW}?user=${ids.member}`,
      `${VIEW}?user=${ids.other}`,
      `${VIEW}?user=nobody-at-all`,
      `${VIEW}?user=%20@%20`,
      `${VIEW}?user=`,
      VIEW,
    ],
    before: viewed,
    fresh: true,
    rows: ({ ids }) => [
      {
        text: `select action, "targetType", "targetId", detail from admin_audit_log
          where "adminId" = $1 and action = 'user.view_as'`,
        values: [ids.admin],
      },
    ],
  },
  {
    endpoint: 'POST /api/admin/vibe/backfill-thumbs',
    paths: ['/api/admin/vibe/backfill-thumbs'],
    before: pages,
    rows: ({ ids }) => [
      {
        text: 'select id, status, "thumbnailStale" from vibe_page where id like \'%dk%\' order by id',
      },
      {
        text: `select action, "targetType", "targetId" from admin_audit_log
          where "adminId" = $1 and action = 'vibe.backfill-thumbs'`,
        values: [ids.admin],
      },
    ],
  },
];

export const adminBDesk: Domain = { name: 'admin-b-desk', cases };
