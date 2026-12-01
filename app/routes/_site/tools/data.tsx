import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { DataTool } from '@/components/toolbox/data/DataTool';

export const Route = createFileRoute('/_site/tools/data')({
  head: definePage({
    path: '/tools/data',
    title: "YAML, JSON and TOML Converter | RMH Studios",
    description:
      "Convert between YAML, JSON and TOML. Edit either side and the other follows.",
  }),
  component: DataTool,
});
