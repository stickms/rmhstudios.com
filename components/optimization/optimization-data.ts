import type { TFunction } from 'i18next';

/** Every function here takes `t` and writes literal `t()` calls so the extractor can read them. */
export type T = TFunction<'c-rmh-research'>;

export interface Milestone {
  metric: string;
  before: string;
  after: string;
  result: string;
}

export function getMilestones(t: T): Milestone[] {
  return [
    {
      metric: t('pp-opt-ms-lang-metric', { ns: 'c-rmh-research', defaultValue: 'Client language payload' }),
      before: t('pp-opt-ms-lang-before', { ns: 'c-rmh-research', defaultValue: '866 KB (all languages)' }),
      after: t('pp-opt-ms-lang-after', { ns: 'c-rmh-research', defaultValue: '292 KB (yours only)' }),
      result: t('pp-opt-ms-lang-result', { ns: 'c-rmh-research', defaultValue: '−66% eager JS; other locales load on demand' }),
    },
    {
      metric: t('pp-opt-ms-docker-metric', { ns: 'c-rmh-research', defaultValue: 'Docker build context' }),
      before: t('pp-opt-ms-docker-before', { ns: 'c-rmh-research', defaultValue: '~520 MB' }),
      after: t('pp-opt-ms-docker-after', { ns: 'c-rmh-research', defaultValue: '~30 MB' }),
      result: t('pp-opt-ms-docker-result', { ns: 'c-rmh-research', defaultValue: '−94%; smaller images, fewer cold builds' }),
    },
    {
      metric: t('pp-opt-ms-deploy-metric', { ns: 'c-rmh-research', defaultValue: 'Deploy wall-clock' }),
      before: t('pp-opt-ms-deploy-before', { ns: 'c-rmh-research', defaultValue: 'serial build + boots' }),
      after: t('pp-opt-ms-deploy-after', { ns: 'c-rmh-research', defaultValue: 'parallel DAG + gated boots' }),
      result: t('pp-opt-ms-deploy-result', { ns: 'c-rmh-research', defaultValue: '40–110 s faster per changed deploy' }),
    },
    {
      metric: t('pp-opt-ms-convo-metric', { ns: 'c-rmh-research', defaultValue: 'Opening a conversation' }),
      before: t('pp-opt-ms-convo-before', { ns: 'c-rmh-research', defaultValue: 'fetched the entire inbox' }),
      after: t('pp-opt-ms-convo-after', { ns: 'c-rmh-research', defaultValue: 'loader seeds one participant' }),
      result: t('pp-opt-ms-convo-result', { ns: 'c-rmh-research', defaultValue: 'a whole request eliminated' }),
    },
    {
      metric: t('pp-opt-ms-plugin-metric', { ns: 'c-rmh-research', defaultValue: 'Build-plugin overhead' }),
      before: t('pp-opt-ms-plugin-before', { ns: 'c-rmh-research', defaultValue: '37% of build time' }),
      after: t('pp-opt-ms-plugin-after', { ns: 'c-rmh-research', defaultValue: '30% of build time' }),
      result: t('pp-opt-ms-plugin-result', { ns: 'c-rmh-research', defaultValue: 'a one-line resolver pre-filter' }),
    },
  ];
}

export interface Advanced {
  title: string;
  body: string;
}

export function getAdvanced(t: T): Advanced[] {
  return [
    {
      title: t('pp-opt-adv-boundary-title', { ns: 'c-rmh-research', defaultValue: 'A server/client compiler boundary' }),
      body: t('pp-opt-adv-boundary-body', { ns: 'c-rmh-research',
        defaultValue:
          'The stub-server-files plugin rewrites every `*.server` import to a matching stub in the browser build, so heavy Node-only trees (Postgres, image codecs, auth) are physically absent from the client. The compiler enforces it, not convention.',
      }),
    },
    {
      title: t('pp-opt-adv-hydration-title', { ns: 'c-rmh-research', defaultValue: 'SSR-exact language hydration' }),
      body: t('pp-opt-adv-hydration-body', { ns: 'c-rmh-research',
        defaultValue:
          'Only your active non-English language is serialized into the server render payload, so the client hydrates synchronously in the right language with no flash and no mismatch. English needs nothing shipped at all.',
      }),
    },
    {
      title: t('pp-opt-adv-optimistic-title', { ns: 'c-rmh-research', defaultValue: 'An optimistic-action primitive' }),
      body: t('pp-opt-adv-optimistic-body', { ns: 'c-rmh-research',
        defaultValue:
          'A single apply / commit / rollback / reconcile hook drives every instant interaction, and de-duplicates its own optimistic item against the real-time event that later confirms it, so nothing ever double-renders.',
      }),
    },
    {
      title: t('pp-opt-adv-cache-title', { ns: 'c-rmh-research', defaultValue: 'Disk-aware build caching' }),
      body: t('pp-opt-adv-cache-body', { ns: 'c-rmh-research',
        defaultValue:
          'When disk gets tight, the deploy trims stale cache mounts surgically and keeps the expensive layers (three.js, native modules) warm, instead of wiping the cache and paying for a minutes-long cold build.',
      }),
    },
  ];
}

export interface Spec {
  term: string;
  desc: string;
}

export function getRenderSpecs(t: T): Spec[] {
  return [
    {
      term: t('pp-opt-render-ssr-term', { ns: 'c-rmh-research', defaultValue: 'Server-side render' }),
      desc: t('pp-opt-render-ssr-desc', { ns: 'c-rmh-research',
        defaultValue:
          'The first response is a finished page, not an empty shell waiting on JavaScript. TanStack Start renders on the server and sends HTML the browser can paint straight away.',
      }),
    },
    {
      term: t('pp-opt-render-session-term', { ns: 'c-rmh-research', defaultValue: 'Session seeding' }),
      desc: t('pp-opt-render-session-desc', { ns: 'c-rmh-research',
        defaultValue:
          'The root loader resolves your session on the server, so the shell renders signed-in on the very first paint instead of flashing signed-out while a client request catches up.',
      }),
    },
    {
      term: t('pp-opt-render-loaders-term', { ns: 'c-rmh-research', defaultValue: 'Route loaders' }),
      desc: t('pp-opt-render-loaders-desc', { ns: 'c-rmh-research',
        defaultValue:
          'Each route fetches its data on the server, or on intent-preload, through a shared server helper, so the page arrives already populated. There is no client-side request waterfall on mount.',
      }),
    },
    {
      term: t('pp-opt-render-lang-term', { ns: 'c-rmh-research', defaultValue: 'Exact-language hydration' }),
      desc: t('pp-opt-render-lang-desc', { ns: 'c-rmh-research',
        defaultValue:
          'Only your active language is serialized into the render payload, so the client picks up in the right language synchronously, with no flash of English and no re-render to swap it.',
      }),
    },
    {
      term: t('pp-opt-render-discipline-term', { ns: 'c-rmh-research', defaultValue: 'Render discipline' }),
      desc: t('pp-opt-render-discipline-desc', { ns: 'c-rmh-research',
        defaultValue:
          'Hot components are memoized and subscribe to only the slice of state they use, so a like or a new post re-renders the one card that changed, not the whole timeline.',
      }),
    },
  ];
}

export function getBundleSpecs(t: T): Spec[] {
  return [
    {
      term: t('pp-opt-bundle-split-term', { ns: 'c-rmh-research', defaultValue: 'Code-split routes' }),
      desc: t('pp-opt-bundle-split-desc', { ns: 'c-rmh-research',
        defaultValue:
          'Every route is its own async chunk, so heavy screens, such as the 3D games and the code editor, never weigh down the entry bundle for someone who just opened the feed.',
      }),
    },
    {
      term: t('pp-opt-bundle-libs-term', { ns: 'c-rmh-research', defaultValue: 'Externalized heavy libraries' }),
      desc: t('pp-opt-bundle-libs-desc', { ns: 'c-rmh-research',
        defaultValue:
          'three.js, Monaco, PixiJS, and Tone.js are split into their own vendor chunks (Monaco is even split by editor area), so you download them only when you reach a screen that actually needs them.',
      }),
    },
    {
      term: t('pp-opt-bundle-lang-term', { ns: 'c-rmh-research', defaultValue: 'One language, not all' }),
      desc: t('pp-opt-bundle-lang-desc', { ns: 'c-rmh-research',
        defaultValue:
          'The eager locale payload dropped from 866 KB to 292 KB by shipping only the default language up front. The rest are code-split and load on demand.',
      }),
    },
    {
      term: t('pp-opt-bundle-weight-term', { ns: 'c-rmh-research', defaultValue: 'Dead weight removed' }),
      desc: t('pp-opt-bundle-weight-desc', { ns: 'c-rmh-research',
        defaultValue:
          'console.log and debug calls are stripped from production, source maps and compressed-size reporting are off in CI, and tree-shaking prunes anything nothing references.',
      }),
    },
  ];
}

export function getBuildSpecs(t: T): Spec[] {
  return [
    {
      term: t('pp-opt-buildspec-vite-term', { ns: 'c-rmh-research', defaultValue: 'Vite + Rolldown' }),
      desc: t('pp-opt-buildspec-vite-desc', { ns: 'c-rmh-research',
        defaultValue:
          'The production build runs three passes (client at ~16 s over 7,830 modules, SSR at ~12 s, and the Nitro server bundle at ~7 s) for roughly 40 seconds steady-state.',
      }),
    },
    {
      term: t('pp-opt-buildspec-stub-term', { ns: 'c-rmh-research', defaultValue: 'stub-server-files' }),
      desc: t('pp-opt-buildspec-stub-desc', { ns: 'c-rmh-research',
        defaultValue:
          'A Vite plugin we wrote replaces every server-only module with a stub in the browser build, so Node-only trees never enter the client graph. We pre-filtered its resolver to skip ~99% of imports, cutting its own share of build time from 37% to 30%.',
      }),
    },
    {
      term: t('pp-opt-buildspec-traced-term', { ns: 'c-rmh-research', defaultValue: 'Traced server deps' }),
      desc: t('pp-opt-buildspec-traced-desc', { ns: 'c-rmh-research',
        defaultValue:
          'Heavy native and server-only packages are externalized from the server bundle and traced into the output, so the bundler transforms far fewer modules per build.',
      }),
    },
    {
      term: t('pp-opt-buildspec-parallel-term', { ns: 'c-rmh-research', defaultValue: 'Parallel service bundle' }),
      desc: t('pp-opt-buildspec-parallel-desc', { ns: 'c-rmh-research',
        defaultValue:
          'The standalone realtime services are bundled separately with esbuild, off the critical Vite path, so they never serialize behind the main build.',
      }),
    },
  ];
}

export interface Step {
  title: string;
  body: string;
}

export function getDeploySteps(t: T): Step[] {
  return [
    {
      title: t('pp-opt-deploy-parallel-title', { ns: 'c-rmh-research', defaultValue: 'Build in parallel' }),
      body: t('pp-opt-deploy-parallel-body', { ns: 'c-rmh-research',
        defaultValue:
          'Images build as a single BuildKit DAG (COMPOSE_BAKE), so the server image builds under the client build’s shadow instead of after it. A changed build saves 30 to 90 seconds.',
      }),
    },
    {
      title: t('pp-opt-deploy-cache-title', { ns: 'c-rmh-research', defaultValue: 'Reuse the cache' }),
      body: t('pp-opt-deploy-cache-body', { ns: 'c-rmh-research',
        defaultValue:
          'The pnpm store and the Vite cache persist across builds as cache mounts, and a shared BuildKit registry cache lets separate machines warm each other.',
      }),
    },
    {
      title: t('pp-opt-deploy-warm-title', { ns: 'c-rmh-research', defaultValue: 'Keep the cache warm' }),
      body: t('pp-opt-deploy-warm-body', { ns: 'c-rmh-research',
        defaultValue:
          'When disk gets tight we trim stale cache mounts surgically instead of wiping everything, which avoids a minutes-long cold rebuild of three.js and native modules.',
      }),
    },
    {
      title: t('pp-opt-deploy-lean-title', { ns: 'c-rmh-research', defaultValue: 'Ship a lean image' }),
      body: t('pp-opt-deploy-lean-body', { ns: 'c-rmh-research',
        defaultValue:
          'Half a gigabyte of static PDFs is served off-host, so the build context and runtime image are ~500 MB lighter. That means faster pulls, faster boots and fewer cold builds.',
      }),
    },
    {
      title: t('pp-opt-deploy-boots-title', { ns: 'c-rmh-research', defaultValue: 'Skip needless boots' }),
      body: t('pp-opt-deploy-boots-body', { ns: 'c-rmh-research',
        defaultValue:
          'Per-deploy container steps that don’t apply to a given change are gated out, trimming another handful of seconds off every deploy.',
      }),
    },
  ];
}

export interface Measure {
  id: string;
  text: string;
}

export function getMeasure(t: T): Measure[] {
  return [
    {
      id: 'vitals',
      text: t('pp-opt-measure-vitals', { ns: 'c-rmh-research',
        defaultValue:
          'Real-user Core Web Vitals (LCP, CLS, INP) are collected from actual sessions, so “feels slow” becomes a number we can trend.',
      }),
    },
    {
      id: 'errors',
      text: t('pp-opt-measure-errors', { ns: 'c-rmh-research',
        defaultValue:
          'Runtime errors and unhandled rejections are captured globally, so a regression surfaces in our logs instead of failing silently for users.',
      }),
    },
    {
      id: 'profile',
      text: t('pp-opt-measure-profile', { ns: 'c-rmh-research',
        defaultValue:
          'Every build stage is profiled with wall-clock timing, so we spend effort on the real bottleneck rather than a guess.',
      }),
    },
    {
      id: 'deadends',
      text: t('pp-opt-measure-deadends', { ns: 'c-rmh-research',
        defaultValue:
          'When an idea doesn’t pan out, and some “obvious” wins don’t, we write down why, so we never chase the same dead end twice.',
      }),
    },
  ];
}

export interface Faq {
  q: string;
  a: string;
}

export function getOptFaq(t: T): Faq[] {
  return [
    {
      q: t('pp-opt-faq-instant-q', { ns: 'c-rmh-research', defaultValue: 'Why does the app feel instant even on a slow connection?' }),
      a: t('pp-opt-faq-instant-a', { ns: 'c-rmh-research',
        defaultValue:
          'Because most of the work already happened before you asked. The page is rendered on the server, its data is prefetched the moment you show intent to click, your actions apply optimistically, and a service worker serves cached assets instantly. The network is rarely on your critical path.',
      }),
    },
    {
      q: t('pp-opt-faq-motion-q', { ns: 'c-rmh-research', defaultValue: 'Do all the animations slow things down?' }),
      a: t('pp-opt-faq-motion-a', { ns: 'c-rmh-research',
        defaultValue:
          'No. Motion is CSS-driven, runs on the compositor, and never blocks interaction. It is switched off entirely for anyone who prefers reduced motion, and the content is fully there without it.',
      }),
    },
    {
      q: t('pp-opt-faq-download-q', { ns: 'c-rmh-research', defaultValue: 'How big is the initial download?' }),
      a: t('pp-opt-faq-download-a', { ns: 'c-rmh-research',
        defaultValue:
          'The first screen needs only your language and the current route. Heavy libraries (3D engines, the editor, audio) are code-split and arrive lazily when you reach a screen that uses them, not up front.',
      }),
    },
    {
      q: t('pp-opt-faq-done-q', { ns: 'c-rmh-research', defaultValue: 'Is “optimization” ever done?' }),
      a: t('pp-opt-faq-done-a', { ns: 'c-rmh-research',
        defaultValue:
          'No. We keep the numbers honest, keep profiling, and keep trimming. The fastest version of RMH Studios is always the next one.',
      }),
    },
  ];
}

export const LEGAL_LINKS: { href: string }[] = [
  { href: '/security' },
  { href: '/privacy' },
  { href: '/terms' },
  { href: '/cookies' },
];
