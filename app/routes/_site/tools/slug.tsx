import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { SlugTool } from '@/components/toolbox/slug/SlugTool';

export const Route = createFileRoute('/_site/tools/slug')({
  head: definePage({
    path: '/tools/slug',
    title: "Slug Generator and Title Case Converter | RMH Studios",
    description:
      "Turn text into clean URL slugs, or convert it to headline-style title case or sentence case.",
  }),
  component: SlugTool,
});
