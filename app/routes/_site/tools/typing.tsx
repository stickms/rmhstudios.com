import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { TypingTool } from '@/components/toolbox/typing/TypingTool';

export const Route = createFileRoute('/_site/tools/typing')({
  head: definePage({
    path: '/tools/typing',
    title: "Typing Speed Test | RMH Studios",
    description:
      "Test your typing speed and accuracy on a passage or random words, with words per minute and mistakes.",
  }),
  component: TypingTool,
});
