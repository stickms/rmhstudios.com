import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { PdfTool } from '@/components/toolbox/pdf/PdfTool';

export const Route = createFileRoute('/_site/tools/pdf')({
  head: definePage({
    path: '/tools/pdf',
    title: 'PDF Editor | RMH Studios',
    description: 'Change the text in a PDF or a scan, erase, sign, fill in forms and rearrange pages. It all happens in your browser and nothing is uploaded.',
  }),
  component: PdfTool,
});
