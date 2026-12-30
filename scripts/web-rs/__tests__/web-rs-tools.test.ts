/**
 * What the Toolbox's TypeScript answers, written down for the Rust that draws the tools now
 * (`web-rs/crates/ui/src/calc/toolbox/`): this holds the file to the TypeScript, and `tests.rs` holds the Rust to the
 * file. `WRITE_CASES=1 pnpm test scripts/web-rs/__tests__/web-rs-tools.test.ts` writes it again.
 */
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ageOn, nextBirthday } from '@/lib/toolbox/age';
import { bitLength, formatInBase, groupDigits, parseInBase, widthView, WIDTHS } from '@/lib/toolbox/base';
import { decide, flipCoins, randomNumbers, tally } from '@/lib/toolbox/coin';
import { mulberry32 } from '@/lib/core/rng';
import { formatClock, formatStopwatch, remaining } from '@/lib/toolbox/countdown';
import {
  addBusinessDays,
  addToDate,
  differenceBetween,
  formatPlainDate,
  parsePlainDate,
} from '@/lib/toolbox/date-calc';
import { average, formatDice, parseDice, range, roll } from '@/lib/toolbox/dice';
import { salePrice, validateSale } from '@/lib/toolbox/discount';
import { atbash, caesar, fromMorse, toMorse, toNato, vigenere } from '@/lib/toolbox/ciphers';
import {
  hslString,
  oklchString,
  parseAnyColor,
  rgbString,
  harmony,
  HARMONIES,
  shades,
} from '@/lib/toolbox/color-tools';
import { contrastRatio, formatRatio, parseColor, suggestForeground, toHex } from '@/lib/toolbox/contrast';
import { borderRadius, boxShadow, flexCss, fluidClamp, gradient, type FlexOptions } from '@/lib/toolbox/css-gen';
import { diffLines, splitLines, summarise, unifiedDiff } from '@/lib/toolbox/diff';
import { bmi, bmiCategory, bmr, healthyRangeKg } from '@/lib/toolbox/health';
import { affordability, rentVsBuy } from '@/lib/toolbox/home';
import { aspectRatio, mmToPixels } from '@/lib/toolbox/paper';
import { formatQuantity, parseQuantity } from '@/lib/toolbox/recipe';
import { base32Decode, base32Encode } from '@/lib/toolbox/totp';
import { typingResult } from '@/lib/toolbox/typing';
import { formatIsoDuration, fromSeconds, parseIsoDuration, totalSeconds } from '@/lib/toolbox/duration';
import { decode, detectEncoding, encode, ENCODINGS } from '@/lib/toolbox/encode';
import { escapeText, ESCAPE_KINDS, unescapeText } from '@/lib/toolbox/escape';
import { HTTP_STATUS } from '@/lib/toolbox/http-status';
import { inspectId, nanoid, NANOID_ALPHABET, ulid, uuidV4, uuidV7 } from '@/lib/toolbox/ids';
import { amortize, validateLoan, yearlyTotals } from '@/lib/toolbox/loan';
import { fakeRecords, FAKE_FIELDS, lorem, type LoremUnit } from '@/lib/toolbox/lorem';
import {
  addPercent,
  beforePercentAdded,
  percentChange,
  percentOf,
  takePercent,
  whatPercent,
} from '@/lib/toolbox/percent';
import { drawWinners, splitBySize, splitTeams } from '@/lib/toolbox/picker';
import { nextState, START_STATE } from '@/lib/toolbox/pomodoro';
import { seededWords } from '@/lib/toolbox/random';
import { countText, easeBand, readability } from '@/lib/toolbox/readability';
import { monthlyRate, projectSavings, requiredContribution, COMPOUNDING_PER_YEAR } from '@/lib/toolbox/savings';
import {
  BUMP_KINDS,
  bumpVersion,
  compareVersions,
  maxSatisfying,
  parseVersion,
  satisfiesRange,
} from '@/lib/toolbox/semver-tool';
import { splitBill } from '@/lib/toolbox/split-bill';
import { formatHours, timecard } from '@/lib/toolbox/timecard';
import { dayOfYear, guessUnit, isoWeek, relativeParts } from '@/lib/toolbox/timestamp';
import { tripCost } from '@/lib/toolbox/trip';
import { convertUnit, UNIT_CATEGORIES, UNITS } from '@/lib/toolbox/units';

const FILE = join(import.meta.dirname, '../../../web-rs/crates/ui/src/calc/toolbox/cases.json');

/** Bytes in a row from a seed, the same in Rust. */
const bytes = (seed: number) => {
  const words = seededWords(seed);
  return (n: number) => Uint8Array.from({ length: n }, () => words() & 0xff);
};

function cases(): Record<string, unknown[]> {
  const out: Record<string, unknown[]> = {};
  const add = <A extends unknown[]>(name: string, f: (...args: A) => unknown, inputs: A[]) => {
    out[name] = inputs.map((args) => [...args, f(...args) ?? null]);
  };

  const pairs: [number, number][] = [
    [15, 240],
    [30, 120],
    [80, 100],
    [200, 10],
    [200, -10],
    [110, 10],
    [0, 0],
    [5, 0],
    [0, 5],
    [-40, 30],
    [0.1, 0.2],
    [100, -100],
    [1e9, 7],
  ];
  add(
    'percent',
    (a: number, b: number) => [
      percentOf(a, b),
      whatPercent(a, b),
      percentChange(a, b),
      b >= 0 ? addPercent(a, b) : takePercent(a, -b),
      beforePercentAdded(a, b),
    ],
    pairs,
  );
  add(
    'sale',
    (original: number, discountPercent: number, extraPercent: number, taxPercent: number) => {
      const input = { original, discountPercent, extraPercent, taxPercent };
      const status = validateSale(input);
      return status === 'ok' ? Object.values(salePrice(input)) : status;
    },
    [
      [100, 25, 0, 0],
      [19.99, 33, 10, 8.25],
      [0, 50, 0, 0],
      [-1, 25, 0, 0],
      [100, 101, 0, 0],
      [100, 10, -1, 0],
      [100, 10, 0, 200],
      [59.5, 100, 0, 7],
    ],
  );
  add(
    'savings',
    (
      initial: number,
      monthly: number,
      rate: number,
      years: number,
      compounding: keyof typeof COMPOUNDING_PER_YEAR,
      inflationPercent: number,
    ) => {
      const base = { initial, annualRatePercent: rate, years, compounding, inflationPercent };
      return [
        monthlyRate(rate, compounding),
        projectSavings({ ...base, monthly }).map(Object.values),
        requiredContribution(250000, base),
      ];
    },
    [
      [5000, 300, 6, 3, 'monthly', 0],
      [0, 100, 0, 2, 'yearly', 2],
      [1000, 0, 7.5, 4, 'daily', 3],
      [300000, 50, 4, 2, 'quarterly', 0],
    ],
  );
  add(
    'loan',
    (principal: number, annualRatePercent: number, months: number, extraMonthly: number) => {
      const input = { principal, annualRatePercent, months, extraMonthly };
      const status = validateLoan(input);
      if (status !== 'ok') return status;
      const r = amortize(input);
      return [
        r.monthlyPayment,
        r.totalPaid,
        r.totalInterest,
        r.payoffMonths,
        r.schedule.filter((x) => x.period % 7 === 1 || x.period === r.payoffMonths).map(Object.values),
        yearlyTotals(r.schedule).map(Object.values),
      ];
    },
    [
      [250000, 6.5, 36, 0],
      [10000, 0, 12, 0],
      [5000, 12, 24, 100],
      [1234.56, 3.3, 7, 0],
      [0, 5, 12, 0],
      [100, 101, 12, 0],
      [100, 5, 0, 0],
      [100, 5, 1.5, 0],
      [100, 5, 12, -1],
    ],
  );
  add(
    'split',
    (
      subtotal: number,
      taxPercent: number,
      tipPercent: number,
      tipOn: 'pre-tax' | 'post-tax',
      weights: number[],
      roundUpTo: 0 | 5 | 50 | 100,
    ) => {
      const r = splitBill({
        subtotal,
        taxPercent,
        tipPercent,
        tipOn,
        roundUpTo,
        people: weights.map((weight) => ({ name: '', weight })),
      });
      return [r.tax, r.tip, r.total, r.shares.map((s) => s.amount), r.surplus];
    },
    [
      [84.5, 8, 18, 'pre-tax', [1, 1], 0],
      [100, 7.25, 20, 'post-tax', [1, 2, 1], 50],
      [0.05, 0, 0, 'pre-tax', [1, 1, 1], 0],
      [33.33, 10, 15, 'pre-tax', [1, 1, 1], 100],
      [10, 0, 0, 'pre-tax', [0, 0], 0],
      [99.99, 5, 12.5, 'post-tax', [0.5, 3, 1, 1, 1, 1, 1], 5],
    ],
  );
  add(
    'trip',
    (
      distance: number,
      distanceUnit: 'mi' | 'km',
      economy: number,
      economyUnit: 'mpg' | 'l100' | 'kml',
      fuelPrice: number,
      roundTrip: boolean,
      people: number,
    ) => Object.values(tripCost({ distance, distanceUnit, economy, economyUnit, fuelPrice, roundTrip, people })),
    [
      [300, 'mi', 28, 'mpg', 3.8, false, 1],
      [500, 'km', 6.5, 'l100', 1.7, true, 3],
      [100, 'mi', 15, 'kml', 1.5, false, 2.4],
      [0, 'km', 30, 'mpg', 4, false, 1],
    ],
  );

  add(
    'dates',
    (a: string, b: string, inclusive: boolean) => {
      const x = parsePlainDate(a);
      const y = parsePlainDate(b);
      return x && y ? differenceBetween(x, y, inclusive) : null;
    },
    [
      ['2026-01-01', '2026-12-31', false],
      ['2026-12-31', '2026-01-01', true],
      ['2024-01-31', '2024-03-01', false],
      ['2023-01-31', '2023-03-01', true],
      ['1999-02-28', '2000-02-29', false],
      ['2026-03-07', '2026-03-09', false],
      ['1960-01-01', '2026-12-29', false],
      ['2026-02-30', '2026-03-01', false],
      ['2026-13-01', '2026-03-01', false],
      ['26-1-1', '2026-03-01', false],
    ],
  );
  add(
    'added',
    (a: string, years: number, months: number, weeks: number, days: number, business: number) => {
      const d = parsePlainDate(a)!;
      return [
        formatPlainDate(addToDate(d, { years, months, weeks, days })),
        formatPlainDate(addBusinessDays(d, business)),
      ];
    },
    [
      ['2026-01-31', 0, 1, 0, 0, 10],
      ['2024-02-29', 1, 0, 0, 0, -10],
      ['2026-12-29', -2, -14, 3, 400, 0],
      ['2026-03-06', 0, 0, 0, -30, 1],
      ['1970-01-03', 0, 0, -2, 0, -261],
    ],
  );
  add(
    'age',
    (a: string, b: string) => {
      const birth = parsePlainDate(a)!;
      const on = parsePlainDate(b)!;
      const age = ageOn(birth, on);
      if (!age) return null;
      const next = nextBirthday(birth, on);
      return [Object.values(age), formatPlainDate(next.date), next.inDays, next.turning];
    },
    [
      ['1990-06-15', '2026-12-29'],
      ['2000-02-29', '2026-02-28'],
      ['2000-02-29', '2028-02-29'],
      ['2026-12-29', '2026-12-29'],
      ['2027-01-01', '2026-12-29'],
      ['1900-01-31', '2026-03-01'],
    ],
  );

  const durations = [
    'PT1H30M',
    'P1DT2H30M',
    'PT45S',
    'P2W',
    'P1Y2M3W4DT5H6M7S',
    'PT1.5H',
    'PT0,25S',
    'p1d',
    ' P3D ',
    'P',
    'PT',
    'P1H',
    'P1DT',
    'PT1M1H',
    '1H',
    'P1.D',
    'PT90000S',
    'P0D',
  ];
  add(
    'iso',
    (s: string) => {
      const p = parseIsoDuration(s);
      return p ? [Object.values(p), totalSeconds(p), formatIsoDuration(p)] : null;
    },
    durations.map((s) => [s] as [string]),
  );
  add('seconds', (n: number) => [Object.values(fromSeconds(n)), formatIsoDuration(fromSeconds(n))], [
    [0],
    [1],
    [59.9996],
    [3661.5],
    [90061],
    [1234567.891],
  ]);

  add(
    'timecard',
    (
      shifts: [string, string, number][],
      hourlyRate: number,
      overtimeAfterHours: number,
      overtimeMultiplier: number,
    ) => {
      const card = timecard(
        shifts.map(([start, end, breakMinutes]) => ({ start, end, breakMinutes })),
        { hourlyRate, overtimeAfterHours, overtimeMultiplier },
      );
      return [
        card.perShift,
        card.totalMinutes,
        card.regularMinutes,
        card.overtimeMinutes,
        card.pay,
        formatHours(card.totalMinutes),
      ];
    },
    [
      [
        [
          ['09:00', '17:00', 30],
          ['22:00', '06:00', 45],
          ['9:05', '9:05', 0],
        ],
        20,
        40,
        1.5,
      ],
      [
        [
          ['00:00', '23:59', 0],
          ['08:00', '20:00', 60],
          ['10:00', '', 30],
          ['24:00', '10:00', 0],
        ],
        17.25,
        8,
        2,
      ],
      [
        [
          ['09:00', '10:00', 90],
          ['09:00', '17:30', -5],
        ],
        10,
        0,
        1.5,
      ],
    ],
  );

  add('unit', (s: string) => guessUnit(s), [
    ['1'],
    ['1700000000'],
    ['-1700000000000'],
    ['1700000000000000'],
    ['1700000000000000000'],
    ['17000000000.5'],
  ]);
  add(
    'instant',
    (ms: number, now: number) => {
      const d = new Date(ms);
      const w = isoWeek(d);
      return [dayOfYear(d), w.year, w.week, ...relativeParts(d, new Date(now))];
    },
    [
      [1700000000000, 1798500000000],
      [0, 1],
      [-1, 1798500000000],
      [1767225599000, 1767225600000],
      [1798761600000, 1798500000000],
      [4102444800000, 0],
      [1609459200000, 1609459203500],
    ],
  );
  add('remaining', (target: number, now: number) => Object.values(remaining(target, now)).slice(1), [
    [10000, 0],
    [0, 10000],
    [90061000, 0],
    [999, 0],
    [0, 0],
  ]);
  add('clocks', (ms: number) => [formatClock(ms), formatStopwatch(ms)], [
    [0],
    [1],
    [999],
    [59999],
    [60000],
    [3599999],
    [3600000],
    [45296789],
    [-5],
  ]);
  add(
    'pomodoro',
    (rounds: number, steps: number) => {
      let state = START_STATE;
      return Array.from({ length: steps }, () =>
        Object.values((state = nextState(state, { focusMinutes: 25, shortMinutes: 5, longMinutes: 15, rounds }))),
      );
    },
    [
      [4, 12],
      [1, 4],
      [0, 3],
    ],
  );

  const rolls = [
    '1d20+5',
    'd4',
    '2d6',
    '4d6kh3',
    '2d20kh1',
    '2d20kl1',
    '4d6dl1',
    '6d6dh2!',
    '10d2!',
    'd%',
    '3d8-1d4+2',
    '-d6',
    '1000d10000',
    ' 2 D 6 + 3 ',
  ];
  const badRolls = [
    '',
    '2x6',
    '1d20+',
    '++1',
    '1001d6',
    '0d6',
    'd1',
    'd10001',
    '4d6kh5',
    '4d6dl4',
    '1+'.repeat(21) + '1',
    '2d6kh',
    'd',
  ];
  add(
    'dice',
    (text: string, seed: number) => {
      const p = parseDice(text);
      if (!p.ok) return p.error;
      const r = roll(p.terms, seededWords(seed));
      return [
        formatDice(p.terms),
        r.total,
        r.terms.map((t) => [t.subtotal, t.dice.slice(0, 40).map((d) => [d.faces, d.value, d.kept])]),
        range(p.terms).min,
        range(p.terms).max,
        average(p.terms),
      ];
    },
    [...rolls, ...badRolls].map((s, i) => [s, i + 7] as [string, number]),
  );
  add(
    'flips',
    (n: number, seed: number) => {
      const f = flipCoins(n, seededWords(seed));
      return [f.map((x) => x === 'heads'), ...Object.values(tally(f))];
    },
    [
      [1, 3],
      [20, 4],
      [0, 5],
      [2.9, 6],
    ],
  );
  add('decide', (maybe: boolean, seed: number) => decide(maybe, seededWords(seed)), [
    [false, 1],
    [false, 2],
    [true, 3],
    [true, 9],
  ]);
  add(
    'numbers',
    (min: number, max: number, count: number, unique: boolean, seed: number) => {
      const r = randomNumbers(min, max, count, unique, seededWords(seed));
      return r.ok ? r.numbers : r.reason;
    },
    [
      [1, 100, 1, false, 1],
      [-5, 5, 8, false, 2],
      [1, 10, 10, true, 3],
      [1, 5, 6, true, 4],
      [5, 1, 1, false, 5],
      [1.5, 3, 1, false, 6],
      [1, 10, 0, false, 7],
      [1, 10, 1001, false, 8],
      [0, 4294967295, 3, true, 9],
    ],
  );
  const names = ['Ada', 'Grace', 'Alan', 'Linus', 'Ken', 'Barbara', 'Radia'];
  add(
    'picker',
    (n: number, seed: number) => [
      drawWinners(names, n, seededWords(seed)),
      splitTeams(names, n, seededWords(seed)),
      splitBySize(names, n, seededWords(seed)),
    ],
    [
      [1, 1],
      [2, 2],
      [3, 3],
      [7, 4],
      [20, 5],
    ],
  );

  add(
    'lorem',
    (unit: LoremUnit, count: number, classic: boolean, seed: number) => lorem(unit, count, classic, mulberry32(seed)),
    [
      ['words', 3, true, 1],
      ['words', 12, false, 2],
      ['sentences', 4, true, 3],
      ['sentences', 1, false, 4],
      ['paragraphs', 2, true, 5],
      ['paragraphs', 3, false, 6],
    ],
  );
  add(
    'records',
    (count: number, seed: number) =>
      fakeRecords(count, FAKE_FIELDS, mulberry32(seed)).map((r) => Object.values(r).map(String)),
    [
      [5, 1],
      [3, 42],
    ],
  );

  add(
    'ids',
    (now: number, seed: number) => {
      const b = bytes(seed);
      return [
        uuidV4(b),
        uuidV7(now, b),
        ulid(now, b),
        nanoid(21, NANOID_ALPHABET, b),
        nanoid(4, NANOID_ALPHABET, b),
        nanoid(64, NANOID_ALPHABET, b),
      ];
    },
    [
      [1700000000000, 1],
      [1798500000123, 77],
    ],
  );
  const probes = [
    '0188b7a2-7c5e-7000-8000-123456789abc',
    '{550E8400-E29B-41D4-A716-446655440000}',
    '550e8400e29b41d4a716446655440000',
    'c232ab00-9414-11ec-b3c8-9f6bdeced846',
    '1ec9414c-232a-6b00-b3c8-9e6bdeced846',
    '00000000-0000-0000-0000-000000000000',
    'ffffffff-ffff-ffff-ffff-ffffffffffff',
    '550e8400-e29b-41d4-c716-446655440000',
    '550e8400-e29b-41d4-2716-446655440000',
    '01ARZ3NDEKTSV4RRFFQ69G5FAV',
    '81ARZ3NDEKTSV4RRFFQ69G5FAV',
    'not an id',
    '550e8400--e29b-41d4-a716-446655440000',
    '550e8400-e29b-41d4-a716-4466554400001',
  ];
  add(
    'inspect',
    (s: string) => {
      const i = inspectId(s);
      if (i.kind === 'uuid')
        return ['uuid', i.version, i.variant, i.time?.getTime() ?? null, i.nil ? 1 : i.max ? 2 : 0];
      return i.kind === 'ulid' ? ['ulid', i.time.getTime()] : ['unknown'];
    },
    probes.map((s) => [s] as [string]),
  );

  const texts = [
    'Readable writing is short and plain. Use common words!',
    "Don't stop… it's 3.5 metres. Really?! yes",
    'one',
    '...',
    '',
    'The quick brown fox jumped over the lazy dog and then it yawned because everybody was watching',
    'Utilisation of sophisticated terminology complicates comprehension. Simplify.',
    'rhythm cycle, y yellow eyes queue',
  ];
  add(
    'readability',
    (s: string) => {
      const c = countText(s);
      const r = readability(c);
      return [Object.values(c), r ? Object.values(r) : null, r ? easeBand(r.fleschReadingEase) : null];
    },
    texts.map((s) => [s] as [string]),
  );

  const plain = [
    'He said "hi"\nand left a\\path.',
    "it's <b>&amp;</b> 'x'",
    'a,b\r\n"c"',
    'tab\there 😀 é /-.[](){}^$|*+?',
    '',
    '`${x}`\u2028',
  ];
  const escaped = [
    'a\\n\\x41\\u0041\\u{1F600}\\ud83d\\ude00\\q\\',
    '\\u{110000}',
    "'a'\\''b'",
    '"x""y"',
    '&amp;&lt;&#65;&#x41;&nope;&',
    "it''s",
    'no quotes \\$',
  ];
  add(
    'escape',
    (s: string) =>
      ESCAPE_KINDS.filter((k) => k !== 'json').map((k) => {
        const u = unescapeText(s, k);
        return [escapeText(s, k), u.ok ? u.text : null];
      }),
    [...plain, ...escaped].map((s) => [s] as [string]),
  );

  const coded = [
    'hello',
    'héllo 😀 <a href="x">',
    '',
    'aGVsbG8=',
    'aGVsbG8',
    'aG Vsb G8=',
    'aGVsbG8===',
    'a',
    '_-8',
    '/+8=',
    '68 65 6c 6c 6f',
    '0x68,0x69',
    'ff fe',
    '6',
    '&lt;p&gt; &copy; &#x1F600; &#xD800; &unknown; &NBSP;',
    'caf%C3%A9+a',
    'aGVsbG8-d29ybGQ',
  ];
  // Percent-encoding is the browser's own; the rest is compared here.
  add(
    'codec',
    (s: string) =>
      ENCODINGS.filter((k) => k !== 'url').map((k) => {
        const d = decode(s, k);
        return [encode(s, k), d.ok ? d.text : d.reason];
      }),
    coded.map((s) => [s] as [string]),
  );
  add(
    'detect',
    (s: string) => {
      const d = detectEncoding(s);
      return d && d.encoding !== 'url' ? [d.encoding, d.text] : null;
    },
    coded.filter((s) => !s.includes('%')).map((s) => [s] as [string]),
  );

  const numbers: [string, number][] = [
    ['255', 10],
    ['0', 10],
    ['-128', 10],
    ['0xff', 16],
    ['ff', 16],
    ['1010_1010', 2],
    ['0b11', 2],
    ['0o17', 8],
    ['zz', 36],
    ['18446744073709551615', 10],
    ['18446744073709551616', 10],
    ['-9223372036854775808', 10],
    ['-9223372036854775809', 10],
    ['123456789012345678901234567890', 10],
    ['12', 2],
    ['', 10],
    ['-', 10],
    ['-0', 10],
    ['1,000 000', 10],
  ];
  add(
    'base',
    (s: string, base: number) => {
      const p = parseInBase(s, base);
      if (!p.ok) return [p.reason, p.digit ?? null];
      const v = p.value;
      return [
        [2, 8, 10, 16, 36, 7].map((b) => formatInBase(v, b)),
        groupDigits(formatInBase(v, 10), 3),
        bitLength(v),
        WIDTHS.map((w) => {
          const view = widthView(v, w);
          return view.fits ? [view.bits, view.hex, String(view.unsigned), String(view.signed)] : null;
        }),
      ];
    },
    numbers,
  );

  add(
    'units',
    (category: (typeof UNIT_CATEGORIES)[number], value: number) =>
      UNITS[category].map((from) => UNITS[category].map((to) => convertUnit(category, value, from.id, to.id))),
    UNIT_CATEGORIES.map((c) => [c, 12.5] as [typeof c, number]),
  );
  add(
    'unitList',
    (category: (typeof UNIT_CATEGORIES)[number]) =>
      UNITS[category].map((u) => [u.id, u.symbol, u.factor, u.intl ?? '']),
    UNIT_CATEGORIES.map((c) => [c] as [typeof c]),
  );

  const versions = [
    '1.4.2',
    'v1.4.2',
    ' V2.0.0 ',
    '1.0.0-alpha.1+build.5',
    '1.2',
    '01.2.3',
    '1.2.3-01',
    '0.0.0',
    '0.0.3',
    '1.2.3-beta',
    '1.2.3-beta.2',
    '2.0.0-0',
    '1.0.0-x-y-z.-',
    'latest',
    '',
    '1.2.3+a.b',
    '10.20.30',
    '1.9.0',
  ];
  add(
    'version',
    (v: string) => {
      const p = parseVersion(v);
      return p
        ? [
            p.normalized,
            p.major,
            p.minor,
            p.patch,
            p.prerelease.join('.'),
            p.build.join('.'),
            BUMP_KINDS.map((k) => bumpVersion(v, k)),
          ]
        : null;
    },
    versions.map((v) => [v] as [string]),
  );
  add(
    'compare',
    (a: string, b: string) => compareVersions(a, b),
    versions.flatMap((a) => ['1.4.2', '1.2.3-beta.10', '1.0.0-alpha', '1.10.0'].map((b) => [a, b] as [string, string])),
  );
  const ranges = [
    '^1.2.0',
    '~1.2.3',
    '>=1.0.0 <2.0.0',
    '1.x',
    '1.*',
    '*',
    '',
    'x',
    '1',
    '1.2',
    '=1.4.2',
    'v1.4.2',
    '^0.2.3',
    '^0.0.3',
    '^0.0',
    '^0',
    '~0',
    '~> 1.2',
    '> 1.2',
    '>1',
    '<=1.4',
    '<1',
    '>=1.x',
    '1.2.3 - 2.3.4',
    '1.2 - 2',
    '1.2.3-beta - 1.4',
    '^1.2.3-beta.2',
    '~1.2.3-beta',
    '1.0.0 || >=2.1.0-beta.1',
    '^ 1.4',
    '>= 1.4.2',
    '<0.0.0-0',
    '>=0.0.0',
    'nonsense',
    '1.2.3.4',
    '>>1',
    '^1.2.3+build',
    '>x',
    '<=*',
    '1.x.3',
    '^1.2 ||',
    '- 1',
  ];
  const against = [
    '1.4.2',
    '1.2.0',
    '2.0.0',
    '0.2.4',
    '0.0.3',
    '1.2.3-beta.3',
    '1.4.0-rc.1',
    '2.1.0-beta.1',
    '0.0.0',
    '2.3.4',
  ];
  add(
    'satisfies',
    (r: string) => against.map((v) => [satisfiesRange(v, r, false), satisfiesRange(v, r, true)]),
    ranges.map((r) => [r] as [string]),
  );
  add(
    'best',
    (r: string) => maxSatisfying(against, r),
    ranges.map((r) => [r] as [string]),
  );

  add(
    'health',
    (kg: number, cm: number, age: number) => [
      bmi(kg, cm),
      ['underweight', 'normal', 'overweight', 'obese'].indexOf(bmiCategory(bmi(kg, cm))),
      ...healthyRangeKg(cm),
      bmr('male', kg, cm, age),
      bmr('female', kg, cm, age),
    ],
    [
      [70, 175, 30],
      [50, 180, 15],
      [130, 160, 80],
      [56.6, 175, 40],
    ],
  );
  add(
    'afford',
    (...v: number[]) => {
      const r = affordability({
        annualIncome: v[0]!,
        monthlyDebts: v[1]!,
        annualRatePercent: v[2]!,
        years: v[3]!,
        downPayment: v[4]!,
        propertyTaxPercent: v[5]!,
        insuranceMonthly: v[6]!,
        frontPercent: 28,
        backPercent: 36,
      });
      return [r.maxPayment, r.maxLoan, r.maxPrice, r.limitedBy === 'front'];
    },
    [
      [120000, 400, 6.5, 30, 60000, 1.2, 150],
      [50000, 2000, 6.5, 30, 0, 1.2, 150],
      [90000, 0, 0, 15, 20000, 0, 0],
    ],
  );
  add(
    'rentbuy',
    (...v: number[]) => {
      const r = rentVsBuy({
        price: v[0]!,
        downPaymentPercent: v[1]!,
        annualRatePercent: v[2]!,
        loanYears: v[3]!,
        propertyTaxPercent: v[4]!,
        maintenancePercent: 1,
        insuranceMonthly: v[5]!,
        closingPercent: 3,
        sellingPercent: 6,
        appreciationPercent: v[6]!,
        monthlyRent: v[7]!,
        rentIncreasePercent: 3,
        investReturnPercent: v[8]!,
        horizonYears: v[9]!,
      });
      return [r.years.map((y) => [y.buyNetWorth, y.rentNetWorth]), r.breakEvenYear, r.monthlyOwnership];
    },
    [
      [400000, 20, 6.5, 30, 1.2, 150, 3, 2200, 5, 10],
      [300000, 100, 5, 10, 0, 0, 0, 3000, 0, 4],
      [500000, 5, 7, 5, 2, 200, -1, 1500, 8, 8],
    ],
  );
  add('ratio', (w: number, h: number) => aspectRatio(w, h), [
    [1920, 1080],
    [1366, 768],
    [8, 10],
    [1.5, 1],
    [0, 3],
    [1000, 1],
    [215.9, 279.4],
    [4096, 2160],
  ]);
  add('pixels', (mm: number, dpi: number) => mmToPixels(mm, dpi), [
    [210, 300],
    [215.9, 72],
    [184.15, 96],
  ]);
  add(
    'quantity',
    (q: string) => {
      const n = parseQuantity(q);
      return n === null ? null : [n, ...[1, 1.5, 3, 0.25, 7 / 3, 12].map((f) => formatQuantity(n * f))];
    },
    ['1', '2.5', '1/2', '1 1/2', '3 1/0', '1/0', '½', '1½', '2 ¾', '1.5½', '½½', 'a', '1.', '.5', '', '100/3'].map(
      (q) => [q] as [string],
    ),
  );
  const ciphered = [
    'SOS HELP',
    'Hello, World! 123',
    'straße  ça',
    '',
    '... --- ... / .... . .-.. .--.',
    '·−   −···',
    '-.-.   ...---...',
    '.- / / -...',
    '  / .',
    'Zebra_9',
  ];
  add(
    'ciphers',
    (t: string) => [
      toMorse(t),
      toNato(t),
      fromMorse(t),
      caesar(t, 13),
      caesar(t, -29),
      atbash(t),
      vigenere(t, 'Lemon 1'),
      vigenere(t, 'Lemon', true),
      vigenere(t, '123'),
    ],
    ciphered.map((t) => [t] as [string]),
  );
  const diffed = [
    ['', ''],
    ['a\nb\nc\n', 'a\nb\nc'],
    ['', 'x\ny'],
    ['x\ny', ''],
    ['a\nb\nc\nd\ne\nf\ng\nh\ni\nj\nk\nl', 'a\nB\nc\nd\ne\nf\ng\nh\ni\nj\nk\nL\nm'],
    ['one  two\r\nThree\n\n  four', 'one two\nthree\nfour\nfive'],
    ['a\nb\na\nb\nc', 'b\nc\na\nb\nb'],
  ];
  add(
    'diff',
    (a: string, b: string, spaces: boolean, fold: boolean) => {
      const lines = diffLines(splitLines(a), splitLines(b), { ignoreWhitespace: spaces, ignoreCase: fold });
      const sum = summarise(lines);
      return [
        lines.map((l) => [l.op, l.text, l.oldLine ?? null, l.newLine ?? null]),
        [sum.added, sum.removed, sum.unchanged],
        unifiedDiff(lines),
      ];
    },
    diffed.flatMap(
      ([a, b]) =>
        [
          [a!, b!, false, false],
          [a!, b!, true, true],
        ] as [string, string, boolean, boolean][],
    ),
  );
  add(
    'typing',
    (t: string, typed: string, ms: number) => {
      const r = typingResult(t, typed, ms);
      return [r.errors, r.wpm, r.rawWpm, r.accuracy];
    },
    [
      ['the quick fox', 'the quack', 12000],
      ['abc', '', 0],
      ['abc', 'abc', 0],
    ],
  );
  add(
    'base32',
    (t: string) => {
      const bytes = base32Decode(t);
      return bytes ? [[...bytes], base32Encode(bytes)] : null;
    },
    ['JBSWY3DPEHPK3PXP', 'jbsw y3dp-ehpk=3pxp', 'MZXW6YQ', 'A', '1', '', ' = '].map((t) => [t] as [string]),
  );
  const colours = [
    '#2563eb',
    'fff',
    '#abcd',
    '#12345678',
    'rgb(37 99 235)',
    'rgba(10, 20, 30, 0.5)',
    'rgb(100% 0% 50% / 20%)',
    'rgb(300 -4 2.5)',
    'hsl(221, 83%, 53%)',
    'hsl(-40deg 50% 40%)',
    'hsl(1 2 3)',
    'oklch(55% 0.2 262)',
    'oklch(0.7 0.1 30deg)',
    '#222222',
    '#ffffff',
    '#777777',
    '#000000',
    'red',
    '',
  ];
  add(
    'colour',
    (t: string) => {
      const c = parseAnyColor(t);
      if (!c) return null;
      return [
        parseColor(t) !== null,
        toHex(c),
        rgbString(c),
        hslString(c),
        oklchString(c),
        shades(c).map((s) => toHex(s.rgb)),
        HARMONIES.map((h) => harmony(c, h).map(toHex)),
      ];
    },
    colours.map((t) => [t] as [string]),
  );
  add(
    'contrast',
    (a: string, b: string) => {
      const [fg, bg] = [parseColor(a)!, parseColor(b)!];
      const ratio = contrastRatio(fg, bg);
      const near = suggestForeground(fg, bg, 4.5);
      return [formatRatio(ratio), near ? toHex(near) : null];
    },
    [
      ['#222222', '#ffffff'],
      ['#777777', '#ffffff'],
      ['#ff5c7a', '#ffffff'],
      ['#2563eb', '#000000'],
      ['#808080', '#808080'],
      ['#ffff00', '#eeeeee'],
    ],
  );
  const stops = [
    { color: '#ff5c7a', position: 100 },
    { color: '#2563eb', position: 0 },
    { color: '#ffffff', position: 33.33 },
  ];
  add(
    'css',
    (x: number, opacity: number, angle: number, tl: number, br: number) => [
      boxShadow([{ x, y: 8, blur: 24, spread: -2, color: '#000000', opacity, inset: x < 0 }]),
      (['linear', 'radial', 'conic'] as const).map((k) => gradient(k, angle, stops)),
      [
        borderRadius({ topLeft: tl, topRight: tl, bottomRight: br, bottomLeft: br }, 'px'),
        borderRadius({ topLeft: tl, topRight: br, bottomRight: tl, bottomLeft: br }, '%'),
        borderRadius({ topLeft: tl, topRight: br, bottomRight: 0, bottomLeft: br }, 'px'),
        borderRadius({ topLeft: 1, topRight: 2, bottomRight: tl, bottomLeft: br }, 'px'),
      ],
      [
        fluidClamp({ minPx: tl, maxPx: br, minViewport: 320, maxViewport: 1280, rootPx: 16 }),
        fluidClamp({ minPx: tl, maxPx: br, minViewport: 320, maxViewport: 320, rootPx: 16 }),
      ],
    ],
    [
      [0, 20, 135, 24, 4],
      [-3, 100, 33.35, 4, 4],
      [2.5, 0, 0, 16, 24],
    ],
  );
  add(
    'flex',
    (direction: string, wrap: string, justify: string, align: string, gap: number) =>
      flexCss({ direction, wrap, justify, align, gap } as FlexOptions),
    [
      ['row', 'nowrap', 'space-between', 'center', 8],
      ['row', 'nowrap', 'flex-start', 'stretch', 0],
      ['column', 'wrap', 'center', 'baseline', 2.5],
    ],
  );

  out.status = HTTP_STATUS.map((s) => [s.code, s.name, s.meaning]);

  return out;
}

describe('web-rs tools', () => {
  it('holds the cases the Rust side checks itself against', () => {
    const made = JSON.stringify(cases()) + '\n';
    if (process.env.WRITE_CASES) writeFileSync(FILE, made);
    expect(JSON.parse(readFileSync(FILE, 'utf8'))).toEqual(JSON.parse(made));
  });
});
