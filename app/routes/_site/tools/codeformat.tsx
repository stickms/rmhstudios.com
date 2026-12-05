import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { CodeFormatTool } from '@/components/toolbox/codeformat/CodeFormatTool';

export const Route = createFileRoute('/_site/tools/codeformat')({
  head: definePage({
    path: '/tools/codeformat',
    title: "Code Beautifier and Minifier | RMH Studios",
    description:
      "Beautify or minify JavaScript, TypeScript, CSS, HTML and JSON in your browser.",
  }),
  component: CodeFormatTool,
});
