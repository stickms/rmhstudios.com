import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { UserAgentTool } from '@/components/toolbox/user-agent/UserAgentTool';

export const Route = createFileRoute('/_site/tools/user-agent')({
  head: definePage({
    path: '/tools/user-agent',
    title: "User-Agent Parser and Browser Info | RMH Studios",
    description:
      "Read a User-Agent string, and see your own browser, screen, language and time zone.",
  }),
  component: UserAgentTool,
});
