<!--
  GENERATED FILE — do not edit by hand.
  Source: app/routes/, lib/catalog.
  Regenerate with `pnpm docs:site`.
-->

# Page routes: E

Routes whose URL starts with `e`. See the [page inventory](../pages.md) for how to read the columns.

## Site shell

Standard pages, rendered inside the sidebar shell.

| URL | Title | Access | Source |
| --- | ----- | ------ | ------ |
| `/emoji-packs` | Emoji & sticker packs | public | `app/routes/_site/emoji-packs.tsx` |
| `/exchange` | — | public | `app/routes/_site/exchange.index.tsx` |
| `/exchange/:id` | — | public | `app/routes/_site/exchange.$id.tsx` |
| `/explore` | Explore | public | `app/routes/_site/explore.tsx` |

## Full-screen

Games, apps and standalone pages that intentionally render without the site shell.

| URL | Title | Access | Source |
| --- | ----- | ------ | ------ |
| `/elections` | redirects to `/elections/$section` | public | `app/routes/elections/index.tsx` |
| `/elections/:section` | Not found \| RMH Elections | public | `app/routes/elections/$section.tsx` |
| `/embed/post/:id` | — | public | `app/routes/embed.post.$id.tsx` |
| `/embed/replay/:id` | — | public | `app/routes/embed.replay.$id.tsx` |
