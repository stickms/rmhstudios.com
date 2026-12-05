import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { ReadabilityTool } from '@/components/toolbox/readability/ReadabilityTool';

export const Route = createFileRoute('/_site/tools/readability')({
  head: definePage({
    path: '/tools/readability',
    title: "Readability Score Checker | RMH Studios",
    description:
      "Score English text with Flesch reading ease, Flesch-Kincaid, Gunning fog, SMOG and more.",
  }),
  component: ReadabilityTool,
});
