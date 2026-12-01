import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { LoremTool } from '@/components/toolbox/lorem/LoremTool';

export const Route = createFileRoute('/_site/tools/lorem')({
  head: definePage({
    path: '/tools/lorem',
    title: "Lorem Ipsum and Fake Data Generator | RMH Studios",
    description:
      "Generate placeholder text, or rows of fake names, emails, addresses and more as JSON or CSV.",
  }),
  component: LoremTool,
});
