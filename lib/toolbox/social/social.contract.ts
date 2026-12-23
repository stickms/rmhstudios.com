/**
 * Contracts for the media downloader (`/tools/downloader`). Client-safe: types only.
 *
 * Both are open to signed-out visitors, like every tool. The page sends the post's link and nothing else; the media
 * addresses it gets back are this site's own, each signed for one file and an hour (`media-token.server.ts`).
 */
import { endpoint } from '@/lib/contract/endpoint';
import type { SocialPost } from './post';

/** What a public post holds. A failure's body has a `reason` (`SocialFailure`). */
export const socialPostApi = endpoint<{ body: { url: string }; res: SocialPost }>()({
  method: 'POST',
  path: '/api/toolbox/social',
});

/** One file of a post, streamed from the platform. `t` is the signed token out of the post's answer. */
export const socialMediaApi = endpoint<{ query: { t: string }; res: Blob }>()({
  method: 'GET',
  path: '/api/toolbox/social/media',
});
