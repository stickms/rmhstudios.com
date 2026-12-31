# RMH Research in Rust: what is missing or unproven

- The room (`silo/Room.tsx`, `silo-scene.ts`) is not on the Rust pages: they are the flat document, as React's is
  without WebGL.
- The head's place and Previous / Next (`paper/StackNav.tsx`) and the foot's onward act are not drawn.
- Citations are formatted by React's own modules in a widget (`components/rmh-research/rust-cite.ts`), with the
  abstract's cue marks; not rewritten in Rust.
- Paper and search: the citing-works total of the citations index is not among the "Cited by" counts, and a kept paper's
  Resume page is not updated from the account while the page is open.
- `rr-and` and `rr-and-list` (joining names, React's `Intl.ListFormat`) are English only until translated.
- A research page whose answers are slow is not sent early: it is React's after the usual 6 seconds.
- The paper and search pages were looked at in Chromium as a visitor only: no member (Keep in the account, the shelf,
  neighbours, marks), no Night, Arabic or Firefox, and no comparison with React.
