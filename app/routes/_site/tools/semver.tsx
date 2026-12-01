import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { SemverTool } from '@/components/toolbox/semver/SemverTool';

export const Route = createFileRoute('/_site/tools/semver')({
  head: definePage({
    path: '/tools/semver',
    title: "Semver Checker | RMH Studios",
    description:
      "Parse and compare semantic versions, test them against npm-style ranges and bump them.",
  }),
  component: SemverTool,
});
