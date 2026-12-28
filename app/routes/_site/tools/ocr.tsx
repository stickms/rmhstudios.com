import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { OcrTool } from '@/components/toolbox/ocr/OcrTool';

export const Route = createFileRoute('/_site/tools/ocr')({
  head: definePage({
    path: '/tools/ocr',
    title: 'Image to Text (OCR) | RMH Studios',
    description: 'Copy the text out of a photo, scan, screenshot or PDF, in 12 languages. It is read in your browser and nothing is uploaded.',
  }),
  component: OcrTool,
});
