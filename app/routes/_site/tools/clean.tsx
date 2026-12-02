import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { CleanTool } from '@/components/toolbox/clean/CleanTool';

export const Route = createFileRoute('/_site/tools/clean')({
  head: definePage({
    path: '/tools/clean',
    title: "Text Cleaner: Sort, Dedupe and Replace | RMH Studios",
    description:
      "Trim, sort and deduplicate lines, remove blanks, find and replace, add prefixes and number lines.",
  }),
  component: CleanTool,
});
