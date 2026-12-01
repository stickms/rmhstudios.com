import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { UnicodeTool } from '@/components/toolbox/unicode/UnicodeTool';

export const Route = createFileRoute('/_site/tools/unicode')({
  head: definePage({
    path: '/tools/unicode',
    title: "Unicode Inspector | RMH Studios",
    description:
      "See the code points, UTF-8 and UTF-16 bytes of any text, find a character by code and normalise it.",
  }),
  component: UnicodeTool,
});
