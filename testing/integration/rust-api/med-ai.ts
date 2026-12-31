/**
 * The Med Schools endpoints that ask a model (`endpoints/med_ai.rs`). No model is asked: the servers are compared
 * without a key, or with the one of the integration job, whose stand-in is not running for these. What the model is
 * shown and what is kept of its answer are in the Rust tests.
 */
import type { Domain, World } from './cases';
import { insert } from './insert';

const BASE = '/api/medschools/me';
const members = (world: World) => Object.values(world.ids);

/** The ledger of the readers: questions of today and of yesterday, and one that is another feature's. */
async function ledger(world: World) {
  const { db, ids } = world;
  await db.query(`delete from ai_usage where "userId" = any($1)`, [members(world)]);
  const row = (userId: string, task: string, promptId: string, ago: number) => ({
    userId,
    task,
    provider: 'none',
    model: 'reservation',
    promptId,
    inTokens: 0,
    outTokens: 0,
    cacheHitTokens: 0,
    costMicros: 0,
    ok: true,
    createdAt: new Date(Date.now() - ago).toISOString().replace('Z', ''),
  });
  const rows = [
    row(ids.member, 'medschools-qa', 'medschools-qa-ask', 0),
    row(ids.member, 'medschools-qa', 'medschools-qa-ask', 0),
    row(ids.member, 'medschools-qa', 'medschools-qa-ask', 90_000_000),
    row(ids.member, 'medschools-qa', 'medschools-qa-lock', 0),
    row(ids.member, 'text-assist', 'medschools-qa-ask', 0),
    row(ids.other, 'medschools-qa', 'medschools-qa-ask', 0),
  ];
  // The id is the sequence's, which `insert` would have to be told.
  await insert(
    db,
    'ai_usage',
    rows.map((each, i) => ({ id: nextId + i, ...each })),
  );
}
// Ids far from the sequence's, new ones each time.
let nextId = 9_000_000_000;

export const medAi: Domain = {
  name: 'med-ai',
  cases: [
    {
      endpoint: 'GET /api/medschools/me/ask',
      fresh: true,
      before: async (world) => {
        nextId += 10;
        await ledger(world);
      },
      paths: [`${BASE}/ask`, `${BASE}/ask?x=1`],
    },
    {
      endpoint: 'POST /api/medschools/me/interview/followups',
      before: async (world) => {
        await world.db.query(`delete from ai_usage where "userId" = any($1)`, [members(world)]);
      },
      rows: (world) => [
        {
          text: `select "userId", task, model, "promptId", ok, "costMicros" from ai_usage
            where "userId" = any($1) order by "userId", "promptId", ok`,
          values: [members(world)],
        },
      ],
      paths: [`${BASE}/interview/followups`],
      bodies: [
        { question: 'Why medicine?' },
        { question: '  Why this school?  ', notes: ' I care. ', think: true },
        { question: 'Why this school?', slug: 'no-such-school' },
        {},
        { question: 'ab' },
        { question: '   ab   ' },
        { question: 'x'.repeat(501) },
        { question: 'a\u0007bc' },
        { question: 'Why medicine?', notes: 'x'.repeat(2001) },
        { question: 'Why medicine?', notes: 'a\u0000b' },
        { question: 'Why medicine?', notes: null },
        { question: 'Why medicine?', slug: 'No Such' },
        { question: 'Why medicine?', think: 'yes' },
        [],
        'not json',
      ],
    },
  ],
};
