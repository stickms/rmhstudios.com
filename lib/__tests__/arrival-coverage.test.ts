/**
 * Content that arrives after the view has painted fades in (owner, 2026-11-14; docs/design-language.md section 7;
 * components/ui/arrive.tsx). This holds the two shapes a scan can see:
 *
 *  1. A `<Suspense>` with a visible fallback is a loading state the reader sees, so its content arrives. It is written
 *     `<ArrivalSuspense>`, which fades the content in when the fallback actually showed. A bare `<Suspense>` or
 *     `fallback={null}` is allowed: that is usually a lazy dialog or a chunk with its own motion, and where it is inline
 *     content the component owns its arrival (`useArrival`).
 *  2. A file that draws a skeleton is a file where content replaces it, so it says how that content arrives: it uses one
 *     of the arrival tools. A file that only DEFINES a placeholder rendered somewhere else is listed in
 *     {@link PLACEHOLDER_ONLY} with that place; the list is checked to stay true.
 *
 * What a scan cannot see (a spinner or "Loading…" text swapped for content, a list that grows) is the same rule; the
 * component's docs in arrive.tsx say which tool fits.
 */
import { globSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

/** Files that only define a placeholder; the content that replaces it arrives in the named file. */
const PLACEHOLDER_ONLY: Record<string, string> = {
  'components/shell/MarginListsReserve.tsx':
    "the margin lists' reserve, drawn from the first paint; it gives way to the lists' own copy of it without a fade (wrap={false}), and MarginLists' useArrival fades only the rows that replace it",
  'components/reading/ChallengeSkeleton.tsx':
    "the reading challenge's placeholder in My reading; ChallengePanel's useArrival fades only the goal that replaces it (the library page's LibraryChallenge draws its own and fades it the same way)",
  'components/ui/skeletons/UserRowSkeleton.tsx': 'a person row placeholder for dialog lists; each caller owns the swap',
  'components/feed/SearchHitRowSkeleton.tsx': 'search result placeholders; components/feed/ExploreColumn.tsx swaps them',
  'components/follows/FollowRowSkeleton.tsx': 'follow row placeholders; components/follows/FollowManager.tsx swaps them (useArrival there)',
  'components/profile/GuestbookSkeleton.tsx':
    "the guestbook's placeholder; GuestbookPanel's useArrival and the profile tab's ArrivalSuspense own the swap",
  'components/feed/InboxRowSkeleton.tsx':
    'inbox row placeholders; MessagesColumn and NotificationsColumn swap them (useArrival / useArrivingKeys there)',
  'components/feed/conversation/ThreadSkeleton.tsx':
    'message placeholders in a thread; ConversationView and GroupChatView swap them (useArrival there)',
  'components/feed/group-chat/GroupComposerPending.tsx':
    "the group composer's frame while the group loads; GroupChatView swaps the whole column (useArrival there)",
  'components/ui/skeleton.tsx': 'the primitive itself (SkeletonText draws Skeleton lines); each caller owns the swap',
  'components/rmhladder/ui/skeleton.tsx':
    "RMH Ladder's own copy of the primitive (its site uses no main-UI components); each caller owns the swap",
  'components/feed/FeedRowSkeleton.tsx': 'a home-feed row placeholder; components/feed/HomeFeed.tsx swaps it',
  'components/rmhcalculator/NotebookFallback.tsx':
    "the notebook's frame while its chunk loads; RmhCalculatorApp's ArrivalSuspense owns the swap",
  'components/ui/chart-skeleton.tsx': 'the bar chart and day heatmap placeholders; each caller owns the swap',
  'components/reading/admin/AdminListSkeleton.tsx':
    'reading admin list placeholders; the panels and their Suspense own the swap',
  'components/reading/HighlightRowsSkeleton.tsx':
    'highlight row placeholders; the panels and their Suspense own the swap',
  'components/reading/ReadingTimeSkeleton.tsx':
    'the reading time section placeholder; the section and its Suspense own the swap',
  'components/steam/LibraryHomePage.tsx':
    'the recents shelf placeholder, drawn only by the library pending page (components/steam/LibraryPending.tsx), which is the real page: nothing else in it arrives',
  'components/admin/AdminRowsSkeleton.tsx':
    'the admin rule-list and table-body placeholders; each admin list that draws one owns the swap (useArrival on its list)',
  'components/admin/MDXEditorPending.tsx':
    'the blog editor frame while its chunk loads; the two blog routes draw it as an ArrivalSuspense fallback, which owns the swap',
  'components/feed/RMHarkCardSkeleton.tsx':
    'post card placeholders; ProfilePostsPanel, ProfilePending and the other card lists swap them (useArrival there)',
  'components/feed/post-detail/PostSkeleton.tsx':
    'the post and reply placeholders; components/feed/PostDetail.tsx and post-detail/ReplyList.tsx swap them',
  'components/ui/skeletons/DirectoryItemSkeleton.tsx':
    'directory item placeholders; components/feed/CommunitiesSkeleton.tsx draws them and CommunitiesColumn swaps them',
  'components/steam/GamePagePending.tsx':
    'the library and Steam web pages pending views (route pendingComponents); the router swaps each for its page, whose hero and frame are the same',
  'components/steam/StorePage.tsx': 'StorePending, the route pendingComponent; the router swaps it for StorePage with the same frame',
  'components/steam/StoreTitleTop.tsx':
    "the store page's first screen, whose score waits only in StoreTitlePending (components/steam/GamePagePending.tsx), a route pendingComponent; the router swaps it for StoreTitlePage with the same screen",
  'components/steam/ArcadePage.tsx':
    'ArcadePending, the route pendingComponent; the router swaps it for ArcadePage with the same frame and the same challenges',
  'components/steam/HubPage.tsx': 'HubPending, the route pendingComponent; the router swaps it for HubPage with the same frame',
  'components/steam/CardMarketPage.tsx':
    'CardMarketPending, the route pendingComponent; the router swaps it for CardMarketPage with the same frame',
  'components/tournaments/TournamentLoading.tsx':
    'the tournament page while it loads; app/routes/_site/tournaments.$id.tsx swaps it (useArrival on the page body)',
  'components/wager/WagerCard.tsx':
    'WagerCardSkeleton, a wager row placeholder; components/compete/WagersSection.tsx and app/routes/_site/wager.$id.tsx swap it',
  'components/wallet/WalletPanelPending.tsx':
    "the wallet tabs' loading views; each panel (components/wallet/*Panel.tsx, components/today/WheelPanel.tsx, StakingCard) swaps its own with useArrival",
  'components/wallet/StatementFigures.tsx':
    'the statement frame with skeleton numbers; components/wallet/StatementPanel.tsx swaps them (useArrival, passed in as `arrival`)',
  'components/wallet/DailyShopPending.tsx':
    "the store's Daily tab before its data; components/wallet/DailyShopPanel.tsx swaps it (useArrival on each row's buttons)",
  'components/settings/SettingsPending.tsx':
    "the settings routes' pendingComponents; the router swaps each for its page, whose frame is the same",
  'components/daily-puzzles/PuzzleLoading.tsx':
    'a puzzle header and board placeholder; each *Game.tsx swaps it (an arrive-group wrapper)',
  'components/feed/CommunitiesSkeleton.tsx':
    'the communities placeholder; components/feed/CommunitiesColumn.tsx swaps it',
  'components/rmhcode/TokenSkeletons.tsx':
    "RMHCode's token panel placeholders; app/routes/rmhcode/index.tsx (ArrivalSuspense) and TokenGenerator (useArrival) swap them",
  'features/rmexchange/ui/skeletons.tsx':
    'the exchange data-cell placeholders; OrderBook, BottomPanel and Views swap them (useArrival)',
};

/**
 * Suspense boundaries inside a three.js scene graph (react-three-fiber): the fallback is a 3D placeholder and the content
 * is scene objects, so there is no DOM element to fade. The arrival there is the game's own rendering.
 */
const SCENE_GRAPH_SUSPENSE: Record<string, string> = {
  'components/kowloon-knockout/arena/Fighter.tsx': 'fighter model loading inside the arena scene',
};

/**
 * A fallback that is not a loading state: it repeats the content's own markup, so there is nothing to fade from. The
 * home composer's boundary is dehydrated when it reaches the browser, and React client-renders it over the server's row
 * after hydration; the fallback is that row's own HTML (components/feed/home-composer-server-row.ts), so the visitor
 * keeps seeing the same composer. Fading the real one in over it would blink an identical row (0.7 s on a slow phone).
 */
const FALLBACK_IS_THE_CONTENT: Record<string, string> = {
  'components/feed/HomeComposer.tsx': 'the fallback is the server-drawn composer row itself',
  'app/routes/slice-it/edit.$songId.tsx':
    "the fallback is EditorFrame, which ChartEditor itself draws while the song loads; the editor fades in after that (ChartEditor's useArrival)",
  'components/rmh-research/sheet-chrome.tsx':
    "the fallback is the sheet head's own link to the lobby, which StackNav draws again until it knows the place the sheet was taken from; RMH Research also imports nothing from components/ui (lib/rmh-research/__tests__/independence.test.ts)",
};

const ARRIVAL_TOOLS =
  /\b(useArrival|SkeletonSwap|ArrivalSuspense|useSuspenseArrival|useArrivingKeys|useStableListMotion|markRouteArrival|ARRIVE)\b|['"`]arrive(-group)?['"`]|\barrive-group\b/;

function sources(): string[] {
  return globSync('{app/routes,components,features}/**/*.tsx', {
    exclude: (f) => /node_modules|__tests__|\.test\.|routeTree\.gen/.test(String(f)),
  })
    .map(String)
    .filter((f) => f !== 'components/ui/arrive.tsx')
    .sort();
}

describe('arriving content fades in', () => {
  const files = sources();

  it('a Suspense with a visible fallback is an ArrivalSuspense', () => {
    const bad: string[] = [];
    for (const f of files) {
      if (f in SCENE_GRAPH_SUSPENSE || f in FALLBACK_IS_THE_CONTENT) continue;
      const src = readFileSync(f, 'utf8');
      for (const m of src.matchAll(/<(?:React\.)?Suspense\b([^>]*?)>/gs)) {
        const attrs = m[1] ?? '';
        if (/\bfallback=/.test(attrs) && !/\bfallback=\{\s*null\s*\}/.test(attrs)) {
          bad.push(`${f}:${src.slice(0, m.index).split('\n').length}`);
        }
      }
    }
    expect(
      bad,
      'Write <ArrivalSuspense fallback={…}> from @/components/ui/arrive: the content after a visible fallback fades in (M9).',
    ).toEqual([]);
  });

  it('a file that draws a skeleton says how the content after it arrives', () => {
    const bad = files.filter((f) => {
      if (f in PLACEHOLDER_ONLY) return false;
      const src = readFileSync(f, 'utf8');
      return /<\w*Skeleton\b/.test(src) && !ARRIVAL_TOOLS.test(src);
    });
    expect(
      bad,
      'Put useArrival(ready) on the root of what replaces the skeleton (or ArrivalSuspense / useArrivingKeys), from @/components/ui/arrive.',
    ).toEqual([]);
  });

  it('the scene-graph list stays true', () => {
    const stale = Object.keys(SCENE_GRAPH_SUSPENSE).filter(
      (f) => !files.includes(f) || !/<Suspense\b[^>]*\bfallback=\{(?!\s*null)/.test(readFileSync(f, 'utf8')),
    );
    expect(stale, 'Delete these entries: the file is gone or has no Suspense with a visible fallback.').toEqual([]);
  });

  it('the fallback-is-the-content list stays true', () => {
    const stale = Object.keys(FALLBACK_IS_THE_CONTENT).filter(
      (f) => !files.includes(f) || !/<Suspense\b[^>]*\bfallback=\{(?!\s*null)/.test(readFileSync(f, 'utf8')),
    );
    expect(stale, 'Delete these entries: the file is gone or has no Suspense with a visible fallback.').toEqual([]);
  });

  it('the placeholder-only list stays true', () => {
    const stale = Object.keys(PLACEHOLDER_ONLY).filter((f) => {
      if (!files.includes(f)) return true;
      const src = readFileSync(f, 'utf8');
      return !/<\w*Skeleton\b/.test(src) || ARRIVAL_TOOLS.test(src);
    });
    expect(stale, 'Delete these entries: the file is gone, draws no skeleton, or now owns an arrival.').toEqual([]);
  });
});
