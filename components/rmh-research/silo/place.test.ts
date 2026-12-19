import { describe, expect, it } from 'vitest';
import { addressOf, classifyAddress, placeIdOf, rankOf, tripDir } from './place';

const R = '/rmh-research';

describe('placeIdOf: the canonical address of a place', () => {
  it('names the lobby, with a trailing slash, a hash or noise', () => {
    expect(placeIdOf(R)).toBe(R);
    expect(placeIdOf(`${R}/`)).toBe(R);
    expect(placeIdOf(R, '?utm_source=x&page=3')).toBe(R);
  });

  it('is null outside the microsite', () => {
    expect(placeIdOf('/settings')).toBeNull();
    expect(addressOf('/rmh-researchers')).toBeNull();
    expect(classifyAddress('/')).toBeNull();
  });

  it('treats /search without q as the lobby, and with q as its own place', () => {
    expect(placeIdOf(`${R}/search`)).toBe(R);
    expect(placeIdOf(`${R}/search`, '?kind=authors&sort=cited')).toBe(R);
    expect(placeIdOf(`${R}/search`, '?q=%20%20')).toBe(R);
    expect(placeIdOf(`${R}/search`, '?q=cats')).toBe(`${R}/search?q=cats`);
  });

  it('drops what does not change a results list, and keeps what does', () => {
    expect(placeIdOf(`${R}/search`, '?q=cats&kind=works&sort=relevance&source=all&page=1&utm=x&foo=1')).toBe(`${R}/search?q=cats`);
    expect(placeIdOf(`${R}/search`, '?q=%20cats%20%20dogs')).toBe(`${R}/search?q=cats+dogs`);
    expect(placeIdOf(`${R}/search`, '?sort=cited&q=cats&page=2&kind=authors')).toBe(`${R}/search?kind=authors&page=2&q=cats&sort=cited`);
    expect(placeIdOf(`${R}/search`, '?q=cats&drop=years,bogus,type&field=99')).toBe(`${R}/search?drop=years%2Ctype&q=cats`);
    // an object, as the router gives it, is the same as a string
    expect(placeIdOf(`${R}/search`, { q: 'cats', sort: 'cited', page: 2 })).toBe(placeIdOf(`${R}/search`, '?page=2&sort=cited&q=cats'));
    expect(placeIdOf(`${R}/search`, '?q=cats&oa=1')).not.toBe(placeIdOf(`${R}/search`, '?q=cats'));
  });

  it('names Fields, a field, the register and a researcher’s works as places', () => {
    expect(placeIdOf(`${R}/fields`)).toBe(`${R}/fields`);
    expect(placeIdOf(`${R}/fields/`)).toBe(`${R}/fields`);
    expect(placeIdOf(`${R}/fields/17`, '?x=1')).toBe(`${R}/fields/17`);
    expect(placeIdOf(`${R}/authors`)).toBe(`${R}/authors`);
    expect(placeIdOf(`${R}/authors`, '?field=17&page=1')).toBe(`${R}/authors?field=17`);
    expect(placeIdOf(`${R}/authors`, '?field=3')).toBe(`${R}/authors`);
    expect(placeIdOf(`${R}/authors/A123/works`)).toBe(`${R}/authors/A123/works`);
    expect(placeIdOf(`${R}/authors/A123/works`, '?page=2')).toBe(`${R}/authors/A123/works?page=2`);
  });

  it('separates /topics with a pick (a place, q ignored) from /topics without (the form leaf)', () => {
    expect(placeIdOf(`${R}/topics`)).toBeNull();
    expect(placeIdOf(`${R}/topics`, '?q=ants')).toBeNull();
    expect(placeIdOf(`${R}/topics`, '?pick=T123')).toBe(`${R}/topics?pick=T123`);
    expect(placeIdOf(`${R}/topics`, '?pick=T123&q=ants&page=1')).toBe(`${R}/topics?pick=T123`);
    expect(placeIdOf(`${R}/topics`, '?pick=T123,ants&order=newest&page=3')).toBe(`${R}/topics?order=newest&page=3&pick=T123%2Cants`);
    expect(placeIdOf(`${R}/topics`, '?pick=NOT%20VALID')).toBeNull();
    expect(addressOf(`${R}/topics`, '?q=ants')).toBe(`${R}/topics`);
  });

  it('names Reports, Free to read and the library as places, and their views as leaves', () => {
    expect(placeIdOf(`${R}/reports`)).toBe(`${R}/reports`);
    expect(placeIdOf(`${R}/reports/`)).toBe(`${R}/reports`);
    expect(placeIdOf(`${R}/read`)).toBe(`${R}/read`);
    expect(placeIdOf(`${R}/read`, '?own=1')).toBeNull();
    expect(addressOf(`${R}/read`, '?own=1')).toBe(`${R}/read?own=1`);
    expect(placeIdOf(`${R}/library`)).toBe(`${R}/library`);
    expect(placeIdOf(`${R}/library`, '?status=reading&tag=ants&zzz=1')).toBe(`${R}/library?status=reading&tag=ants`);
    expect(placeIdOf(`${R}/library`, '?status=bogus')).toBe(`${R}/library`);
    for (const view of ['connections', 'map', 'export']) {
      expect(placeIdOf(`${R}/library`, `?view=${view}`)).toBeNull();
      expect(addressOf(`${R}/library`, `?view=${view}&tag=x`)).toBe(`${R}/library?view=${view}`);
    }
  });

  it('is null for every leaf', () => {
    for (const path of [
      '/paper/W1',
      '/paper/doi/10.1000/x',
      '/authors/A123',
      '/read/W1',
      '/r-index',
      '/sources',
      '/psychology',
      '/credits',
      '/archive',
      '/reports/feature-leak',
      '/reports/optimization',
      '/nowhere',
      '/fields/17/extra',
    ]) {
      expect(placeIdOf(R + path), path).toBeNull();
      expect(classifyAddress(R + path)?.kind, path).toBe('leaf');
      expect(addressOf(R + path), path).toBe(R + path);
    }
  });

  it('is stable: the id of an id is the id', () => {
    for (const [path, q] of [[`${R}/search`, '?q=a b&sort=newest&page=4'], [`${R}/library`, '?tag=x'], [`${R}/topics`, '?pick=T1']] as const) {
      const id = placeIdOf(path, q)!;
      const [p, query] = id.split('?');
      expect(placeIdOf(p!, query)).toBe(id);
    }
  });
});

describe('rankOf and tripDir', () => {
  const rank = (path: string, q = '') => rankOf(addressOf(R + path, q)!);

  it('orders the ring: lobby, Fields, Researchers, Reports, Free to read, Library', () => {
    const order = [rankOf(R), rank('/fields'), rank('/authors'), rank('/reports'), rank('/read'), rank('/library')];
    for (let i = 1; i < order.length; i++) expect(tripDir(order[i - 1]!, order[i]!), String(i)).toBe(1);
    expect(order.map((r) => r[1])).toEqual([0, 0, 0, 0, 0, 0]);
  });

  it('is deeper going into a place and back going out', () => {
    expect(tripDir(rank('/fields'), rank('/fields/17'))).toBe(1);
    expect(tripDir(rank('/fields/17'), rank('/fields'))).toBe(-1);
    expect(tripDir(rank('/fields/17'), rank('/search', '?q=a&field=17'))).toBe(1);
    expect(tripDir(rank('/library'), rank('/search', '?q=a'))).toBe(1);
    expect(tripDir(rank('/search', '?q=a'), rankOf(R))).toBe(-1);
    expect(tripDir(rank('/authors'), rank('/authors/A1/works'))).toBe(1);
    expect(tripDir(rank('/library'), rank('/library', '?tag=x'))).toBe(1);
  });

  it('is 0 for a refill of the same rank, and the next results page is onward', () => {
    expect(tripDir(rank('/search', '?q=a'), rank('/search', '?q=a&sort=cited'))).toBe(0);
    expect(tripDir(rank('/search', '?q=a'), rank('/search', '?q=a&page=2'))).toBe(1);
    expect(tripDir(rank('/search', '?q=a&page=2'), rank('/search', '?q=a'))).toBe(-1);
    expect(tripDir(rankOf(R), rankOf(R))).toBe(0);
  });

  it('compares the section before the depth', () => {
    expect(tripDir([1, 5], [2, 0])).toBe(1);
    expect(tripDir([2, 0], [1, 5])).toBe(-1);
  });

  it('ranks a leaf deeper than every place of its section', () => {
    expect(tripDir(rank('/reports'), rank('/sources'))).toBe(1);
    expect(tripDir(rank('/sources'), rank('/reports'))).toBe(-1);
    expect(tripDir(rank('/authors/A1/works'), rank('/authors/A1'))).toBe(1);
  });
});
