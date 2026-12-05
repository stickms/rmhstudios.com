import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { JsonDiffTool } from '@/components/toolbox/json-diff/JsonDiffTool';

export const Route = createFileRoute('/_site/tools/json-diff')({
  head: definePage({
    path: '/tools/json-diff',
    title: "JSON Diff | RMH Studios",
    description:
      "Compare two JSON documents by structure and list every added, removed and changed value by path.",
  }),
  component: JsonDiffTool,
});
