/** `/mjify`: turn any image into Marlon Jack. */
import { createFileRoute } from '@tanstack/react-router';
import { appRouteHead } from '@/lib/seo-catalog';
import MjifyApp from '@features/mjify/ui/MjifyApp';

export const Route = createFileRoute('/_site/mjify')({
  head: () => appRouteHead('mjify'),
  component: MjifyApp,
});
