# RMH PMC: the award pass — design

Status: draft for the owner's approval. Builds on the redesign merged in PR 2053.

## Why

The microsite works, but it does not yet feel expensive. Two things hold it back:

1. **Repeated pictures.** There are 11 stills and 7 videos for about 34 picture slots, so the same photo turns up on
   several pages (Intelligence and Influence share the control room; "breaching into orange smoke" is on home,
   Maritime and No Reservations).
2. **Generic motion.** Most motion is fade-and-rise on scroll, which is the default every generated site uses.

The owner's bar, in their words: the site should feel "modern, expensive", "creative", "almost like a design award
submission", and must not "look like AI slop". The pictures may be AI-generated; the *design* must not read as
templated.

## Goals

- Every picture slot on the microsite shows its own picture. "Almost no repeats": a picture appears in at most one
  slot, except the shared article fallback.
- One art-directed look across all pictures, so the set reads as one shoot, not a stock grab-bag.
- A handful of signature motion moments, each built properly, drawn from the owner's reference reel. The owner left the
  choice of effects to the builder ("use whichever ones you think will best integrate").
- Everything still renders in the server HTML; motion is added on top.

## Non-goals

- New pages, new copy or a new information architecture. Pages, routes and words stay as merged.
- Changing the main RMH Studios site.
- Using all ten reference effects. Ten effects on one site is a showreel, not a design.

## Anti-goals (failure even if it "works")

- Fade-up on every section, identical card grids, gradient washes, glow: the template look.
- An effect that makes the page slow on a phone or janky on scroll.
- Anything that grows the site-wide entry bundle: all heavy motion code must be a lazy chunk on PMC routes only.
- Pictures that look like obvious AI output: plastic skin, mangled hands, garbled insignia or text, symmetric
  "poster" compositions.

## Pictures

### Source

Owner's rule: a mix of real free stock photos and AI pictures, **at most 10 AI pictures**.

- **AI (10):** the slots stock photography cannot show — Influence, Information Operations, Civil Affairs, All-source
  Analysis, Sovereign Solutions, Unconventional Warfare, Strategic Advisory, and the three fictional operations
  (Overdrive, No Reservations, Exodus). Generated through the live site's admin email image route
  (`/api/admin/email/ai/image`, Grok via the site's own key), which draws 10 of the site's 50-a-day shared budget.
  That route has DeepSeek rewrite the description into the final prompt, so each description carries the full art
  direction below.
- **Stock (25):** every other slot, from Pexels or Unsplash under their free licences (no attribution required; the
  source URL of each is recorded in a manifest beside the files). No photo already used on the site is reused.

All files are committed under `public/rmh-pmc/media/` like the current ones.

### Art direction (one prompt frame shared by every picture)

- Night, or interiors lit by practical light. A cold steel-blue base with one warm sodium-orange source.
- Shot like reportage on a 35mm lens: off-centre framing, motion blur where natural, visible film grain, crushed blacks.
- People are seen from behind, in silhouette, masked or at a distance. No readable faces, no hands in close-up, no
  text, no flags, no insignia, no real places or uniforms of real forces.
- Wide format (16:9 or wider) so each picture can crop to the hero and to a 21:9 band.

Each slot gets its own subject line on top of the frame, written for what that unit does (e.g. Maritime: "a rigid
inflatable boat crossing a black harbour at speed, wake lit orange by a quay light").

### Slots (each a separate picture)

| Group | Slots |
| --- | --- |
| Page heroes and bands | home band, capabilities index, operations, newsroom, careers hero, careers band, command hero, command band, contact hero, contact band, article fallback |
| Operations | Overdrive, No Reservations, Exodus |
| Umbrellas (hero) | Special Operations, Intelligence, Influence, Protective Services, Sovereign Solutions |
| Units | 1st–5th Special Operations Regiments; Special Reconnaissance, All-source Analysis, Counter-surveillance; Information Operations, Civil Affairs; Close Protection, Critical Site Security, Expeditionary Logistics; the Sovereign Solutions units |


Existing videos stay where they are the only footage on that slot (home hero, Intelligence, Sovereign…); their
posters become the new stills so no poster repeats a picture used elsewhere. Old stills that end up unused are deleted.

The `PmcMediaId` table in `components/rmh-pmc/media.ts` becomes one entry per slot, every entry naming a distinct file,
and a test asserts no two slots share a `poster` (the article fallback excepted).

## Motion: the six signature moments

Chosen for how they serve this subject (a private military company that sees, strikes and disappears), and placed so no
page carries more than two.

1. **Liquid cursor reveal — home hero** (ref: landonorris.com). The night drone footage is the surface; moving the
   mouse leaves a soft, decaying fluid trail that reveals a thermal-camera version of the same scene underneath, as if
   the visitor is sweeping a targeting sensor. WebGL (three.js) with a ping-pong trail texture. Touch: the trail drifts
   on its own slowly. Reduced motion: plain footage, no trail.
2. **Clip-path reveal — every hero and every 21:9 band** (ref: metalab.com). Pictures open as a hard-edged aperture
   (an inset rectangle that expands, like a shutter), never a fade. Replaces the current fade-and-rise on pictures.
   CSS `clip-path` driven by GSAP ScrollTrigger.
3. **Cylinder carousel with click momentum — capabilities index** (refs: outpacestudios.com, lusion.co). The five
   umbrellas stand on a slowly turning 3D cylinder; drag or wheel throws it with inertia and it settles on the nearest
   face. Built in CSS 3D transforms with GSAP inertia, so each face is a real link. The full list stays in the HTML;
   keyboard focus rotates the cylinder to the focused face.
4. **Particle disintegration — Operations** (ref: igloo.inc). As you scroll from one operation to the next, the
   current operation's picture breaks into particles that drift off and re-form as the next picture. three.js `Points`
   sampled from the images. Reduced motion and no-WebGL: the clip-path reveal instead.
5. **3D flip — unit cards on umbrella pages** (ref: manayerbamate.com). Each unit card flips on hover, focus or tap to
   a "dossier" back with its role line and strength, with a weighty, slightly overshooting turn. CSS 3D; both faces
   are in the HTML and readable without the flip.
6. **Hyperspace tunnel — the foot of every page** (ref: joshpuckett.me). Scrolling into the final band pulls the
   visitor down a tunnel of light streaks that resolves into the closing line and the Contact call to action.
   WebGL, started only when the band enters view and stopped when it leaves.

Not used: 3D page flythrough (Shopify, too heavy for content pages), genie scroll (fights the hard-edged aperture
language), agentic build (off-subject).

### Rules for all motion

- All WebGL is one lazy chunk per effect, loaded only on PMC routes, only on the client, only when its section is near
  the viewport. Nothing new enters the site-wide entry bundle (the bundle budget gate must pass unchanged).
- Every effect has a reduced-motion state and a no-WebGL state that still looks designed (the still picture, opened
  by the aperture).
- Frame loops pause when off screen or the tab is hidden.
- Phone (390px) gets the same moments at lower cost: fewer particles, smaller trail texture.

## Checks

- Day/Night is not applicable (the microsite is dark only, as merged); check 390px and 1280px, and Arabic for the
  mirrored layout.
- Browser pass on every PMC page: no console errors, no layout shift from the effects, 60fps scroll on desktop.
- Existing PMC tests, the bundle budget, og coverage and the commit gate pass.

## Settled after the builder check (designer's calls; the owner may overrule)

1. **Thermal layer is computed, not generated.** The liquid reveal's "thermal" view is a shader pass over the same
   video frames (luma remapped to a false-colour thermal palette), so it registers with the moving footage. No extra
   picture for it; the slot list drops "Liquid reveal".
2. **Aspect and resolution.** Ask the API for the widest aspect it supports; if it only returns 4:3 or square, compose
   prompts with the subject in a central horizontal band and crop to 16:9/21:9. Accept the API's native resolution
   (served through the image pipeline's sizes) rather than upscaling. Budget: up to two re-rolls per slot (≈ $7 worst
   case).
3. **Who picks.** The builder picks the best of the rolls against the art direction and rejects any with faces, hands,
   text or insignia; the PR carries a contact sheet of all slots so the owner can veto any picture before merge. New
   stills are graded to sit with the existing clips (cold base, warm practical light).
4. **Operations sequence.** The particle morph runs through the three operations in order (Overdrive → No Reservations
   → Exodus); the page hero is separate and keeps its footage. Particles sample a small same-origin copy (≈ 256px) of
   each picture, not the full file.
5. **Where the tunnel goes, and the per-page count.** The aperture reveal is the site's baseline, not one of the "two
   moments". The tunnel closes every PMC page except Contact (it is the destination), the error and 404 pages and
   newsroom articles (which end with their next/previous links).
6. **Cylinder on touch and in Arabic.** The cylinder takes horizontal drags only (`touch-action: pan-y`, so vertical
   page scroll still works) and reverses direction in RTL. Reduced motion and no-JS get the plain stacked list.
7. **Raw three.js, not React Three Fiber,** in lazy chunks; three is already a dependency, and raw three keeps each
   effect's chunk small and its frame loop under direct control.

## Left to the builder

- Exact shader and particle counts, easing curves and timings, within the rules above.
- Exact prompt wording per slot, within the art direction.
- Whether to re-encode the generated pictures (AVIF/WebP plus JPEG) through the repo's image pipeline.
