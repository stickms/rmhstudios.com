import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { MarkdownTool } from '@/components/toolbox/markdown/MarkdownTool';

export const Route = createFileRoute('/_site/tools/markdown')({
  head: definePage({
    path: '/tools/markdown',
    title: "Markdown Previewer | RMH Studios",
    description:
      "Write Markdown and see it rendered as you type, with tables and task lists, then copy the HTML.",
  }),
  component: MarkdownTool,
});
