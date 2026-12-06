import { beforeEach, describe, expect, it, vi } from 'vitest';

const findMany = vi.hoisted(() => vi.fn());
vi.mock('@/lib/prisma.server', () => ({ prisma: { blogPost: { findMany } } }));

import { getPostsByBusiness } from '@/lib/blog';

describe('getPostsByBusiness', () => {
  beforeEach(() => {
    findMany.mockReset();
    findMany.mockResolvedValue([]);
  });

  it('reads only live posts of the business, newest first', async () => {
    await getPostsByBusiness('rmh-pmc');
    expect(findMany).toHaveBeenCalledWith(
      expect.objectContaining({
        where: expect.objectContaining({ business: 'rmh-pmc', status: 'published' }),
        orderBy: { date: 'desc' },
      }),
    );
    // A scheduled post stays hidden until its time (publishedLogWhere).
    expect(findMany.mock.calls[0][0].where.publishedAt).toHaveProperty('lte');
    expect(findMany.mock.calls[0][0]).not.toHaveProperty('take');
  });

  it('passes the limit as take', async () => {
    await getPostsByBusiness('rmh-pmc', [], 3);
    expect(findMany.mock.calls[0][0].take).toBe(3);
  });

  it('selects only the requested fields', async () => {
    await getPostsByBusiness('rmh-pmc', ['slug', 'title']);
    const select = findMany.mock.calls[0][0].select;
    expect(select.slug).toBe(true);
    expect(select.title).toBe(true);
    expect(select.content).toBe(false);
  });
});
