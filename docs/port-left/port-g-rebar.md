# Left over from claude/port-g-rebar

- Rebar, TypeScript fault (matched, not mended): booking the same table twice answers 500 "The book is not answering" instead of "already booked" (`lib/rebar-rutabaga/booking.server.ts` misses the unique violation).
- Rebar: the moving shapes and the home panorama draw on the main thread where React uses workers (about 10 to 15% at rest without a GPU; long tasks in the home page's first 20 s).
- Rebar: no control-by-control check in Firefox or against React after the browser mends; splash peel-off on arrival is not ported.
- Cars and Fashion: not tried with real touch, Safari or a real GPU.
- Shares, TypeScript faults (matched): users and posts sitemaps list accounts pending deletion; posts sitemap and tag and user feeds include site-banned members' posts.
- Shares: not run end to end behind a full build, nor in the Docker image.
- Studio: not compared by hand control by control; touch, keys on the sliders beyond End, the ripple, the context-lost notice, Firefox, 390px and Arabic are not looked at.
- Studio: the stage's GPU tier is by pointer kind alone (no GPU name read), and it stays blank until the script is in (React's "Preparing the fitting room…" line is left out).
- Studio: under the Still motion setting the throw, the poke and the eased turn are off (React's `useReducedMotion` is always false).
- Brand pages: a page with nothing to ask is kept by its path alone, so one that reads its query must say `asks` (Studio `?look=` and Appointments `?salon=` now do; `crates/server/src/document.rs` `kept`).
