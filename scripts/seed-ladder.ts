import '@/server/shared/load-env';
import { db } from '@/lib/db.server';
import { seedLadder, type SeedDb } from '@/lib/rmhladder/seed/run-seed';

async function main() {
  const { companies, sources, rules } = await seedLadder(db as unknown as SeedDb);
  // eslint-disable-next-line no-console -- CLI seed script summary
  console.log(`Seeded ${companies} companies, ${sources} sources, ${rules} relevance rules.`);
}

main()
  .catch((e) => {
    console.error(e);
    process.exitCode = 1;
  })
  .finally(() => db.$disconnect());
