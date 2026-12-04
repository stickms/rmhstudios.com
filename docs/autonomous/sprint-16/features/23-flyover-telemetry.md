# 23 — Flyover telemetry, the console note and the debug view

Surface: no page of its own: an anonymous beacon through `/api/rum`, a note in the browser console, and a debug panel
behind `?flyover-debug`. Wave 8 (slot B). Namespace `flyover` (keys prefixed `telemetry-` and `debug-`). Modules
`lib/flyover/telemetry.ts`, `lib/flyover/debug.ts`, `components/flyover/DebugPanel.tsx`. Depends on 01, 03, 04, 25's
tier hook (`setTier` from 01; 25 is later and only adds measurements).

## User story

As the owner, I want to know — without tracking anyone — how many readers turn the flyover off and why, how often it
falls back and on which browsers, and how fast it runs, so that I can judge a default-on experience by evidence; and as
a developer I want to see its state on a live page.

## Requirements elicitation

- **What exists (verified):** `lib/rum.ts` beacons Core Web Vitals to `POST /api/rum` (`navigator.sendBeacon`, anonymous:
  the server reduces the path to a first-segment label, `getRumRouteLabel` in `lib/rum-slo.ts`) and
  `lib/api/routes/rum.server.ts` validates each metric with `MetricSchema` (`name` an enum including the codebase's own
  `BFCACHE`; every attribution field optional; "no field is ever made required or narrowed after it ships"), logs a
  structured sample and records timings (`recordTiming`). `lib/__tests__/rum-schema.test.ts` holds the schema. 01's
  minimal `window.__flyover` under `?flyover-debug`.
- **Reference (traced):** REF-N13 (an analytics event on activation with the entry method and on fallback with the
  reason), N14 (a debug surface behind a query parameter: `?game`, `window.__hic`), F47 and E32 (the console teaser: an
  animated SVG plot of y = eˣ with a riding dot, static under reduced motion, and a line telling how to turn it on).
- **Owner decisions:** O-16-1 (default on: whether people turn it off is the question), Q10 (log opt-outs and fallback
  reasons through the existing path, no new third party).
- **Decisions:**
  - **What is sent, and only this:** one `FLYOVER` metric per page view where the flyover was eligible or explicitly
    off, with an optional `flyover` object: `event` (`active` | `off` | `fallback` | `tier`), `reason` (a
    `FlyoverOffReason` or a fallback cause: `first-frame`, `engine-error`, `family-error`, `coverage`), `tier` (0–3),
    `driver` (`scroll` | `frame`), and `value` = the p95 frame time in ms over the first 10 s of activity (0 when not
    active). Plus one `FLYOVER` `event: 'off'` with `reason: 'setting'` when a member turns the setting off (the change
    itself, sent once). No account id, no handle, no URL beyond the server's existing first-segment label, no timing
    that could fingerprint (rounded to whole ms), sampled at 100 % (the volume is one beacon a page view at most).
  - **The server** adds `FLYOVER` to the `name` enum and an optional `flyover` object to `MetricSchema` (additive, per
    the file's own rule), and logs it as a structured sample beside the vitals; no new table, no new endpoint, no new
    retention.
  - **The console note:** once per tab at idle, when the flyover is active: a small inline SVG (as a data URL in a
    `%c` background) of the bend curve with a dot riding it (animated with SMIL only in the console's own image, static
    if reduced motion — which cannot be the case while active — or Still), and the line "This page is the Flyover. Turn
    it off in Settings, Appearance, or press Shift + ~ for this page." translated through the labels. Off pages print
    nothing.
  - **The debug panel:** under `?flyover-debug`, a small Steel overlay panel (the one raised surface, S5) in the
    bottom start corner, 16 px plus the safe area off the edges, listing state, reason, tier, driver, plane count,
    mounted families, pending channels, frame p50/p95 and a "Seek transition" slider and an "Ambient idle" input that
    call 04's `seek` and 01's `setAmbientIdleMs`; it also outlines planes and margin reservations in the drawing.

## Functional requirements

- FR-1 `lib/flyover/telemetry.ts`: builds and beacons the samples above through `lib/rum.ts`'s existing sender (an
  exported `sendRumSample(metric)` added to `lib/rum.ts` if none is exported; it reuses the beacon path and the trace
  id), once per page view per event kind, never while `navigator.doNotTrack === '1'` is set — honoured even though
  the data is anonymous.
- FR-2 `lib/api/routes/rum.server.ts`: `FLYOVER` in the enum, the optional `flyover` object (each field optional, enums
  wide enough for every reason), its structured log line; `lib/__tests__/rum-schema.test.ts` extended (an old client's
  body still validates; a `FLYOVER` body validates; a body with unknown flyover fields is rejected only where the
  schema already rejects unknowns).
- FR-3 `lib/flyover/debug.ts` and `components/flyover/DebugPanel.tsx` (imported by `boot.ts` only when the parameter is
  present): the panel and outlines; `components/flyover/labels-telemetry.ts` for its words.
- FR-4 The console note in `lib/flyover/telemetry.ts` (`printConsoleNote(labels)`).
- FR-4a The setting-off sample (V-23): the change happens on `/settings/appearance`, where the engine never loads, so
  `components/settings/AppearancePanel.tsx`'s flyover row (03's) gains one call in its change handler: when the new
  value is `off`, `void import('@/lib/flyover/telemetry').then((m) => m.reportSettingOff())` (a lazy import, so the
  settings page's own chunk does not grow by the telemetry module; Do Not Track honoured inside). A render test
  (`react-dom/server`) is not enough for a handler: `lib/flyover/__tests__/telemetry.test.ts` covers
  `reportSettingOff()` (one sample, `event: 'off'`, `reason: 'setting'`, none under Do Not Track) and the row's handler
  is exercised in the browser case.
- FR-5 `docs/flyover.md` section: what is collected and why, and how to read the samples in the logs.

## Non-functional requirements

- **Anonymous by construction:** a test inspects the beacon body for every event and asserts the field set exactly.
- **Additive schema:** an old client's beacon validates (`rum-schema.test.ts`).
- **Cost:** one beacon a page view at most (two if the member turns the setting off), sent with `sendBeacon` at
  `pagehide` or after 10 s of activity; the debug panel's code is never loaded without the parameter.
- **Steel:** the panel uses existing primitives and `surface-overlay`; it is a developer surface and still passes the
  site gates.

## Testing requirements

- Main suite `lib/flyover/__tests__/telemetry.test.ts`: the exact field set per event, once-per-view, DNT honoured, no
  account data.
- `lib/__tests__/rum-schema.test.ts` (extended).
- Render test `components/flyover/__tests__/debug-panel.test.tsx`: the rows and controls.
- Browser (`--case flyover-telemetry`): intercept `/api/rum` and read the `FLYOVER` body on an active page, on a
  reduced-motion page (`off`, `reduced-motion`), after a forced failure (`fallback`), after turning the setting off; the
  console note appears once; `?flyover-debug` shows the panel at 390 and 1280, Day and Night.

## Acceptance criteria

- [ ] Each page view where the flyover could run reports, anonymously, whether it ran, why not, its tier and its frame
      time; turning the setting off is counted once.
- [ ] Nothing identifies a reader; Do Not Track sends nothing.
- [ ] The console says where the setting is; `?flyover-debug` shows the engine's state.

## Out of scope

A dashboard for the samples (they go to the existing logs and RUM aggregation).
