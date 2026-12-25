import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { SocialTool } from '@/components/toolbox/social/SocialTool';

export const Route = createFileRoute('/_site/tools/downloader')({
  head: definePage({
    path: '/tools/downloader',
    title: 'YouTube, X, Instagram and TikTok Downloader | RMH Studios',
    description:
      'Paste links to public YouTube, X, Instagram and TikTok posts to save their videos, sound and pictures in the quality you choose, then convert, clip or shrink them.',
  }),
  component: SocialTool,
});
