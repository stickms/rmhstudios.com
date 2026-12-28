import type { BattlePassPayload } from '@/lib/battlepass/battlepass.contract';

export type Track = 'free' | 'paid';

/** Every reward that has been reached and not taken, in the order the strip runs. */
export function claimable(pass: BattlePassPayload): Array<{ tier: number; track: Track }> {
  return pass.tiers
    .filter((t) => t.tier <= pass.currentTier)
    .flatMap((t) => [
      ...(t.free && !pass.claimedFree.includes(t.tier) ? [{ tier: t.tier, track: 'free' as const }] : []),
      ...(t.premium && pass.premium && !pass.claimedPaid.includes(t.tier) ? [{ tier: t.tier, track: 'paid' as const }] : []),
    ]);
}

/** The pass once a reward is punched. */
export function punched(pass: BattlePassPayload, tier: number, track: Track): BattlePassPayload {
  const list = track === 'free' ? 'claimedFree' : 'claimedPaid';
  return pass[list].includes(tier) ? pass : { ...pass, [list]: [...pass[list], tier] };
}

/** How far along the strip the season's XP reaches, in tickets: 3.5 is half way through the fourth. */
export function alongStrip(pass: Pick<BattlePassPayload, 'tiers' | 'seasonXp' | 'currentTier'>): number {
  const next = pass.tiers[pass.currentTier];
  if (!next) return pass.tiers.length;
  const base = pass.tiers[pass.currentTier - 1]?.xpRequired ?? 0;
  return pass.currentTier + Math.min(1, (pass.seasonXp - base) / (next.xpRequired - base));
}

/** Whole days left, today included, and the XP a day that would reach the last ticket. */
export function pace(pass: Pick<BattlePassPayload, 'tiers' | 'seasonXp' | 'season'>, now: number): { days: number; daily: number } {
  const days = Math.max(1, Math.ceil((Date.parse(pass.season.endsAt) - now) / 86_400_000));
  const left = Math.max(0, (pass.tiers.at(-1)?.xpRequired ?? 0) - pass.seasonXp);
  return { days, daily: Math.ceil(left / days) };
}
