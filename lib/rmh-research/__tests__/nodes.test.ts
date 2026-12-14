import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const m = vi.hoisted(() => ({ oaPaid: vi.fn(), oaFree: vi.fn() }));

vi.mock('../cosci/openalex.server', async (orig) => ({
  ...(await orig<typeof import('../cosci/openalex.server')>()),
  oaPaid: m.oaPaid,
  oaFree: m.oaFree,
}));

import { invalidateCachedPrefix } from '@/lib/cached.server';
import { nodesFor, SINGLES_CAP } from '../cosci/nodes.server';
import { SourceError } from '../scholar/net/http.server';

const related = JSON.parse(readFileSync(join(__dirname, 'fixtures', 'cosci', 'oa-related-rows.json'), 'utf8')).results as {
  id: string;
}[];
const rawById = new Map(related.map((r) => [r.id.replace('https://openalex.org/', ''), r]));
const ids = [...rawById.keys()];
const who = { userId: 'u1' };

beforeEach(async () => {
  await invalidateCachedPrefix('rr:cs:node:');
  m.oaPaid.mockReset().mockImplementation(async (_path: string, params: { filter: string }) => {
    const asked = params.filter.replace('openalex_id:', '').split('|');
    return { ok: true, value: { results: asked.map((id) => rawById.get(id)).filter(Boolean) } };
  });
  m.oaFree.mockReset().mockImplementation(async (path: string) => rawById.get(path.replace('/works/', '')) ?? null);
});

describe('nodesFor', () => {
  it('reads cold misses in one paid list call when the gate is open', async () => {
    const res = await nodesFor(ids, who, { spend: true });
    expect(m.oaPaid).toHaveBeenCalledTimes(1);
    expect(m.oaFree).not.toHaveBeenCalled();
    expect(res.nodes.size).toBe(9);
    expect(res.status).toEqual({ openalex: 'ok', until: null, asked: 9, resolved: 9 });
  });

  it('asks one list call per 100 ids', async () => {
    const many = Array.from({ length: 150 }, (_, i) => `W${1000 + i}`);
    await nodesFor(many, who, { spend: true });
    expect(m.oaPaid).toHaveBeenCalledTimes(2);
    expect(m.oaPaid.mock.calls[0]![1].filter.split('|')).toHaveLength(100);
  });

  it('is warm afterwards: no request at all', async () => {
    await nodesFor(ids, who, { spend: true });
    m.oaPaid.mockClear();
    const res = await nodesFor(ids, who, { spend: true });
    expect(m.oaPaid).not.toHaveBeenCalled();
    expect(res.nodes.size).toBe(9);
  });

  it('falls back to free single records when the gate is shut', async () => {
    m.oaPaid.mockResolvedValue({ ok: false, reason: 'shut', until: '2026-12-15T00:00:00.000Z' });
    const res = await nodesFor(ids, who, { spend: true });
    expect(m.oaFree).toHaveBeenCalledTimes(9);
    expect(res.status.openalex).toBe('ok');
  });

  it(`reads at most ${SINGLES_CAP} singles when shut, and says why the rest are missing`, async () => {
    m.oaPaid.mockResolvedValue({ ok: false, reason: 'shut', until: '2026-12-15T00:00:00.000Z' });
    const many = Array.from({ length: 20 }, (_, i) => `W${2000 + i}`);
    const res = await nodesFor(many, who, { spend: true });
    expect(m.oaFree).toHaveBeenCalledTimes(SINGLES_CAP);
    expect(res.unresolved).toHaveLength(20);
    expect(res.status).toEqual({ openalex: 'shut', until: '2026-12-15T00:00:00.000Z', asked: 20, resolved: 0 });
    // The 12 it asked answered 404 and are remembered for a minute; the 8 it never asked are not cached at all.
    m.oaFree.mockClear();
    await nodesFor(many, who, { spend: true });
    expect(m.oaFree.mock.calls.map((c) => c[0])).toEqual(many.slice(SINGLES_CAP).map((id) => `/works/${id}`));
  });

  it('drops a single that 404s', async () => {
    const res = await nodesFor(['W6902518206', ids[0]!], who);
    expect(res.nodes.size).toBe(1);
    expect(res.unresolved).toEqual(['W6902518206']);
    expect(res.status.openalex).toBe('ok');
  });

  it('reports a source error as down, never as an empty ok', async () => {
    m.oaFree.mockRejectedValue(new SourceError('openalex', 503, 'down'));
    const res = await nodesFor([ids[0]!], who);
    expect(res.nodes.size).toBe(0);
    expect(res.status.openalex).toBe('down');
  });

  it('refuses anything that is not a W id before any request', async () => {
    const res = await nodesFor(['pmid:15602591', 'W1|W2', '../authors'], who, { spend: true });
    expect(res.status.asked).toBe(0);
    expect(m.oaPaid).not.toHaveBeenCalled();
    expect(m.oaFree).not.toHaveBeenCalled();
  });
});
