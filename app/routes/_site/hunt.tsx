import { createFileRoute } from '@tanstack/react-router';
import { HuntPage } from '@/components/delight/HuntPage';
import { noindexHead } from '@/lib/seo';

export const Route = createFileRoute('/_site/hunt')({
  head: () => noindexHead('The hunt', 'Clues are hidden on pages across the site. Find one, work out the answer and enter it here.'),
  component: HuntPage,
});
