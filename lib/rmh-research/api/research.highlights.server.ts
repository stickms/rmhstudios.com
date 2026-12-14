import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { refusalBody } from '@/lib/errors/codes';
import {
  HIGHLIGHT_LIMITS,
  highlightCreateApi,
  highlightDeleteApi,
  highlightListApi,
  highlightUpdateApi,
} from '@/lib/rmh-research/highlights.contract';
import {
  createHighlight,
  deleteHighlight,
  listHighlights,
  updateHighlight,
} from '@/lib/rmh-research/highlights/highlights.server';
import {
  highlightCreateBody,
  highlightIdQuery,
  highlightListQuery,
  highlightUpdateBody,
} from '@/lib/rmh-research/highlights/schemas';
import { LIBRARY_LIMITS } from '@/lib/rmh-research/library.contract';
import { libraryJson, libraryRefusal, SOURCES_DOWN } from '@/lib/rmh-research/library/library.server';

/**
 * /api/research/highlights, for the signed-in member only. GET lists their highlights on one saved paper, POST marks a
 * passage (saving the paper first when it is not in their library), PATCH changes a note or tag, DELETE removes one.
 * Every query carries the member's id, which is the ownership check. All answer `private, no-store`.
 */
export const route = apiRoute('/api/research/highlights', {
  GET: implement(highlightListApi, { rateLimit: 'read', query: highlightListQuery }, async ({ userId, query }) =>
    libraryJson(highlightListApi, { items: await listHighlights(userId, query.work) }),
  ),
  POST: implement(highlightCreateApi, { rateLimit: 'write', body: highlightCreateBody }, async ({ userId, body }) => {
    const res = await createHighlight(userId, body);
    if (res.ok) return libraryJson(highlightCreateApi, { item: res.item, saved: res.saved });
    switch (res.reason) {
      case 'sources-down':
        return libraryRefusal(SOURCES_DOWN, 502);
      case 'not-found':
        return libraryRefusal(refusalBody('NOT_FOUND'), 404);
      case 'library-full':
        return libraryRefusal(refusalBody('QUOTA_EXCEEDED', { scope: 'research-library', limit: LIBRARY_LIMITS.papers }), 413);
      case 'paper-full':
        return libraryRefusal(
          refusalBody('QUOTA_EXCEEDED', { scope: 'research-highlights-paper', limit: HIGHLIGHT_LIMITS.perPaper }),
          413,
        );
      case 'member-full':
        return libraryRefusal(
          refusalBody('QUOTA_EXCEEDED', { scope: 'research-highlights', limit: HIGHLIGHT_LIMITS.perMember }),
          413,
        );
    }
  }),
  PATCH: implement(highlightUpdateApi, { rateLimit: 'write', body: highlightUpdateBody }, async ({ userId, body }) => {
    const item = await updateHighlight(userId, body);
    if (!item) return libraryRefusal(refusalBody('NOT_FOUND'), 404);
    return libraryJson(highlightUpdateApi, { item });
  }),
  DELETE: implement(highlightDeleteApi, { rateLimit: 'write', query: highlightIdQuery }, async ({ userId, query }) =>
    libraryJson(highlightDeleteApi, { removed: await deleteHighlight(userId, query.id) }),
  ),
});
