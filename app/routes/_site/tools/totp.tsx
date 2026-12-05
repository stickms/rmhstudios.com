import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { TotpTool } from '@/components/toolbox/totp/TotpTool';

export const Route = createFileRoute('/_site/tools/totp')({
  head: definePage({
    path: '/tools/totp',
    title: "TOTP Code Generator | RMH Studios",
    description:
      "Generate time-based one-time passcodes from a Base32 secret, with a live countdown, to test two-factor setups.",
  }),
  component: TotpTool,
});
