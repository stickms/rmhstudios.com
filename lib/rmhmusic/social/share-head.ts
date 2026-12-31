/**
 * The head of a shared result's page, `/rmhmusic/r/$token`, from what the link shows. React's route calls it with the
 * result its loader read, and `scripts/web-rs/play.ts` with stand-ins, to make the head the Rust server fills for each
 * link (`web-rs/crates/server/src/share.rs`), so that a link unfurls the same whichever server draws the page.
 *
 * A capability link: `noindex, nofollow`. A link that is gone, for any reason, has the app's catalogue card and words,
 * never the old result.
 */
import { buildMeta, ogCardPath } from '@/lib/seo';
import type { SharedResultView } from './share.contract';

const NOINDEX = {
  name: 'robots',
  content: 'noindex, nofollow',
};

export function sharedResultHead(token: string, view: SharedResultView | null | undefined) {
  if (!view || view.state !== 'live') {
    return [
      ...buildMeta({
        title: 'A shared result | RMH Music',
        description: 'This result is no longer shared. RMH Music teaches reading music and playing it.',
        path: '/rmhmusic',
        image: '/images/og/rmhmusic.png',
        imageAlt: 'The RMH Music wordmark on hand-ruled manuscript paper.',
      }),
      NOINDEX,
    ];
  }
  const lines = view.lines;
  const who = view.name ?? 'A learner';
  return [
    ...buildMeta({
      title: `${lines.title}: ${lines.lead} | RMH Music`,
      description: `${who} shared a result from RMH Music. ${[lines.subtitle, lines.stars].filter(Boolean).join(' · ')}.`,
      path: `/rmhmusic/r/${token}`,
      image: ogCardPath('music', token),
      imageAlt: `RMH Music: ${lines.lead}, ${lines.title}.`,
    }),
    NOINDEX,
  ];
}
