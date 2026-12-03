/**
 * The 23 listed instruments and the RMH20 index (spec "Instruments"), the watchlist's grouping, and the
 * stock session clock (weekdays 09:30-16:00 America/New_York, no holidays in v1; crypto 24/7).
 */
import type { InstrumentKind } from './types';

export interface InstrumentInfo {
  symbol: string;
  name: string;
  kind: InstrumentKind;
  sector: string;
}

export const INSTRUMENTS: readonly InstrumentInfo[] = [
  { symbol: 'PEAR', name: 'Pear Computer', kind: 'stock', sector: 'tech' },
  { symbol: 'MHRD', name: 'Macrohard', kind: 'stock', sector: 'tech' },
  { symbol: 'ABIT', name: 'Alphabit', kind: 'stock', sector: 'tech' },
  { symbol: 'AMZM', name: 'Amazoom', kind: 'stock', sector: 'tech' },
  { symbol: 'NVY', name: 'Envydia', kind: 'stock', sector: 'tech' },
  { symbol: 'BETA', name: 'Beta Platforms', kind: 'stock', sector: 'tech' },
  { symbol: 'GSAX', name: 'Goldman Sax', kind: 'stock', sector: 'banks' },
  { symbol: 'WCGO', name: 'Wells Cargo', kind: 'stock', sector: 'banks' },
  { symbol: 'MSBY', name: 'Morgan Standby', kind: 'stock', sector: 'banks' },
  { symbol: 'BOAM', name: 'Bank of Amerigo', kind: 'stock', sector: 'banks' },
  { symbol: 'PFZL', name: 'Pfizzle', kind: 'stock', sector: 'pharma' },
  { symbol: 'MDRN', name: 'Moderno', kind: 'stock', sector: 'pharma' },
  { symbol: 'JNJS', name: 'Johnson & Johnston', kind: 'stock', sector: 'pharma' },
  { symbol: 'XMB', name: 'ExxonMoBillion', kind: 'stock', sector: 'energy' },
  { symbol: 'SHLF', name: 'Shellfish Oil', kind: 'stock', sector: 'energy' },
  { symbol: 'KOKA', name: 'Koka-Kola', kind: 'stock', sector: 'consumer' },
  { symbol: 'WALL', name: 'Wallmart', kind: 'stock', sector: 'consumer' },
  { symbol: 'MCDG', name: "McDougal's", kind: 'stock', sector: 'consumer' },
  { symbol: 'TSLO', name: 'Teslo', kind: 'stock', sector: 'auto' },
  { symbol: 'CHIL', name: 'Netchill', kind: 'stock', sector: 'media' },
  { symbol: 'RMHC', name: 'RMHCoin', kind: 'crypto', sector: 'crypto' },
  { symbol: 'RMEME', name: 'RMEMEcoin', kind: 'crypto', sector: 'crypto' },
  { symbol: 'HODL', name: 'RMHODL', kind: 'crypto', sector: 'crypto' },
];

/** The computed, non-tradable index: equal-weighted across the 20 stocks, base 1000 at season start. */
export const INDEX_SYMBOL = 'RMH20';

/** Watchlist order of the groups. */
export const SECTORS = ['tech', 'banks', 'pharma', 'energy', 'consumer', 'auto', 'media', 'crypto'] as const;

const NY = new Intl.DateTimeFormat('en-US', {
  timeZone: 'America/New_York',
  weekday: 'short',
  hour: '2-digit',
  minute: '2-digit',
  second: '2-digit',
  hourCycle: 'h23',
});
const DAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];
const OPEN_S = (9 * 60 + 30) * 60;
const CLOSE_S = 16 * 3600;
const DAY_S = 86_400;

/**
 * Whether the stock session is open at `now` and when it next changes (epoch ms).
 * shortcut: counts wall-clock seconds in New York, so a countdown that spans a DST switch is an hour off;
 * rmx-server owns the real `nextChange`.
 */
export function stockSession(now: number): { open: boolean; nextChange: number } {
  const parts = Object.fromEntries(NY.formatToParts(new Date(now)).map((p) => [p.type, p.value]));
  const dow = DAYS.indexOf(parts.weekday);
  const sec = Number(parts.hour) * 3600 + Number(parts.minute) * 60 + Number(parts.second);
  const msInto = now % 1000;
  const weekday = dow >= 1 && dow <= 5;
  if (weekday && sec >= OPEN_S && sec < CLOSE_S) {
    return { open: true, nextChange: now - msInto + (CLOSE_S - sec) * 1000 };
  }
  // seconds until the next 09:30 on a weekday
  let days = weekday && sec < OPEN_S ? 0 : 1;
  while (((dow + days) % 7 === 0 || (dow + days) % 7 === 6) && days < 7) days++;
  const wait = days * DAY_S + OPEN_S - sec;
  return { open: false, nextChange: now - msInto + wait * 1000 };
}
