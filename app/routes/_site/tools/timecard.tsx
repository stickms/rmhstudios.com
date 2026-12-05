import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { TimecardTool } from '@/components/toolbox/timecard/TimecardTool';

export const Route = createFileRoute('/_site/tools/timecard')({
  head: definePage({
    path: '/tools/timecard',
    title: "Time Card and Hours Calculator | RMH Studios",
    description:
      "Add up hours worked from start and end times and breaks, with overtime and pay.",
  }),
  component: TimecardTool,
});
