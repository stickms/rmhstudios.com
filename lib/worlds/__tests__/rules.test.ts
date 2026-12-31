import { describe, expect, it } from 'vitest';
import {
  copyRefusal,
  type HostState,
  LEASE_MS,
  LOST_MS,
  makeJoinCode,
  MAX_WORLD_BYTES,
  readJoinCode,
  savesToDrop,
  showJoinCode,
  turnOf,
} from '@/lib/worlds/rules';

const NOW = 1_800_000_000_000;
const ago = (ms: number) => new Date(NOW - ms);

describe('join codes', () => {
  it('reads what people type and what they paste', () => {
    const code = makeJoinCode(new Uint8Array([0, 31, 32, 255, 5, 6, 7, 8]));
    expect(code).toBe('A9A9FGHJ');
    for (const typed of [
      'A9A9FGHJ',
      ' a9a9-fghj ',
      'A9A9 FGHJ',
      'https://rmhstudios.com/join/A9A9-FGHJ',
      'https://rmhstudios.com/join/A9A9-FGHJ/?from=chat',
    ])
      expect(readJoinCode(typed)).toBe(code);
    expect(showJoinCode(code)).toBe('A9A9-FGHJ');
  });

  it('refuses what cannot be one', () => {
    for (const typed of ['', 'A9A9FGH', 'A9A9FGHJK', 'A9A9FGH0', 'https://rmhstudios.com/join/'])
      expect(readJoinCode(typed)).toBeNull();
  });
});

describe('who may take a copy of the save', () => {
  const open = { passwordHash: null, passwordVersion: 2 };
  const locked = { passwordHash: 'x', passwordVersion: 2 };

  it('is every member who could go in just now', () => {
    expect(copyRefusal(open, { banned: false, passwordVersion: 0 })).toBeNull();
    expect(copyRefusal(locked, { banned: false, passwordVersion: 2 })).toBeNull();
  });

  it('is nobody else', () => {
    expect(copyRefusal(open, undefined)).toBe('not_found');
    expect(copyRefusal(open, { banned: true, passwordVersion: 2 })).toBe('banned');
    expect(copyRefusal(locked, { banned: false, passwordVersion: 1 })).toBe('password_needed');
  });
});

describe('who hosts', () => {
  const held: HostState = {
    epoch: 7,
    hostId: 'host',
    beatAt: ago(2_000),
    leaseUntil: new Date(NOW - 2_000 + LEASE_MS),
    passTo: null,
    passUntil: null,
    playerIds: ['host', 'friend'],
    maxPlayers: 3,
    build: 'b1',
  };
  const ask = (state: Partial<HostState>, who: { userId?: string; build?: string; lost?: number } = {}) =>
    turnOf({ ...held, ...state }, { userId: 'me', build: 'b1', ...who }, NOW);

  it('gives an empty world to whoever comes', () => {
    expect(ask({ hostId: null, leaseUntil: null, epoch: 0 })).toEqual({ do: 'host' });
    expect(ask({ leaseUntil: ago(1) })).toEqual({ do: 'host' });
  });

  it('makes everybody else a guest of the host', () => {
    expect(ask({})).toEqual({ do: 'guest' });
    expect(ask({}, { build: 'b2' })).toEqual({ do: 'refuse', code: 'other_build' });
  });

  it('keeps to the size of the crew, but lets back in who is still counted', () => {
    const full = { playerIds: ['host', 'a', 'b'] };
    expect(ask(full)).toEqual({ do: 'refuse', code: 'full' });
    expect(ask(full, { userId: 'a' })).toEqual({ do: 'guest' });
  });

  it('lets the host start again at once', () => {
    expect(ask({}, { userId: 'host' })).toEqual({ do: 'host' });
  });

  it('keeps a world that is handed over for the one who was named', () => {
    const passing = { passTo: 'friend', passUntil: new Date(NOW + 5_000) };
    expect(ask(passing, { userId: 'friend' })).toEqual({ do: 'host' });
    expect(ask(passing)).toEqual({ do: 'wait', ms: 1000 });
    expect(ask(passing, { userId: 'host' })).toEqual({ do: 'wait', ms: 1000 });
    expect(ask({ ...passing, leaseUntil: ago(1) })).toEqual({ do: 'wait', ms: 1000 });
    expect(ask({ ...passing, passUntil: ago(1) })).toEqual({ do: 'guest' });
  });

  it('frees the world of a host that guests have lost only once it is silent', () => {
    expect(ask({}, { lost: 7 })).toEqual({ do: 'wait', ms: 1000 });
    expect(ask({ beatAt: ago(LOST_MS - 200) }, { lost: 7 })).toEqual({ do: 'wait', ms: 200 });
    expect(ask({ beatAt: ago(LOST_MS) }, { lost: 7 })).toEqual({ do: 'host' });
    // Somebody took it over meanwhile: join them.
    expect(ask({ beatAt: ago(LOST_MS) }, { lost: 6 })).toEqual({ do: 'guest' });
  });
});

describe('which saves stay', () => {
  const MINUTE = 60_000;
  /** A world saved once a minute for so long, thinned after every save as the site does. */
  function played(minutes: number, size = 1000) {
    let saves: { createdAt: Date; size: number }[] = [];
    for (let m = 0; m < minutes; m++) {
      const at = NOW + m * MINUTE;
      saves.push({ createdAt: new Date(at), size });
      const gone = new Set(savesToDrop(saves, at));
      saves = saves.filter((s) => !gone.has(s));
    }
    const end = NOW + (minutes - 1) * MINUTE;
    return saves.map((s) => (end - s.createdAt.getTime()) / MINUTE).sort((a, b) => a - b);
  }

  it('keeps the newest and reaches back over days with a handful', () => {
    const ages = played(3 * 24 * 60);
    expect(ages.slice(0, 3)).toEqual([0, 1, 2]);
    expect(ages.length).toBeLessThanOrEqual(16);
    // Something from the last hour, the last hours, and yesterday or before.
    expect(ages.some((a) => a >= 10 && a <= 60)).toBe(true);
    expect(ages.some((a) => a > 60 && a <= 12 * 60)).toBe(true);
    expect(ages.at(-1)).toBeGreaterThan(24 * 60);
  });

  it('keeps yesterday when a host saves rubbish all night', () => {
    const yesterday = { createdAt: ago(24 * 60 * MINUTE), size: 1000 };
    const rubbish = Array.from({ length: 600 }, (_, i) => ({ createdAt: ago(i * MINUTE), size: 16 * 1024 * 1024 }));
    const gone = savesToDrop([yesterday, ...rubbish], NOW);
    expect(gone).not.toContain(yesterday);
    const kept = [yesterday, ...rubbish].filter((s) => !gone.includes(s));
    expect(kept.reduce((sum, s) => sum + s.size, 0)).toBeLessThanOrEqual(MAX_WORLD_BYTES);
    expect(kept).toContain(rubbish[0]);
  });
});
