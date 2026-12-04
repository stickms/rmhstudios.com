# 24 — The inbox and your collections in the flyover

Surface: the inbox list (`/messages`: notifications and conversations as lists; not an open conversation), saves
(`/saves`), a list (`/lists/$id`), history (`/history`), drafts (`/drafts`), the question-of-the-day archive (`/qotd`).
Wave 8 (slot C). Namespace `flyover-feed` (keys prefixed `inbox-`). Depends on 01–12, 06's pattern, 19, 21
(`VirtualPostList`'s overscan and `flyover` prop).

## User story

As a member going through my notifications, my conversations, my saved posts, my lists, my history and my drafts, I
want those lists to be the flyover too, grouped by day on the floor, so that my own corner of the site feels like the
rest of it — while an open conversation, where I type, stays the flat page it is.

## Requirements elicitation

- **What exists (verified):** `/messages` (`app/routes/_site/messages/index.tsx`) renders `InboxColumn`
  (`components/feed/InboxColumn.tsx`) with `NotificationsColumn` and `MessagesColumn` lists; `/messages/$conversationId`
  is a conversation (`ConversationView`, excluded); `/saves` renders `SavesHub` (`components/saves/SavesHub.tsx`);
  `/lists/$id` renders `ListDetailView` (`components/lists/ListDetailView.tsx`); `/history` renders `HistoryList`
  (`components/history/HistoryList.tsx`); `/drafts` renders `DraftsColumn` (`components/feed/DraftsColumn.tsx`);
  `/qotd` renders `QotdPage` (`components/posts-plus/QotdPage.tsx`, on `VirtualPostList`). Their rows are rows on rules
  (`border-b border-site-border`) or spine items; dates are `RelativeTime`.
- **Reference (traced):** the whole scene on these surfaces; F19/E5 bands adapted.
- **Owner decisions:** O-16-1 (phased surfaces: this is the inbox and collections family; conversations excluded with
  a reason), O-16-8.
- **Decisions:**
  - **Excluded:** an open conversation or group chat (bottom-anchored, a composer always in use; plan §Surfaces); the
    message-requests view (`/messages/requests`, a decision form).
  - **Bands:** 06's time bands for notifications, conversations (by last message), saves, history and drafts; a list's
    own sections if it has any, else time bands; the QOTD archive by month ("November 2026"), formatted with the site's
    date formatter after mount.
  - **Unread rows** keep their dot and weight (A2); the flyover adds nothing that marks read or unread (no new
    semantics).
  - **Markers:** a `FlyoverSurface kind="inbox"` around each inbox list's root, `kind="collection"` for saves, lists,
    history, drafts; `QotdPage` passes `flyover="collection"` to `VirtualPostList` (21's prop).

## Functional requirements

- FR-1 Markers on the six surfaces' list roots (attributes only, or the `FlyoverSurface` wrapper `div` where the list
  has no single root — a wrapper that adds no box styles; a render test proves the layout is unchanged); `data-fly-end`
  when a list has no more.
  The marker is present in every state the route renders, its loading skeleton or Suspense fallback included
  (V-25, plan §How a surface opts in); the render test checks the loading state too.
- FR-2 Flip the rows for `/messages` (the index only; the pattern must not match `/messages/$conversationId` or
  `/messages/requests`), `/saves`, `/lists/$id`, `/history`, `/drafts`, `/qotd` (owner `s16-24`).
- FR-3 Band sources for `inbox` and `collection` under `// s16-24 inbox-collections` in `lib/flyover/band-sources.ts`;
  the month bands for `/qotd` in `lib/flyover/bands/month-bands.ts`; labels in `components/flyover/labels-inbox.ts`
  (`inbox-band-month` uses the date formatter, not a template).
- FR-4 Browser cases and the `docs/flyover.md` section.

## Non-functional requirements

- **Excluded routes stay flat:** a test over `FLYOVER_SURFACES` proves no enabled pattern matches
  `/messages/abc` or `/messages/requests`; the browser case opens a conversation from the inbox and finds the engine
  stopped with no set-down (M8).
- **Setting Off:** pixel-identical to the base branch on every surface.
- **Accessibility:** a11y snapshots equal On and Off; unread state still announced as before.
- **Frame time:** a 200-notification inbox (seeded) p95 ≤ 16.7 ms at 1280, ≤ 20 ms at 390.

## Testing requirements

- Product suite `lib/flyover/__tests__/month-bands.product.test.ts`.
- `lib/flyover/__tests__/surfaces.test.ts`: the rows, owners and the exclusion matches.
- Render tests: each surface's markup carries its marker; the wrapper adds no class with layout.
- Browser (`--case inbox-collections`): each surface at 390 and 1280, Day and Night, `ar`, On and Off; open a
  conversation (flat, no transition); frame times; a11y snapshots.

## Acceptance criteria

- [ ] The inbox lists, saves, lists, history, drafts and the QOTD archive open in the flyover, grouped by time.
- [ ] An open conversation stays the flat page.
- [ ] Each page is pixel-identical to before with the setting Off.

## Out of scope

Conversations, settings and forms (excluded); articles (26).
