import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { CronBuilderTool } from '@/components/toolbox/cron-builder/CronBuilderTool';

export const Route = createFileRoute('/_site/tools/cron-builder')({
  head: definePage({
    path: '/tools/cron-builder',
    title: "Cron Expression Builder | RMH Studios",
    description:
      "Build a cron expression from plain choices for each field and preview its next runs.",
  }),
  component: CronBuilderTool,
});
