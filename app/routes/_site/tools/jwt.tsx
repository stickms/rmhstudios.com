import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { JwtTool } from '@/components/toolbox/jwt/JwtTool';

export const Route = createFileRoute('/_site/tools/jwt')({
  head: definePage({
    path: '/tools/jwt',
    title: "JWT Decoder | RMH Studios",
    description:
      "Decode a JSON Web Token in your browser: algorithm, claims, and whether it has expired. It does not verify the signature.",
  }),
  component: JwtTool,
});
