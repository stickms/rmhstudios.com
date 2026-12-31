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

- Pictures from another host (OAuth avatars, CDN addresses, emoji) need the guarded fetch of `claude/port-a-files`
  (`Host::remote` in `web-rs/crates/server/src/cards.rs`). Until then a card shows the initial, and no emoji.
- A picture cropped to a box is cropped at its middle. Node crops by saliency (`sharp`'s `attention`).
- A remote picture and a rendered card are kept in this process only; Node's emoji are also kept in Redis.
