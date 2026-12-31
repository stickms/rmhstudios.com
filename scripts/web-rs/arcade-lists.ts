/** What the API in Rust (web-rs/crates/api/src/arcade_lists.rs) takes from the arcade's and the pass's catalogues. */
import { scoreCeiling } from '@features/laundry-sort/engine/constants';
import { buildSeason, MAX_XP_SCALE, MIN_XP_SCALE, seasonNumberAt } from '@/lib/battlepass/season';
import { SEEDED_GAME_IDS, SEEDED_GAMES } from '@/lib/arcade/seeded';
import { games } from '@/lib/catalog';
import { HONOURED_SETTINGS } from '@/lib/game/assist';
import { POOL } from '@/lib/quests/arcade';

/**
 * The battle pass: what each tier of a season costs before it is scaled, and the rewards, from the first season to four
 * years past this build's. Only the scale is measured while the site runs.
 */
const battlePass = () => {
  const seasons = Array.from({ length: seasonNumberAt(Date.now()) + 26 }, (_, i) =>
    buildSeason(i + 1, 1),
  );
  const { tiers } = seasons[0]!;
  return {
    minScale: MIN_XP_SCALE,
    maxScale: MAX_XP_SCALE,
    costs: tiers.map((tier, i) => tier.xpRequired - (tiers[i - 1]?.xpRequired ?? 0)),
    seasons: seasons.map(({ id, number, name, startsAt, endsAt, premiumPrice, tiers }) => ({
      id,
      number,
      name,
      startsAt,
      endsAt,
      premiumPrice,
      rewards: tiers.map(({ free, premium }) => ({ free, premium })),
    })),
  };
};

export const arcadeLists = () => ({
  battlePass: battlePass(),
  challenges: POOL,
  // In the order the daily mutator takes its turns.
  seeded: SEEDED_GAME_IDS.map((id) => {
    const { maxScore, minDurationMs, modifiers } = SEEDED_GAMES[id];
    return { id, maxScore, minDurationMs, modifiers };
  }),
  // The most one sorted garment of Laundry Sort can be worth.
  laundryCeiling: scoreCeiling(1),
  honouredAssists: HONOURED_SETTINGS,
  // Each game's page, in the order of the catalog.
  paths: games.map(({ id, href }) => ({ id, href })),
});
