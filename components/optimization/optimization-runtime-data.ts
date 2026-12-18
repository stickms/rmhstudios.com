import type { T } from './optimization-data';

export interface Pillar {
  title: string;
  body: string;
  tag: string;
}

export function getRuntime(t: T): Pillar[] {
  return [
    {
      title: t('pp-opt-rt-ssr-title', { ns: 'c-rmh-research', defaultValue: 'Seeded, server-rendered first paint' }),
      body: t('pp-opt-rt-ssr-body', { ns: 'c-rmh-research',
        defaultValue:
          'The server resolves your session and the page’s data in a single pass, so the app renders signed-in and populated on the very first paint, with no spinner, no flash of signed-out and no client-side waterfall.',
      }),
      tag: t('pp-opt-rt-ssr-tag', { ns: 'c-rmh-research', defaultValue: 'SSR · Route loaders' }),
    },
    {
      title: t('pp-opt-rt-prefetch-title', { ns: 'c-rmh-research', defaultValue: 'Prefetched on intent' }),
      body: t('pp-opt-rt-prefetch-body', { ns: 'c-rmh-research',
        defaultValue:
          'Hover or focus a link and we quietly preload its data 50 ms later. The real click then renders from a warm 30-second cache, so navigation feels instant because the work already happened.',
      }),
      tag: t('pp-opt-rt-prefetch-tag', { ns: 'c-rmh-research', defaultValue: 'Intent preload' }),
    },
    {
      title: t('pp-opt-rt-optimistic-title', { ns: 'c-rmh-research', defaultValue: 'Optimistic everything' }),
      body: t('pp-opt-rt-optimistic-body', { ns: 'c-rmh-research',
        defaultValue:
          'Likes, posts, comments, and bookmarks apply the instant you act, then reconcile with the authoritative server record, rolling back only if the write truly fails. One shared apply / commit / rollback primitive powers it all.',
      }),
      tag: t('pp-opt-rt-optimistic-tag', { ns: 'c-rmh-research', defaultValue: 'Optimistic writes' }),
    },
    {
      title: t('pp-opt-rt-needed-title', { ns: 'c-rmh-research', defaultValue: 'Ship only what’s needed' }),
      body: t('pp-opt-rt-needed-body', { ns: 'c-rmh-research',
        defaultValue:
          'Routes are code-split, heavy libraries (3D, editors, audio) are externalized from the main bundle, and we load only your language. The eager locale payload dropped from 866 KB to 292 KB.',
      }),
      tag: t('pp-opt-rt-needed-tag', { ns: 'c-rmh-research', defaultValue: 'Code splitting' }),
    },
    {
      title: t('pp-opt-rt-images-title', { ns: 'c-rmh-research', defaultValue: 'Images that adapt' }),
      body: t('pp-opt-rt-images-body', { ns: 'c-rmh-research',
        defaultValue:
          'Everything is re-encoded to WebP, sized down the wire with srcset, and blurred-up while it loads. Our image proxy is SSRF-guarded and cached immutably for a year.',
      }),
      tag: t('pp-opt-rt-images-tag', { ns: 'c-rmh-research', defaultValue: 'WebP · srcset · blur-up' }),
    },
    {
      title: t('pp-opt-rt-realtime-title', { ns: 'c-rmh-research', defaultValue: 'Real-time without polling' }),
      body: t('pp-opt-rt-realtime-body', { ns: 'c-rmh-research',
        defaultValue:
          'The feed streams over Server-Sent Events instead of hammering the API on a timer, and a service worker serves immutable assets instantly, which keeps the app usable even offline.',
      }),
      tag: t('pp-opt-rt-realtime-tag', { ns: 'c-rmh-research', defaultValue: 'SSE · Service worker' }),
    },
  ];
}

export interface Stat {
  num: string;
  label: string;
}

export function getStats(t: T): Stat[] {
  return [
    { num: '292 KB', label: t('pp-opt-stat-payload', { ns: 'c-rmh-research', defaultValue: 'Active-language client payload, down from 866 KB' }) },
    { num: '~40 s', label: t('pp-opt-stat-build', { ns: 'c-rmh-research', defaultValue: 'Full production build across 7,830 modules' }) },
    { num: '50 ms', label: t('pp-opt-stat-intent', { ns: 'c-rmh-research', defaultValue: 'Intent-preload, before you even click' }) },
    { num: '40–110 s', label: t('pp-opt-stat-deploy', { ns: 'c-rmh-research', defaultValue: 'Trimmed from every changed deploy' }) },
  ];
}

export interface BuildFeature {
  title: string;
  body: string;
}

export function getBuildtime(t: T): BuildFeature[] {
  return [
    {
      title: t('pp-opt-bt-graph-title', { ns: 'c-rmh-research', defaultValue: 'One parallel build graph' }),
      body: t('pp-opt-bt-graph-body', { ns: 'c-rmh-research',
        defaultValue:
          'Images build as a single BuildKit DAG (COMPOSE_BAKE), folding the server build under the client build’s shadow for 30–90 seconds off every changed build.',
      }),
    },
    {
      title: t('pp-opt-bt-caches-title', { ns: 'c-rmh-research', defaultValue: 'Caches that survive' }),
      body: t('pp-opt-bt-caches-body', { ns: 'c-rmh-research',
        defaultValue:
          'The pnpm store, the Vite/Vinxi cache, and a shared BuildKit registry cache persist across builds, with disk-aware pruning that keeps the cache warm instead of nuking it.',
      }),
    },
    {
      title: t('pp-opt-bt-context-title', { ns: 'c-rmh-research', defaultValue: 'A lean build context' }),
      body: t('pp-opt-bt-context-body', { ns: 'c-rmh-research',
        defaultValue:
          'Half a gigabyte of static PDFs is served off-host, shrinking the build context from ~520 MB to ~30 MB. Images are smaller, pulls are faster and cold builds are far fewer.',
      }),
    },
    {
      title: t('pp-opt-bt-plugin-title', { ns: 'c-rmh-research', defaultValue: 'A compiler plugin we wrote' }),
      body: t('pp-opt-bt-plugin-body', { ns: 'c-rmh-research',
        defaultValue:
          'Our stub-server-files Vite plugin swaps server-only modules for stubs on the client, so Node-only dependency trees never reach the browser bundle. We also pre-filtered it to cut its own build cost.',
      }),
    },
    {
      title: t('pp-opt-bt-measured-title', { ns: 'c-rmh-research', defaultValue: 'Measured, never guessed' }),
      body: t('pp-opt-bt-measured-body', { ns: 'c-rmh-research',
        defaultValue:
          'Every stage is profiled (client 16 s, SSR 12 s, Nitro 7 s), so we optimize against real numbers and record what worked, and what didn’t.',
      }),
    },
  ];
}
