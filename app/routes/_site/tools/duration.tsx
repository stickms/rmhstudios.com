import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { DurationTool } from '@/components/toolbox/duration/DurationTool';

export const Route = createFileRoute('/_site/tools/duration')({
  head: definePage({
    path: '/tools/duration',
    title: "ISO 8601 Duration Converter | RMH Studios",
    description:
      "Convert between ISO 8601 durations like PT1H30M and seconds, minutes, hours and days.",
  }),
  component: DurationTool,
});
