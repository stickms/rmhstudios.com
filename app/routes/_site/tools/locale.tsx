import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { LocaleTool } from '@/components/toolbox/locale/LocaleTool';

export const Route = createFileRoute('/_site/tools/locale')({
  head: definePage({
    path: '/tools/locale',
    title: "Number and Date Locale Formatter | RMH Studios",
    description:
      "See how a number, currency, date, list or plural reads in 25 locales, using your browser's Intl.",
  }),
  component: LocaleTool,
});
