import { afterEach, describe, expect, it, vi } from 'vitest';
import { gameVersion, sumRefusals } from '../refusals';

// How often the game's APIs turn players away, and why: counted by API, reason code and game version. The
// User-Agent is not trusted, and the counters are limited, so what can be counted is bounded.

describe('gameVersion', () => {
  it('takes the number the game sends', () => {
    expect(gameVersion('IndustrialMessiah/0.6.3')).toBe('0.6.3');
    expect(gameVersion('IndustrialMessiah/0.6.3 (Windows)')).toBe('0.6.3');
    expect(gameVersion('IndustrialMessiah/100.200.300')).toBe('100.200.300');
  });

  it("counts Godot's own as an older game, a browser as the site, the rest as other", () => {
    expect(gameVersion('GodotEngine/4.8.stable.official (Windows)')).toBe('older');
    expect(gameVersion('Mozilla/5.0 (X11; Linux x86_64) Firefox/140.0')).toBe('site');
    for (const ua of [
      null,
      '',
      'curl/8.0',
      'IndustrialMessiah/0.6',
      'IndustrialMessiah/0.6.3000',
      'IndustrialMessiah/<script>',
      'x IndustrialMessiah/0.6.3',
    ]) {
      expect(gameVersion(ua)).toBe('other');
    }
  });
});

describe('sumRefusals', () => {
  it('adds the processes up, most first, and leaves other counters alone', () => {
    expect(
      sumRefusals([
        { 'refused|worlds|full|0.6.3': 2, 'ratelimit.rejected': 9 },
        {
          'refused|worlds|full|0.6.3': 3,
          'refused|cloud-saves|conflict|older': 7,
        },
      ]),
    ).toEqual([
      { api: 'cloud-saves', code: 'conflict', version: 'older', count: 7 },
      { api: 'worlds', code: 'full', version: '0.6.3', count: 5 },
    ]);
  });
});

describe('counting', () => {
  afterEach(() => {
    vi.resetModules();
    vi.doUnmock('../process-metrics');
  });

  async function fresh() {
    vi.resetModules();
    const names: string[] = [];
    vi.doMock('../process-metrics', () => ({
      recordCounter: (name: string) => names.push(name),
    }));
    return { names, ...(await import('../refusals.server')) };
  }

  const from = (ua: string | null) =>
    new Request('https://example.test/api/worlds/join', {
      method: 'POST',
      headers: ua === null ? {} : { 'user-agent': ua },
    });
  const no = () => new Response('{}', { status: 409 });

  it('counts a tagged refusal by API, code and version, and nothing of the caller', async () => {
    const { names, tagRefusal, countRefusal } = await fresh();
    const answer = no();
    expect(tagRefusal(answer, 'worlds', 'full')).toBe(answer);
    countRefusal(from('IndustrialMessiah/0.6.3'), answer);
    expect(names).toEqual(['refused|worlds|full|0.6.3']);
  });

  it('counts no other answer', async () => {
    const { names, countRefusal } = await fresh();
    countRefusal(from('IndustrialMessiah/0.6.3'), no());
    expect(names).toEqual([]);
  });

  it('counts five numbered versions, and every further one as other', async () => {
    const { names, tagRefusal, countRefusal } = await fresh();
    for (let i = 0; i < 8; i++) countRefusal(from(`IndustrialMessiah/1.0.${i}`), tagRefusal(no(), 'worlds', 'full'));
    countRefusal(from('IndustrialMessiah/1.0.0'), tagRefusal(no(), 'worlds', 'full'));
    countRefusal(from('GodotEngine/4.8'), tagRefusal(no(), 'worlds', 'full'));
    expect(new Set(names)).toEqual(
      new Set([
        ...[0, 1, 2, 3, 4].map((i) => `refused|worlds|full|1.0.${i}`),
        'refused|worlds|full|other',
        'refused|worlds|full|older',
      ]),
    );
  });

  it('never takes more than its share of the counters', async () => {
    const { names, tagRefusal, countRefusal, MAX_REFUSAL_NAMES } = await fresh();
    for (let i = 0; i < 500; i++) countRefusal(from(null), tagRefusal(no(), 'worlds', `code${i}`));
    expect(new Set(names).size).toBe(MAX_REFUSAL_NAMES + 1);
    expect(names.at(-1)).toBe('refused|other|other|other');
  });

  it('never throws', async () => {
    const { tagRefusal, countRefusal } = await fresh();
    const broken = {
      headers: {
        get() {
          throw new Error('no');
        },
      },
    } as unknown as Request;
    expect(() => countRefusal(broken, tagRefusal(no(), 'worlds', 'full'))).not.toThrow();
  });
});
