import { expect, it } from 'vitest';
import { CAMPUS_IDS } from '../campus-ids';
import { datacenterSitemapRoutes } from '../sitemap';

it('lists one page per campus', () => {
  expect(datacenterSitemapRoutes().map((r) => r.loc)).toEqual(
    CAMPUS_IDS.map((id) => `/rmh-datacenter/facilities/${id}`),
  );
});
