import type { FrontPage } from '@/lib/rmhladder/front-pages';
import { FaqPage } from './FaqPage';
import { HowItWorksPage } from './HowItWorksPage';
import { RungsPage } from './RungsPage';

/** The front page for a `FRONT_PAGES` slug. */
export function FrontPageView({ page }: { page: FrontPage }) {
  if (page === 'how-it-works') return <HowItWorksPage />;
  if (page === 'rungs') return <RungsPage />;
  return <FaqPage />;
}
