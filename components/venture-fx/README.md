# venture-fx: the venture microsites' effects kit

The ten reference effects of the venture microsite program
([design record](../../docs/superpowers/specs/2026-12-06-venture-microsites-hyperbaroque-design.md)) as mechanics
only. Each site supplies its own look through props, its own CSS and the `--vfx-*` custom properties. Nothing here
carries a palette, a typeface or ornament.

## Rules every export keeps

- **SSR-safe.** Server HTML is a designed static fallback that holds all of the content, readable without JS. The
  first client render matches it. Effects arm after hydration.
- **Lazy.** three.js is reached only through `import()` inside `webgl/*.ts`. The import starts when the section comes
  near the viewport (`webgl/mount.ts`). GSAP and the components' own code are in the route chunk that imports them,
  never in the site-wide entry.
- **Frame loops pause** off screen and in a hidden tab. WebGL loops also rest when the effect does. GSAP-driven
  effects run on ScrollTrigger or one-shot timelines.
- **Reduced motion** (`prefers-reduced-motion: reduce`): no pins, scrubs or autoplay, and nothing left hidden. Each
  export says what it shows instead. **No WebGL, a failed picture or a lost context** leaves the fallback in place.
- **Cleanup on unmount.** Every tween, ScrollTrigger, listener and observer is removed. WebGL disposes every GPU
  resource and forces the context loss.
- **RTL.** Logical CSS properties throughout. Direction-dependent motion (wipes, waves, ring order, flip direction,
  zig-zags) mirrors under `dir="rtl"`.
- **Touch.** Every pointer interaction works with a finger. Vertical page scroll is never taken except when a finger
  lands on a throwable object.
- **No strings of its own.** Every visible or accessible label is a prop, so the site translates it (`t('key',
  { defaultValue })` in its own `c-<site>` namespace).

## Setup

Link the stylesheet from the site's layout route, next to the site's own sheet:

```tsx
import vfxCss from '@/components/venture-fx/venture-fx.css?url';
// head: () => ({ links: [{ rel: 'stylesheet', href: vfxCss }, { rel: 'stylesheet', href: siteCss }] })
```

Import from the barrel (`@/components/venture-fx`) or a single file (`@/components/venture-fx/Tunnel`). Pictures
used by WebGL effects (`LiquidReveal`, `Disintegrate`, `MomentumField` textures) must be same-origin, for example
under `public/`. Colour props for shaders accept `#rgb[a]`, `#rrggbb[aa]` and `rgb()`/`rgba()`. Named colours and
`var()` are not accepted, because the colour goes to the GPU, not to CSS.

## Exports

### `LiquidReveal` (landonorris.com liquid cursor)

```ts
{ base: string; reveal: string; alt: string; radius?: number /* 0.085 of height */; decay?: number /* 1.2 s */;
  tint?: string; tintStrength?: number /* 0.6 */; drift?: boolean /* true */; children?: ReactNode;
  className?; style? }
```

A decaying fluid trail under the pointer uncovers `reveal` over `base`. `tint` washes the band where the two meet.
A finger leads the trail while it is down. With no pointer leading it, the trail drifts on a slow path, unless
`drift={false}`, in which case the loop rests once the trail has faded.
**Fallback:** `base` as a plain `<img alt>` with `children` on top. Size the root with `className`/`style`; the
default is `min-height: var(--vfx-liquid-min, 60svh)`.

```tsx
<LiquidReveal base="/images/capital/marble.jpg" reveal="/images/capital/ledger.jpg" alt="" tint="#c9a24a"
  className="cap-hero">
  <h1>{t('hero.title', { defaultValue: 'Patient capital' })}</h1>
</LiquidReveal>
```

### `Flythrough` + `FlythroughSection` (shopify.com/editions 3D page flythrough)

```ts
Flythrough: { children; enterLabel: string; exitLabel: string; navLabel: string;
  renderToggle?: ({ on, toggle }) => ReactNode; depth?: number /* 1400 px */; spread?: number /* 260 px */;
  perSection?: number /* 0.9 screens */; defaultOn?: boolean; onToggle?: (on) => void;
  className?; toggleClassName?; style? }
FlythroughSection: { label: string; children; id?; className?; style? }
```

The toggle (a button with `aria-pressed`, or your own from `renderToggle`) lays the sections out in CSS 3D, hung
one behind another and zig-zagging. The camera flies through them on native scroll and holds square in front of
each section. In 3D, each section's content is `inert`. A list of section buttons (`navLabel`) stays reachable.
Choosing a section, clicking a plane or pressing Escape returns to the flat page at that section. Give each
`FlythroughSection` the site's own background, because planes float on the stage. Every ancestor must keep
`overflow` visible, as for any sticky element. Style the toggle and list with `.vfx-fly-toggle` and
`.vfx-fly-nav button`. Tune with `--vfx-fly-perspective`, `--vfx-fly-plane-w`, `--vfx-fly-plane-h`,
`--vfx-fly-bar-top`, `--vfx-fly-bar-inset` and `--vfx-fly-nav-top`.
**Fallback (SSR, no JS, reduced motion):** an ordinary page and no toggle.

```tsx
<Flythrough enterLabel={t('fly.on', { defaultValue: 'Fly the nave' })}
  exitLabel={t('fly.off', { defaultValue: 'Back to the page' })} navLabel={t('fly.nav', { defaultValue: 'Bays' })}>
  <FlythroughSection label={t('bay.power', { defaultValue: 'Power' })} className="dc-bay">…</FlythroughSection>
  <FlythroughSection label={t('bay.cooling', { defaultValue: 'Cooling' })} className="dc-bay">…</FlythroughSection>
</Flythrough>
```

### `MomentumField` (lusion.co object click momentum)

```ts
{ bodies: { shape: 'sphere'|'box'|'torus'|'torusKnot'|'icosahedron'|'octahedron'|'dodecahedron'|'tetrahedron'|
    'cylinder'|'cone'|'capsule'; color: string; texture?: string; size?: number /* 0.16 */; metalness?: number;
    roughness?: number; clearcoat?: number; label?: string; href?: string }[];
  label: string; gravity?: number /* 0 float, 1 fall */; tether?: number; bounciness?: number /* 0.62 */;
  drag?: number /* 1.1 */; float?: number /* 0 */; pointerForce?: boolean /* true */;
  lights?: { sky?, ground?, key?: string; intensity?: number }; environment?: boolean /* true */; seed?: number;
  onBodyTap?: (index, body) => void; fallback?: ReactNode; children?: ReactNode; className?; style? }
```

three.js objects, with a small rigid-body step in `webgl/momentum-math.ts` (spheres for collision, impulses with
spin, restitution, friction, sleeping) and no physics dependency. Click or tap an object to strike it: it spins away
and `onBodyTap` fires, or the page goes to its `href`. Drag an object and throw it, and it carries the hand's
velocity. Tap empty space to send out a ripple. A fine pointer shoves whatever it passes (`pointerForce`). Floating
objects are tethered home, so the composition re-forms. With `gravity` they fall and pile up. Gilt and brass need
`metalness` near 1 with the default `environment`. A finger that lands on an object holds the page still; anywhere
else the page scrolls. The loop rests when everything is asleep, unless `float` is set.
**Fallback:** `fallback` (for example a still render or an SVG). Without one, bodies that have a `label` are listed
as chips (`.vfx-mom-legend li`, coloured by `--vfx-mom-c`). When the field is live, that list remains for assistive
technology only. The default size is `min-height: var(--vfx-mom-min, 70svh)`. Only links and buttons inside
`children` take the pointer.

```tsx
<MomentumField label={t('jewels', { defaultValue: 'The treasury, to handle' })} className="cap-treasury"
  bodies={[{ shape: 'dodecahedron', color: '#9b111e', metalness: 0.3, roughness: 0.15, label: 'Ruby' },
           { shape: 'torus', color: '#c9a24a', metalness: 1, roughness: 0.25, label: 'Gold' }]} />
```

### `Disintegrate` (igloo.inc particle disintegration)

```ts
{ chapters: { id: string; image: string; alt: string; content: ReactNode }[];  // two or more
  background?: string /* #000 */; aspect?: number /* 16/9 */; density?: number /* 1 */; size?: number;
  scatter?: number; align?: 'center'|'end' /* end */; renderStill?: (chapter) => ReactNode;
  className?; copyClassName?; style? }
```

A sticky full-screen particle picture breaks up and re-forms as the next chapter's picture while the chapters' copy
scrolls over it. Each chapter fills one screen. The wave runs from the inline start. `align="end"` pushes the picture
toward the inline end on wide screens, leaving room for copy, by no more than the picture overhangs the frame (a
picture as wide as the screen does not move). Give the copy a legible panel with `copyClassName`.
**Fallback:** each chapter's picture (or `renderStill(chapter)`, for example a `ClipReveal`) above its copy.

### `Genie` (synchronized.studio genie scroll)

```ts
{ children; enter?: boolean /* true */; leave?: boolean /* true */; origin?: number /* 0.5 from inline start */;
  neck?: number /* 0.08 */; slices?: number /* 16, 10 on phones */; enterEnd?: string /* 'top 45%' */;
  className?; style? }
```

Scrubbed by scroll. The element pours out of a point below the viewport as it enters and is sucked into a point
above as it leaves, like the macOS genie effect. While it warps, `slices` copies of it are laid over it. The copies
are inert, `aria-hidden` and stripped of ids, and each is clipped to a band and transformed by `genie-math.ts`. The
real content is hidden only visually and keeps its accessibility. Use it on static content such as cards, pictures
and headings, because copies do not carry live state like a playing video or a canvas.
**Fallback:** the content, flat.

### `Flip3D` (manayerbamate.com 3D product flip)

```ts
{ front: ReactNode; back: ReactNode; trigger?: 'hover'|'scroll'|'manual' /* hover */; flipped?: boolean;
  axis?: 'x'|'y' /* y */; depth?: number /* 80 px lift */; duration?: number /* 0.95 s */; label?: string;
  className?; style? }
```

A weighty turn: the card lifts toward the viewer, overshoots slightly (`back.out`) and settles. `hover` turns the
card on mouse hover, on tap, and on keyboard focus. With focus, it turns to whichever face holds the focus. A card
with no focusable content becomes focusable itself (`label`), and Enter or Space turns it. `scroll` scrubs the turn
as the card crosses the screen. `manual` follows `flipped`. The lift is published as `--vfx-flip-lift` (0..1) so a
site can drive a shadow or a glint from it. Faces stack in one grid cell, so give the root a size or let the larger
face set it.
**Fallback:** server HTML shows the front, and a hover card turns in pure CSS before hydration. With no JS or with
reduced motion, both faces stand one after the other, flat (`--vfx-flip-gap`).

### `Tunnel` (joshpuckett.me hyperspace tunnel)

```ts
{ children: ReactNode; colors?: [body, accent, highlight] /* cool, orange, warm white */;
  background?: string /* #000 */; blend?: 'add'|'normal'; density?: number /* 1 */; length?: number /* 2.5 */;
  className?; style? }
```

The foot of the page. The band becomes `length` screens tall and holds a sticky stage. Streaks in your three
colours rush toward the viewer, then fade as the closing copy (`children`) comes up. Use `blend="normal"` on a
light ground. Copy that receives focus shows itself at once.
**Fallback:** `children` as plain content. Also set `background` as the section's CSS background.

### `ClipReveal` (metalab.com clip-path reveal)

```ts
{ children; shape?: 'inset'|'circle'|'diamond'|'wipe'|'blinds'|{ from: string; to: string; fromRtl?: string };
  duration?: number /* 0.9 */; delay?: number; ease?: string /* power4.inOut */; scrub?: boolean;
  zoom?: number /* 1.12; 1 = off */; fill?: boolean; className?; style? }
```

Opens through an animated `clip-path`, never a fade. It plays once on entering, or with `scrub` it is tied to
scroll. `wipe` opens from the inline start. A custom shape needs `from` and `to` with the same function and the same
number of points. `fill` places it over its parent, for hero backgrounds. `clipFor(shape)` returns the pair.
**Fallback:** before hydration the stylesheet already closes it, with no flash, and opens it after 3 s if the script
never runs. With no JS or reduced motion, the children are shown whole.

### `Cylinder` (outpacestudios.com cylinder carousel)

```ts
<T>{ items: readonly T[]; renderItem: (item, i) => ReactNode; getKey?: (item, i) => string; label: string;
  radius?: number; gap?: number /* 28 */; drift?: number /* 5 deg/s; 0 = still */;
  onFrontChange?: (i) => void; className?; listClassName?; faceClassName?; style? }
```

Items stand on a CSS 3D ring. A horizontal drag or wheel turns it with inertia and it snaps to a face. Vertical
gestures stay with the page. Hovering settles the ring. Keyboard focus brings a face round, and ArrowLeft/ArrowRight
(mirrored in RTL) step between faces and move focus. The front face gets `data-front="true"`. Size it with
`--vfx-cyl-w`, `--vfx-cyl-h` and `--vfx-cyl-perspective` on `className`. It needs three or more items. The root
clips horizontally (`overflow-x: clip`) so the side faces never widen the page; for side faces that run to the screen
edge, give the Cylinder a full-width box and pad the faces instead.
**Fallback:** a plain `<ul>` (style it with `listClassName`).

### `AgenticBuild` (saai.pro / Swarm agentic build)

```ts
{ agents: { name: string; color: string; ink?: string }[]; children: ReactNode /* parts marked data-fx-build */;
  maxDuration?: number /* 5 s */; start?: string /* 'top 72%' */; className?; style? }
```

Labelled cursors fly in from every side, each assigned pieces (`data-fx-build=""`, or `data-fx-build="<agent
name>"` to choose the agent). A cursor presses, drags from the piece's inline-start corner and the piece opens
behind the drag inside a dashed selection in the agent's colour. When the swarm is done, the cursors fly out. Focus
that moves into an unbuilt piece finishes the build at once. Tune the tag with `--vfx-build-tag-font` and
`--vfx-build-tag-radius`.
**Fallback:** the finished section with no cursors. Before hydration the pieces are hidden by CSS, which shows them
after 3 s if the script never runs.

```tsx
<AgenticBuild agents={[{ name: 'Curator', color: '#7a1f2b' }, { name: 'Engraver', color: '#2b4a7a' }]}>
  <h2 data-fx-build="">…</h2><figure data-fx-build="Engraver">…</figure><p data-fx-build="">…</p>
</AgenticBuild>
```

### Hooks and helpers

- `useGsapScope(setup: ({ gsap, ScrollTrigger, reduced }) => void | cleanup, deps)`: runs `setup` in a
  `gsap.context` scoped to the returned ref, as a layout effect on the client, and reverts it on unmount. Use it for a
  site's own pins and scrubs.
- `useNearViewport(ref, { rootMargin?: '300px 0px', live?: false }) => boolean`: becomes true when the element
  comes near the viewport, for starting your own lazy imports.
- `useReducedMotion() => boolean | null`: `null` until hydrated. Also `prefersReducedMotion()`, `hasFinePointer()`
  and `isRtl(el)`.
- `useWebglEffect({ host, watch?, container?, load, params, enabled?, resetKey?, rootMargin?, className?, onFallback?,
  handle? }) => 'idle'|'live'|'fallback'`: mounts your own lazy WebGL effect (a module that exports
  `create(ctx) => WebglEffect`; see `webgl/mount.ts`) with the same guarantees.
- `gsap`, `ScrollTrigger`: registered once. `parseColor`, `parseRgb`: CSS colour to 0..1 channels.

## Tests

`__tests__/` covers the pure maths (cylinder snapping, genie slice transforms, momentum integration, collisions and
sleep, particle sampling, flythrough camera, build choreography, colour parsing) and each component's server render.
Run them with `pnpm test components/venture-fx`.
