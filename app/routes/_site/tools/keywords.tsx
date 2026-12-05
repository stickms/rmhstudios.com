import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { KeywordsTool } from '@/components/toolbox/keywords/KeywordsTool';

export const Route = createFileRoute('/_site/tools/keywords')({
  head: definePage({
    path: '/tools/keywords',
    title: "Keyword Density and Word Frequency | RMH Studios",
    description:
      "Count how often words and phrases appear in a text, with each one's share of the total.",
  }),
  component: KeywordsTool,
});
