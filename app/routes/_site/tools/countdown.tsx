import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { CountdownTool } from '@/components/toolbox/countdown/CountdownTool';

export const Route = createFileRoute('/_site/tools/countdown')({
  head: definePage({
    path: '/tools/countdown',
    title: "Countdown, Timer and Stopwatch | RMH Studios",
    description:
      "Count down to a date, run a timer that sounds when it ends, or time laps with a stopwatch.",
  }),
  component: CountdownTool,
});
