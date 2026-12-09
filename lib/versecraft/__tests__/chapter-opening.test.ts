/**
 * The chapter cache is shared by everyone on a seed and choice path, and the first write wins (security audit,
 * lib n-z). A client-supplied `opening` scene must therefore never land in it verbatim: it is honoured only for
 * chapter 0 on the empty path (the only place the client streams one), bounded, and sanitized like a model scene.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { handlersOf } from '@/lib/__tests__/api-handlers-of';

const h = vi.hoisted(() => ({
  generateChapter: vi.fn(async (_w: unknown, index: number, _o: unknown) => ({ index, scenes: [], source: 'ai' })),
  upsert: vi.fn(async () => ({})),
}));

vi.mock('@/lib/auth', () => ({
  auth: { api: { getSession: async () => ({ user: { id: 'u1', isAdmin: false } }) } },
}));
vi.mock('@/lib/redis.server', () => ({ redisRateLimit: async () => null }));
vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    versecraftGenChapter: { findUnique: async () => null, upsert: h.upsert },
    versecraftWorld: { findUnique: async () => ({ world: { characters: [{ id: 'c1' }] } }) },
  },
}));
vi.mock('@/lib/versecraft/gen/generate.server', async (orig) => ({
  ...(await orig<typeof import('@/lib/versecraft/gen/generate.server')>()),
  generateChapter: h.generateChapter,
  scribeChapter: async () => ({
    index: 0,
    summary: '',
    revealed: [],
    threadsOpened: [],
    threadsClosed: [],
    relationshipShifts: [],
    facts: [],
  }),
}));

import { sanitizeOpening } from '@/lib/versecraft/gen/generate.server';
import { fallbackWorld } from '@/lib/versecraft/gen/fallback';
import { MC_SPEAKER } from '@/lib/versecraft/gen/world-types';
import { route } from '@/lib/versecraft/api/versecraft.chapter.server';

type Handler = (a: { request: Request; params: Record<string, string> }) => Promise<Response>;
const POST = handlersOf<Handler>(route).POST!;

const post = (body: unknown) =>
  POST({
    params: {},
    request: new Request('https://rmhstudios.com/api/versecraft/chapter', {
      method: 'POST',
      headers: { cookie: 'better-auth.session_token=abc', 'content-type': 'application/json' },
      body: JSON.stringify(body),
    }),
  });

const OPENING = {
  id: 'ch0_s0',
  environment: 'classroom',
  timeOfDay: 'morning',
  charactersPresent: ['c1'],
  nodes: [{ id: 'ch0_n0', speaker: null, text: 'Rain on the windows.' }],
};

beforeEach(() => vi.clearAllMocks());

describe('the chapter route', () => {
  it('passes an opening through only for chapter 0 on the empty path', async () => {
    await post({ seed: 'abc123', index: 0, choicePathHash: '', opening: OPENING });
    expect((h.generateChapter.mock.calls[0]![2] as { opening: unknown }).opening).toEqual(OPENING);
  });

  it.each([
    [1, 'deadbeef'],
    [0, 'deadbeef'],
    [3, ''],
  ])('ignores an opening for chapter %s on path "%s"', async (index, choicePathHash) => {
    await post({ seed: 'abc123', index, choicePathHash, opening: OPENING });
    expect((h.generateChapter.mock.calls[0]![2] as { opening: unknown }).opening).toBeNull();
  });

  it('refuses a malformed body before any model call', async () => {
    const res = await post({ seed: 'abc123', index: 'one', choicePathHash: 7 });
    expect(res.status).toBe(400);
    expect(h.generateChapter).not.toHaveBeenCalled();
    expect(h.upsert).not.toHaveBeenCalled();
  });
});

describe('sanitizeOpening', () => {
  const world = fallbackWorld('seedx', '', 'You', 'they/them');
  const cast = world.characters[0]!.id;

  it('keeps a genuine opening, with the ids the player is reading', () => {
    const scene = {
      id: 'ch0_s0',
      environment: world.environments[0],
      timeOfDay: 'evening',
      charactersPresent: [cast],
      nodes: [
        { id: 'ch0_n0', speaker: null, text: 'Narration.' },
        { id: 'ch0_n1', speaker: cast, text: 'Hello.', emotion: 'happy' },
        {
          id: 'ch0_n2',
          speaker: MC_SPEAKER,
          text: 'Hi.',
          choices: [{ text: 'Smile', tone: 'kind', direction: 'warm', affinity: { [cast]: 3 } }],
        },
      ],
    };
    const out = sanitizeOpening(scene, world, 0)!;
    expect(out.id).toBe('ch0_s0');
    expect(out.nodes.map((n) => n.id)).toEqual(['ch0_n0', 'ch0_n1', 'ch0_n2']);
    expect(out.nodes.map((n) => n.speaker)).toEqual([null, cast, MC_SPEAKER]);
    expect(out.nodes[2]!.choices![0]).toMatchObject({ text: 'Smile', tone: 'kind', affinity: { [cast]: 3 } });
  });

  it('whitelists what a forged scene carries', () => {
    const out = sanitizeOpening(
      {
        id: 'evil',
        environment: 'https://evil.example/bg.png',
        charactersPresent: ['nobody'],
        nodes: [
          {
            id: 'x',
            speaker: 'Admin',
            text: 'hi',
            choices: [{ text: 'take', tone: 'pwn', affinity: { [cast]: 9999, intruder: 5 } }],
          },
        ],
      },
      world,
      0,
    )!;
    expect(out.id).toBe('ch0_s0');
    expect(world.environments).toContain(out.environment);
    expect(out.charactersPresent).not.toContain('nobody');
    expect(out.nodes[0]).toMatchObject({ id: 'ch0_n0', speaker: null });
    expect(out.nodes[0]!.choices![0]).toMatchObject({ tone: 'honest', affinity: { [cast]: 8 } });
  });

  it('drops an opening that does not parse or is oversized', () => {
    expect(sanitizeOpening(null, world, 0)).toBeNull();
    expect(sanitizeOpening('scene', world, 0)).toBeNull();
    expect(sanitizeOpening({ ...OPENING, nodes: [] }, world, 0)).toBeNull();
    expect(sanitizeOpening({ ...OPENING, nodes: [{ speaker: null, text: 'x'.repeat(5000) }] }, world, 0)).toBeNull();
    const many = Array.from({ length: 200 }, () => ({ speaker: null, text: 'x' }));
    expect(sanitizeOpening({ ...OPENING, nodes: many }, world, 0)).toBeNull();
  });
});
