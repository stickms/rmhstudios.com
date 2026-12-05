import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { HttpStatusTool } from '@/components/toolbox/http-status/HttpStatusTool';

export const Route = createFileRoute('/_site/tools/http-status')({
  head: definePage({
    path: '/tools/http-status',
    title: "HTTP Status Code Reference | RMH Studios",
    description:
      "Search every HTTP status code by number, name or meaning, grouped by class.",
  }),
  component: HttpStatusTool,
});
