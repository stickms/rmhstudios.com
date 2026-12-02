import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { CipherTool } from '@/components/toolbox/ciphers/CipherTool';

export const Route = createFileRoute('/_site/tools/ciphers')({
  head: definePage({
    path: '/tools/ciphers',
    title: "Morse, NATO, ROT13 and Caesar Cipher | RMH Studios",
    description:
      "Encode and decode Morse code, ROT13 and Caesar shifts, Atbash and Vigen\u00e8re, and spell with the NATO alphabet.",
  }),
  component: CipherTool,
});
