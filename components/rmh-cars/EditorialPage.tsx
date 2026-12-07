/** `/rmh-cars/$page`: one route record for the five editorial pages. */
import type { PageSlug } from '@/lib/rmh-cars/site';
import { FaresPage } from './FaresPage';
import { HeritagePage } from './HeritagePage';
import { OwnershipPage } from './OwnershipPage';
import { RidesharePage } from './RidesharePage';
import { SafetyPage } from './SafetyPage';

export function EditorialPage({ slug }: { slug: PageSlug }) {
  switch (slug) {
    case 'rideshare':
      return <RidesharePage />;
    case 'fares':
      return <FaresPage />;
    case 'safety':
      return <SafetyPage />;
    case 'ownership':
      return <OwnershipPage />;
    case 'heritage':
      return <HeritagePage />;
  }
}
