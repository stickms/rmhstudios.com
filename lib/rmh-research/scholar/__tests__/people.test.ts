import { beforeEach, describe, expect, it, vi } from 'vitest';

const m = vi.hoisted(() => ({
  authorsAutocomplete: vi.fn(),
  authorRowsByIds: vi.fn(),
  authorRowSingle: vi.fn(),
  searchAuthorsPage: vi.fn(),
}));
vi.mock('../openalex.server', () => ({ ...m, rerankAuthorHits: (_q: string, hits: unknown[]) => hits }));
vi.mock('../net/budget.server', () => ({ budgetLevel: vi.fn(async () => ({ level: 'normal', until: null, share: 1 })) }));

import { findResearchers } from '../search/people.server';

const person = (id: string) => ({ id, name: id, orcid: null, institution: null, works: 1, citations: 1, h: null, fields: [], topTopics: [] });
const hit = (id: string) => ({ id, name: id, hint: null, works: 1, citations: 1 });

beforeEach(() => Object.values(m).forEach((f) => f.mockReset()));

describe('researcher search paging', () => {
  it('starts page 2 at the fuller search’s first result, without the people page 1 showed', async () => {
    const q = `ada ${Date.now()}`;
    const top = Array.from({ length: 10 }, (_, i) => `A${i + 1}`);
    m.authorsAutocomplete.mockResolvedValue(top.map(hit));
    m.authorRowsByIds.mockResolvedValue(new Map(top.map((id) => [id, person(id)])));
    m.searchAuthorsPage.mockResolvedValue({ total: 45, rows: ['A1', 'A2', 'A11', 'A12'].map(person) });
    const res = await findResearchers({ q, page: 2, field: null });
    expect(m.searchAuthorsPage).toHaveBeenCalledWith(q, 1, null);
    expect(res.results.map((r) => r.id)).toEqual(['A11', 'A12']);
    expect(res.hasMore).toBe(true);
  });
});
