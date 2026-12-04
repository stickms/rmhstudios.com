/**
 * The flyover's lazy entry (Sprint 16 Wave 0 skeleton; 01 fills `bootFlyover`). `install.ts` imports this chunk only
 * on a page that can fly (plan §How the flyover is loaded, step 3). Everything here, and every stylesheet imported
 * below, ships in the lazy boot chunk and its own sheet: never in the site-tier CSS (B5).
 *
 * ANCHORED (plan §Shared files): one comment line per feature, in feature order. A feature adds its stylesheet import
 * (`import './<family>.css';`) and its labels (`import { <x>Labels } from './labels-<feature>';` then
 * `labelSources.push(<x>Labels);`) directly below its own anchor, before the blank line, and touches no other line.
 * `lib/` never imports CSS from `components/`, so a family's sheet is imported here and nowhere else.
 */
import type { TFunction } from 'i18next';
import { routeAllowed } from '@/lib/flyover/boot-check';
import { startFlyover } from '@/lib/flyover/engine';

/** A feature's labels: literal `t()` keys in the flyover namespaces, handed to the engine as `ctx.labels`. */
export type LabelSource = (t: TFunction) => Record<string, string>;

/** Every feature's labels function, pushed under its anchor below. */
export const labelSources: LabelSource[] = [];

// s16-01 engine-core
import './flyover.css';
import { flyoverLabels } from './labels';
labelSources.push(flyoverLabels);

// s16-02 ribbon-camera

// s16-03 flyover-setting
import { settingLabels } from './labels-setting';
labelSources.push(settingLabels);

// s16-04 on-off-transitions

// s16-05 grid-floor
import './grid-floor.css';

// s16-06 home-feed
import { setTimeBandLabels } from '@/lib/flyover/bands/time-bands';
import { feedLabels } from './labels-feed';
labelSources.push((t) => {
  const labels = feedLabels(t);
  setTimeBandLabels(labels);
  return labels;
});

// s16-07 slabs
import './slabs.css';

// s16-08 rulers-callouts
import './rulers.css';
import { rulersLabels } from './labels-rulers';
labelSources.push(rulersLabels);

// s16-09 globe-and-sidebar
import './journey.css';

// s16-10 standing-headings
import './headings.css';

// s16-11 keycaps-media
import './keycaps.css';
import { keycapsLabels } from './labels-keycaps';
labelSources.push(keycapsLabels);

// s16-12 reading-lift

// s16-13 engineering-marks
import './marks.css';
import { marksLabels } from './labels-marks';
labelSources.push(marksLabels);

// s16-14 formula-plots
import './formulas.css';
import { formulasLabels } from './labels-formulas';
labelSources.push(formulasLabels);

// s16-15 node-graphs
import './graphs.css';
import { graphsLabels } from './labels-graphs';
labelSources.push(graphsLabels);

// s16-16 wireframe-solids
import './solids.css';
import { solidsLabels } from './labels-solids';
labelSources.push(solidsLabels);

// s16-17 tumbling-cubes
import './cubes.css';

// s16-18 wireframe-models
import './models.css';
import { modelsLabels } from './labels-models';
labelSources.push(modelsLabels);

// s16-19 glide-runout
import './runout.css';
import { runoutLabels } from './labels-runout';
labelSources.push(runoutLabels);

// s16-20 posts-threads
import { setPostsBandLabels } from '@/lib/flyover/bands/thread-bands';
import { postsLabels } from './labels-posts';
labelSources.push((t) => {
  const labels = postsLabels(t);
  setPostsBandLabels(labels);
  return labels;
});

// s16-21 people-discovery
import { setPeopleBandLabels } from '@/lib/flyover/bands/people-bands';
import { peopleLabels } from './labels-people';
labelSources.push((t) => {
  const labels = peopleLabels(t);
  setPeopleBandLabels(labels);
  return labels;
});

// s16-22 runout-game
import './game/game.css';
import { gameLabels } from './labels-game';
import { setGameUi } from '@/lib/flyover/game/ui';
labelSources.push(gameLabels);
// The game's React half is its own chunk, loaded when the run-out's pad first comes up (lib never imports components).
setGameUi(() => import('./game/ui').then((m) => m.gameUi));

// s16-23 flyover-telemetry
import { flyoverStatus, flyoverTier, onFlyoverFrame } from '@/lib/flyover/engine';
import { setTelemetryLabels, startTelemetry, type EngineProbe } from '@/lib/flyover/telemetry';
import { telemetryLabels } from './labels-telemetry';
// What the telemetry and the debug panel read of the engine (they are handed it, so neither imports the engine).
const telemetryEngine: EngineProbe = { status: flyoverStatus, tier: flyoverTier, onFrame: onFlyoverFrame };
const syncTelemetry = startTelemetry(telemetryEngine);
labelSources.push((t) => {
  const labels = telemetryLabels(t);
  setTelemetryLabels(labels);
  // The labels are built just before the engine starts: once it has (and a page that is off from its first look has said
  // so), read where it stands.
  queueMicrotask(syncTelemetry);
  // The panel is its own chunk, fetched only under `?flyover-debug` (a page without it never loads a byte of it).
  if (/[?&]flyover-debug(?:[=&]|$)/.test(window.location.search)) {
    void import('./DebugPanel').then((m) => m.mountDebugPanel(telemetryEngine, labels));
  }
  return labels;
});

// s16-24 inbox-collections
import { setMonthBandFallback } from '@/lib/flyover/bands/month-bands';
import { inboxLabels } from './labels-inbox';
labelSources.push((t) => {
  const labels = inboxLabels(t);
  setMonthBandFallback(labels);
  return labels;
});

// s16-25 adaptive-quality

// s16-26 reading-surfaces
import { setSectionBandLabels } from '@/lib/flyover/bands/section-bands';
import { readingLabels } from './labels-reading';
labelSources.push((t) => {
  const labels = readingLabels(t);
  setSectionBandLabels(labels);
  return labels;
});

/**
 * Loads the namespace, builds the labels and starts the engine (01). Idempotent: the installer calls it again on every
 * client navigation, and a second call finds the running engine and changes nothing (the bridge's `route` event, raised
 * by the installer first, is what makes it look at the new page).
 *
 * The first thing it does is the surfaces table (V-24): stop, loading nothing else, unless the route's row is enabled or
 * `?flyover=on` forces it. Eligibility itself (03) is the engine's: it re-resolves on every `setting`, `route` and
 * page-toggle event, so the engine is started even where the answer is "off" today.
 */
export async function bootFlyover(): Promise<void> {
  if (!routeAllowed(window.location.pathname, window.location.search)) return;
  let labels: Record<string, string> = {};
  try {
    const { clientI18n } = await import('@/lib/i18n/instances');
    // The engine's namespace and 03's (`flyover-settings`: the page toggle's announcements).
    await clientI18n.loadNamespaces(['flyover', 'flyover-settings', 'flyover-feed', 'flyover-marks', 'flyover-game']);
    const t = clientI18n.getFixedT(null, 'flyover');
    for (const source of labelSources) labels = { ...labels, ...source(t) };
  } catch {
    // Without the catalog every label falls back to the English default the engine carries.
  }
  startFlyover({ labels });
}
