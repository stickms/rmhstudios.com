import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { RegexTool } from '@/components/toolbox/regex/RegexTool';

export const Route = createFileRoute('/_site/tools/regex')({
  head: definePage({
    path: '/tools/regex',
    title: 'Regex Builder and Tester (JavaScript) | RMH Studios',
    description:
      'Build a JavaScript regular expression from pieces, examples or a description, then test it with highlighted matches and groups, read a plain-English explanation and copy it as code.',
  }),
  component: RegexTool,
});
