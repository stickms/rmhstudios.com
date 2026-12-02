import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { PomodoroTool } from '@/components/toolbox/pomodoro/PomodoroTool';

export const Route = createFileRoute('/_site/tools/pomodoro')({
  head: definePage({
    path: '/tools/pomodoro',
    title: "Pomodoro Timer | RMH Studios",
    description:
      "A Pomodoro focus timer with short and long breaks, adjustable lengths, a bell and the countdown in the tab title.",
  }),
  component: PomodoroTool,
});
