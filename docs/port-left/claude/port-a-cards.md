# Left to do: share cards and documents (claude/port-a-cards)

## The bridge without React and TanStack

`scripts/web-rs/bridge.ts` reaches 37 modules that import React or TanStack. Its translations, catalog, card copy,
security headers and JSON-LD need neither. These stand in the way of dropping the two packages:

- **Which stylesheets a page has** is read from TanStack Start's route manifest (`stylesheets()`), keyed by the files
  under `app/routes/`. With the routes gone there is no manifest. Each page in `web-rs/crates/ui/src/pages/` has to name
  its sheets itself, and Vite to build those CSS entries. This is the largest piece, and it is work for the moment the
  routes go: until then React's order is the truth both editions must share.
- **Markup drawn by React components** with `renderToStaticMarkup`: `TitleArt`, the hubs' scenes, things and wordmarks,
  `SecurityBody`, the badge and pet art, `ItemPicture`, `ThemeMiniShell` (`bridge.ts`, `data.ts`). Each becomes a Rust
  view, or its output is committed as a file once the React original is deleted. Not before: two sources would drift.
- **`components/toolbox/tool-copy.ts`** keeps each tool's words beside its `lucide-react` icon. Split the icons off.
- Data modules under `components/` that have no React in them (roadmap, site history, credits, identities) move to
  `lib/` when their folders are deleted.

## Not done or not proven

- A remote picture and a rendered card are kept in this process only; Node's emoji are also kept in Redis.
- Remote pictures and emoji are wired to `safe_fetch` but not proven: the build machine's outbound TLS is intercepted.
- No route has a case in `testing/integration/rust-api/`; compared by eye with Node for a few kinds only.
- `/api/og/research/$kind/$id` (`lib/rmh-research/api/`) is Node's: it reads OpenAlex and the measured r-index.
- `/api/og/{med-school,deadlock-match,deadlock-player}` leave a missing thing to Node, since `Host::own` does not say
  why.
- The calendar files and `/api/embed/oembed` are also counted by the communities, messages and admin batches. Where one
  of those writes the same route, its copy answers.
