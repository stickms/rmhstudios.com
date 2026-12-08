/** Scoped styles for the timeline rail, nodes, and display type (Meniscus): ink type, one hairline rail; the current
 *  era is the ripple (an ink droplet in hairline rings), committed eras a filled droplet, aspirational ones open rings. No era colours
 *  and no glow: the page's one accent stays for links. Logical properties, so the rail mirrors in RTL. */
export function RoadmapStyles() {
  return (
    <style>{`
      .roadmap-year {
        color: var(--site-text);
        font-family: var(--site-font-display);
        font-weight: 600;
        letter-spacing: -0.02em;
        line-height: 1.1;
      }

      /* Each era is a self-contained render unit: ~30 of them, so skip layout
         + paint for off-screen eras. The reserved size keeps the scrollbar
         honest before an era is measured. content-visibility implies paint
         containment, which CLIPS anything outside the era's own box, so
         nothing here may reach past it: the node and its rings sit inside the
         start padding, and the gap between eras is the era's own bottom
         padding, so the rails of consecutive eras meet. */
      .roadmap-era {
        content-visibility: auto;
        contain-intrinsic-size: auto 320px;
        padding-block-end: 40px;
      }

      /* One hairline rail down the start of each era, so consecutive eras read as one line. */
      .roadmap-spine {
        position: absolute;
        inset-inline-start: 11px;
        inset-block: 0;
        inline-size: 1px;
        background: var(--lq-rule);
      }
      .roadmap-era:last-of-type .roadmap-spine {
        inset-block-end: auto;
        block-size: 20px;
      }

      /* A later era: an open ring on the rail, the ground inside it. */
      .roadmap-node {
        position: absolute;
        inset-inline-start: 4px;
        inset-block-start: 8px;
        inline-size: 15px;
        block-size: 15px;
        border-radius: 50%;
        background: var(--site-bg);
        box-shadow: inset 0 0 0 1px color-mix(in oklab, var(--site-text) 30%, transparent);
      }
      /* A committed era: a filled ink droplet on the rail. */
      .roadmap-era[data-era='committed'] .roadmap-node {
        background: radial-gradient(var(--site-text) 0 4px, var(--site-bg) 4.5px);
      }
      /* The current era: the ripple, an 8px ink droplet inside two hairline rings. */
      .roadmap-era:first-of-type .roadmap-node {
        inset-inline-start: 0;
        inset-block-start: 4px;
        inline-size: 23px;
        block-size: 23px;
        background: radial-gradient(var(--site-text) 0 3.5px, var(--site-bg) 4px 6.5px,
          color-mix(in oklab, var(--site-text) 20%, var(--site-bg)) 7px 7.5px, var(--site-bg) 8px 10.5px,
          color-mix(in oklab, var(--site-text) 10%, var(--site-bg)) 11px 11.5px, transparent 12px);
        box-shadow: none;
      }

      .roadmap-card { width: 100%; }
    `}</style>
  );
}
