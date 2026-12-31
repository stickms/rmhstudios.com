/**
 * `medschools.rmh-publish` in `rmh-jobs` beside Node's (see `jobs-harness.ts`). The worker's module starts the worker,
 * so the handler here is the run it calls, with what `server/medschools-worker/index.ts` gives it.
 */
import { ago, jobsDatabase, type Register } from './jobs-harness';

const { compare } = jobsDatabase('medschools');

const school = (id: string) =>
  `insert into med_school (id, slug, name, "shortName", degree, city, state, active, "updatedAt")
   values ('${id}', '${id}', '${id}', '${id}', 'MD', 'Town', 'NY', true, '${ago(9)}')`;

/** `count`, `publishedCount`: changed, unchanged, never published, emptied; and another source's, left alone. */
const counts = () =>
  (
    [
      ['RMH', 5, 4],
      ['RMH', 3, 3],
      ['RMH', 2, 'null'],
      ['RMH', 0, 1],
      ['CYCLETRACK', 0, 'null'],
      ['CYCLETRACK', 7, 'null'],
    ] as const
  ).map(
    ([source, count, published], i) =>
      `insert into med_cycle_count (id, "schoolId", program, "cycleYear", date, "eventType", source, count,
         contributors, "publishedCount", "publishedContributors")
       values ('c${i}', 's${i % 2}', 'REG', 2026, '2026-10-0${i + 1}', 'INTERVIEW', '${source}', ${count},
         ${count}, ${published}, ${published})`,
  );

const earlier = (id: string, trigger: string, status: string, outcome: string, hours: number) =>
  `insert into med_source_run (id, source, job, trigger, status, "startedAt", stats)
   values ('${id}', 'RMH', 'rmh-publish', '${trigger}', '${status}', '${ago(0, hours * 3_600_000)}',
     '{"outcome":"${outcome}"}')`;

const register = async (): Promise<Register[]> => {
  const { openDatabase } = await import('@/lib/db/open.server');
  const db = openDatabase(process.env.DATABASE_URL!, { max: 2 });
  const { runRmhPublish } = await import('@/features/medschools/scrape/run-rmh-publish');
  const log = { info: () => {}, warn: () => {}, error: () => {} };
  return [
    async (boss: never) => {
      const work = (boss as { work: (name: string, handler: unknown) => Promise<void> }).work;
      await work('medschools.rmh-publish', async (jobs: { data?: { manual?: boolean } }[]) => {
        await runRmhPublish(
          { db: db as never, sqlDb: db, log },
          { trigger: jobs[0]?.data?.manual === true ? 'MANUAL' : 'CRON' },
        );
      });
    },
  ];
};

const tables = ['med_school', 'med_cycle_count', 'med_source_run'];
// A new run's id is each side's own.
const clocked = { med_source_run: ['id'] };
const base = () => [school('s0'), school('s1'), ...counts()];

// Nothing recent: a stale run, one by hand, a skipped one and an old one do not hold it back.
compare({
  tables,
  clocked,
  register,
  seed: () => [
    ...base(),
    earlier('stale', 'CRON', 'RUNNING', 'ran', 30),
    earlier('hand', 'MANUAL', 'OK', 'ran', 1),
    earlier('skip', 'CRON', 'OK', 'skipped-min-interval', 2),
    earlier('old', 'CRON', 'OK', 'ran', 21),
  ],
  jobs: [{ name: 'medschools.rmh-publish' }],
});

// A run inside the interval: skipped, unless asked for by hand.
compare({
  tables,
  clocked,
  register,
  seed: () => [...base(), earlier('done', 'CRON', 'OK', 'ran', 19)],
  jobs: [{ name: 'medschools.rmh-publish' }, { name: 'medschools.rmh-publish', data: { manual: true } }],
});
