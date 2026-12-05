import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { UrlTool } from '@/components/toolbox/url/UrlTool';

export const Route = createFileRoute('/_site/tools/url')({
  head: definePage({
    path: '/tools/url',
    title: "URL Parser and Query String Editor | RMH Studios",
    description:
      "Split a URL into its parts, edit query parameters as rows and copy the rebuilt URL.",
  }),
  component: UrlTool,
});
