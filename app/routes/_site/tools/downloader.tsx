import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { SocialTool } from '@/components/toolbox/social/SocialTool';

export const Route = createFileRoute('/_site/tools/downloader')({
  head: definePage({
    path: '/tools/downloader',
    title: 'X, Instagram and TikTok Downloader | RMH Studios',
    description:
      'Paste links to public X, Instagram and TikTok posts to save their videos and pictures, split carousels, convert or compress them, and put music over photos.',
  }),
  component: SocialTool,
});
