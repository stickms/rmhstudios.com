import type { ModelSlug } from '@/lib/rmh-cars/site';

/** The lineage in date order, with the mark the rail shows. */
export const LINEAGE: readonly { slug: ModelSlug; mark: string }[] = [
  { slug: 'x', mark: '1600s' },
  { slug: 'black', mark: '1700s' },
  { slug: 'heli', mark: '1783' },
  { slug: 'bike', mark: '1817' },
  { slug: 'comfort', mark: '1838' },
  { slug: 'green', mark: '1897' },
  { slug: 'xl', mark: '1910s' },
];
