import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { EscapeTool } from '@/components/toolbox/escape/EscapeTool';

export const Route = createFileRoute('/_site/tools/escape')({
  head: definePage({
    path: '/tools/escape',
    title: "String Escape and Unescape | RMH Studios",
    description:
      "Escape and unescape text for JSON, JavaScript, regular expressions, SQL, the shell, CSV and XML.",
  }),
  component: EscapeTool,
});
