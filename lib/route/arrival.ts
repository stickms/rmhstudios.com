/**
 * THE ARRIVAL HANDOFF (owner, 2026-12-14: "the supernova animation buffers a bit or lags? i think the site nav
 * interrupts our animations [...] update the nav router [...] to accommodate these animations").
 *
 * A navigation does its own work as the next page lands: the orbit turn (lib/orbit-transition.ts) runs as a view
 * transition, the departure's swing is still clearing, and the sections a page defers (`DeferOnNavigate`) mount in a
 * follow-up commit. A page that opens with an entrance of its own (Explore's supernova) says so
 * (`staticData: { ownEntrance }`), and the orbit turn then stands aside: the old page goes under a layer of the new
 * one's first colour, the page is swapped beneath it, and the layer lifts as the entrance begins (lib/orbit-dusk.ts).
 *
 * The page side used to wait too: `whenArrived()` held the entrance until no transition was running and the browser had
 * an idle moment, so it would not stall on the main thread's commits. That wait was a mask, and it read as the page
 * having to load before its animation could play (owner, 2026-12-15: "remove this choppiness completely, not just
 * masking it"). An entrance that must not stall is drawn off the main thread instead (Explore's in a worker,
 * components/explore/nebula/engine.ts) and starts with the first frame the page is painted in.
 */

declare module '@tanstack/react-router' {
  interface StaticDataRouteOption {
    /**
     * Whether the page, at this search, plays an entrance of its own when it arrives, so the orbit turn does not also
     * swing it in.
     */
    ownEntrance?: (search: Record<string, unknown>) => boolean;
  }
}

export {};
