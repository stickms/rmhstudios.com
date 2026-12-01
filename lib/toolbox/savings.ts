/**
 * Compound growth with monthly contributions, paid at the end of each month.
 *
 * The compounding frequency only changes the effective monthly rate, so the same monthly loop
 * serves yearly, quarterly, monthly and daily compounding: `(1 + r/n)^(n/12) - 1` is the
 * monthly rate that grows a balance exactly as that schedule would over a year.
 */

export type Compounding = 'yearly' | 'quarterly' | 'monthly' | 'daily';

export const COMPOUNDING_PER_YEAR: Record<Compounding, number> = {
  yearly: 1,
  quarterly: 4,
  monthly: 12,
  daily: 365,
};

export interface SavingsInput {
  initial: number;
  monthly: number;
  annualRatePercent: number;
  years: number;
  compounding: Compounding;
  /** Yearly inflation, to show what the balance is worth in today's money. */
  inflationPercent?: number;
}

export interface SavingsYear {
  year: number;
  contributions: number;
  interest: number;
  balance: number;
  /** The balance in today's money. */
  realBalance: number;
}

export const MAX_SAVINGS_YEARS = 80;

export const monthlyRate = (annualRatePercent: number, compounding: Compounding): number => {
  const n = COMPOUNDING_PER_YEAR[compounding];
  return Math.pow(1 + annualRatePercent / 100 / n, n / 12) - 1;
};

export function projectSavings(input: SavingsInput): SavingsYear[] {
  const { initial, monthly, annualRatePercent, years, compounding, inflationPercent = 0 } = input;
  const r = monthlyRate(annualRatePercent, compounding);
  const rows: SavingsYear[] = [];
  let balance = initial;
  let contributed = initial;
  for (let year = 1; year <= years; year++) {
    for (let m = 0; m < 12; m++) {
      balance = balance * (1 + r) + monthly;
      contributed += monthly;
    }
    rows.push({
      year,
      contributions: contributed,
      interest: balance - contributed,
      balance,
      realBalance: balance / Math.pow(1 + inflationPercent / 100, year),
    });
  }
  return rows;
}

/** The monthly contribution that reaches `target` after `years`. Negative means the start already covers it. */
export function requiredContribution(target: number, input: Omit<SavingsInput, 'monthly'>): number {
  const months = input.years * 12;
  const r = monthlyRate(input.annualRatePercent, input.compounding);
  if (months <= 0) return Number.NaN;
  if (r === 0) return (target - input.initial) / months;
  const growth = Math.pow(1 + r, months);
  return ((target - input.initial * growth) * r) / (growth - 1);
}
