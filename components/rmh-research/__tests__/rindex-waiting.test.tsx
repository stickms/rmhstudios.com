// @vitest-environment node
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { RIndexState } from '@/lib/rmh-research/scholar/types';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: { defaultValue?: string; [k: string]: unknown }) =>
      (o?.defaultValue ?? _k).replace(/\{\{(\w+)\}\}/g, (_m, k: string) => String(o?.[k] ?? '')),
    i18n: { language: 'en' },
  }),
}));

vi.mock('@tanstack/react-router', () => ({
  Link: ({ children, className }: { children?: unknown; className?: string }) => createElement('a', { className }, children as never),
}));

vi.mock('@/lib/rmh-research/scholar-actions', () => ({ startRIndex: vi.fn() }));
vi.mock('@/lib/rmh-research/scholar.queries', () => ({ rIndexQueryOptions: (id: string) => ({ queryKey: ['rr', 'rindex', id] }) }));

// The panel's one query: the test hands it a state and keeps the options it was given.
const seen: { options: { refetchInterval?: (q: { state: { data?: { state: RIndexState } } }) => number | false } | null } = {
  options: null,
};
let current: RIndexState | null = null;

vi.mock('@tanstack/react-query', () => ({
  useQuery: (options: typeof seen.options) => {
    seen.options = options;
    return { data: current ? { state: current } : null, isPending: false };
  },
  useMutation: () => ({ mutate: vi.fn(), isPending: false, isError: false, error: null }),
  useQueryClient: () => ({ setQueryData: vi.fn() }),
}));

const { RIndexPanel } = await import('@/components/rmh-research/RIndexPanel');

const html = () => renderToString(createElement(RIndexPanel, { authorId: 'A1', name: 'Ada' })).replace(/<!-- -->/g, '');

function state(over: Partial<RIndexState>): RIndexState {
  return {
    authorId: 'A1',
    status: 'running',
    progress: { done: 3, total: 10 },
    r: 2,
    h: 4,
    core: [],
    totals: { raw: 0, live: 0, carried: 0, score: 0 },
    reach: [],
    computedAt: null,
    error: null,
    ...over,
  };
}

const poll = (st: RIndexState) => seen.options?.refetchInterval?.({ state: { data: { state: st } } });

describe('the r-index panel while a run waits or fails', () => {
  beforeEach(() => {
    current = null;
    seen.options = null;
  });

  it('says when a waiting run starts, and shows no progress bar', () => {
    const until = new Date(Date.now() + 3 * 3600_000);
    current = state({ status: 'queued', waitingUntil: until.toISOString() });
    const out = html();
    const time = new Intl.DateTimeFormat('en', { hour: 'numeric', minute: '2-digit' }).format(until);
    const dayTime = new Intl.DateTimeFormat('en', { weekday: 'long', hour: 'numeric', minute: '2-digit' }).format(until);
    expect(out).toContain('Waiting for the next OpenAlex allowance. It starts after');
    expect(out.includes(time) || out.includes(dayTime)).toBe(true);
    expect(out).not.toContain('role="progressbar"');
    expect(out).toContain('rp-waiting');
  });

  it('stops polling while the run waits, and polls every two seconds while it runs', () => {
    html();
    expect(poll(state({ status: 'queued', waitingUntil: new Date().toISOString() }))).toBe(false);
    expect(poll(state({ status: 'running' }))).toBe(2000);
    expect(poll(state({ status: 'queued' }))).toBe(2000);
    expect(poll(state({ status: 'done' }))).toBe(false);
  });

  it.each([
    ['source', 'OpenAlex stopped answering. Start it again in a few minutes.'],
    ['timeout', 'The measurement took too long and stopped. Start it again.'],
    ['allowance', 'The day’s allowance ran out twice. Start it again tomorrow.'],
    ['stopped', 'The last measurement did not finish. Start it again.'],
    [null, 'The last measurement did not finish. Start it again.'],
  ] as const)('names why a run failed (%s)', (code, words) => {
    current = state({ status: 'failed', errorCode: code });
    const out = html();
    expect(out).toContain(words);
    expect(out).toContain('role="alert"');
  });
});
