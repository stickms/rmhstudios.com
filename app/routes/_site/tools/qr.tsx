import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { QrTool } from '@/components/toolbox/qr/QrTool';

export const Route = createFileRoute('/_site/tools/qr')({
  head: definePage({
    path: '/tools/qr',
    title: "QR Code Generator | RMH Studios",
    description:
      "Make a QR code for a link, Wi-Fi login, contact or email in your browser, and download it as PNG or SVG.",
  }),
  component: QrTool,
});
