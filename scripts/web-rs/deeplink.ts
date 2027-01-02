/**
 * RMH Deeplink for the Rust server (`web-rs/crates/pages/company/src/brand_deeplink/`): every page drawn once, at build time,
 * by the React components themselves, so the markup, the equations (native MathML), the computed figures and the words
 * have one source. Each `t()` call is left as a mark in the markup with its key, English and values; the server puts the
 * reader's language in its place. Arabic writes some numbers with its own digits, so a page that differs for it is kept
 * twice. The walk's headlines (cut into letters by language) and the glossary (sorted and grouped by language) are marks
 * of their own, which Rust draws.
 */
import { createElement as h } from 'react';
import type { ReactNode } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { I18nextProvider } from 'react-i18next';
import {
  Outlet,
  RouterProvider,
  createMemoryHistory,
  createRootRoute,
  createRoute,
  createRouter,
} from '@tanstack/react-router';
import { createInstance } from 'i18next';
import DeeplinkLayout from '@/components/deeplink/Layout';
import { ClinicPage } from '@/components/deeplink/clinic/ClinicPage';
import { STATIONS } from '@/components/deeplink/clinic/stage/route';
import { AtlasPage } from '@/components/deeplink/pages/AtlasPage';
import { BibliographyPage } from '@/components/deeplink/pages/BibliographyPage';
import { CapabilitiesPage } from '@/components/deeplink/pages/CapabilitiesPage';
import { CapabilityPage } from '@/components/deeplink/pages/CapabilityPage';
import { CharterPage } from '@/components/deeplink/pages/CharterPage';
import { CoScientistPage } from '@/components/deeplink/pages/CoScientistPage';
import { EthicsPage } from '@/components/deeplink/pages/EthicsPage';
import HomePage from '@/components/deeplink/pages/HomePage';
import { InstrumentPage } from '@/components/deeplink/pages/InstrumentPage';
import { MethodsPage } from '@/components/deeplink/pages/MethodsPage';
import { OpenProblemsPage } from '@/components/deeplink/pages/OpenProblemsPage';
import { RegionPage } from '@/components/deeplink/pages/RegionPage';
import { defaultDriftResult } from '@/components/deeplink/math/kalman';
import { rackReadouts } from '@/components/deeplink/math/readouts';
import {
  CAPABILITY_HEADS,
  CAPABILITY_IDS,
  HOME_HEAD,
  PAGE_HEADS,
  REGION_HEADS,
  REGION_IDS,
  deeplinkTitle,
} from '@/lib/deeplink/site';

interface Word {
  k: string;
  d: string;
  v?: [string, string][];
}

/** A `t()` that says nothing but where it was asked: `\u{E000}<n>\u{E001}`. */
function marker(lang: string) {
  const words: Word[] = [];
  const t = (key: string, options: Record<string, unknown> = {}) => {
    const { defaultValue, ...vars } = options;
    const v = Object.entries(vars).map(([name, value]) => [name, String(value)] as [string, string]);
    words.push({ k: key, d: String(defaultValue), ...(v.length ? { v } : {}) });
    return `\u{E000}${words.length - 1}\u{E001}`;
  };
  const i18n = createInstance();
  void i18n.init({ lng: lang, resources: {}, initAsync: false, interpolation: { escapeValue: false } });
  i18n.getFixedT = (() => t) as unknown as typeof i18n.getFixedT;
  return { i18n, words };
}

const Glossary = () => h('i', { 'data-dl-glossary': '' });

async function render(path: string, lang: string) {
  const { i18n, words } = marker(lang);
  const root = createRootRoute({ component: Outlet });
  const site = createRoute({
    getParentRoute: () => root,
    path: 'deeplink',
    component: () => h(DeeplinkLayout, null, h(Outlet)),
  });
  const drift = defaultDriftResult();
  const readouts = rackReadouts();
  const page = (at: string, component: () => ReactNode, validateSearch?: () => object) =>
    createRoute({ getParentRoute: () => site, path: at, component, validateSearch });
  const Region = () => h(RegionPage, { id: path.split('/').at(-1) as (typeof REGION_IDS)[number] });
  const Capability = () => h(CapabilityPage, { id: path.split('/').at(-1) as (typeof CAPABILITY_IDS)[number] });
  const router = createRouter({
    routeTree: root.addChildren([
      site.addChildren([
        page('/', ClinicPage),
        page('overview', HomePage),
        page('bibliography', BibliographyPage),
        page('glossary', Glossary),
        page('charter', CharterPage),
        page('atlas/', AtlasPage, () => ({})),
        page('atlas/$region', Region),
        page(
          'capabilities/',
          () => h(CapabilitiesPage, { readouts }),
          () => ({}),
        ),
        page('capabilities/$id', Capability),
        page('co-scientist', () => h(CoScientistPage, { drift })),
        page('instrument', InstrumentPage),
        page('methods', MethodsPage),
        page('ethics', EthicsPage),
        page('open-problems', OpenProblemsPage),
      ]),
    ]),
    history: createMemoryHistory({ initialEntries: [path] }),
  });
  await router.load();
  let html = renderToStaticMarkup(h(I18nextProvider, { i18n }, h(RouterProvider, { router } as never)));
  // A component that throws leaves React's fallback in place of the page.
  if (html.includes('<!--$!-->') || !html.includes('dl-root')) throw new Error(`${path} did not render`);
  // The walk's headlines: React cuts each translated phrase into words and letters.
  html = html.replace(
    /(<h([12]) id="clinic-[a-z]+-h" class="dlc-h" aria-label="[^"]*"><span dir="auto">)([\s\S]*?)(<\/span><\/h\2>)/g,
    (_, open: string, _level, inner: string, close: string) => {
      const parts = [
        ...inner.matchAll(
          /(<span class="dlc-lt">)?<span class="dlc-w"[^>]*><span class="dlc-c"[^>]*>\u{E000}(\d+)\u{E001}/gu,
        ),
      ].map((m) => `${m[2]}${m[1] ? 'l' : ''}`);
      if (!parts.length) throw new Error(`${path}: a headline of the walk could not be read`);
      return `${open}\u{E002}${parts.join(',')}\u{E003}${close}`;
    },
  );
  return { html, words };
}

async function page(path: string, head: { title: string; description: string }) {
  const english = await render(path, 'en');
  const arabic = await render(path, 'ar');
  return {
    ...head,
    ...english,
    ...(arabic.html === english.html && JSON.stringify(arabic.words) === JSON.stringify(english.words)
      ? {}
      : { arabic }),
  };
}

/** One entry of `web-rs.json`'s `data` a page, named `dl<path>`. */
export async function deeplinkData() {
  const titled = (head: { title: string; description: string }) => ({
    title: deeplinkTitle(head.title),
    description: head.description,
  });
  const pages: [string, { title: string; description: string }][] = [
    ['/deeplink', HOME_HEAD],
    ...Object.entries(PAGE_HEADS).map(([slug, head]) => [`/deeplink/${slug}`, titled(head)] as [string, typeof head]),
    ...CAPABILITY_IDS.map(
      (id) => [`/deeplink/capabilities/${id}`, titled(CAPABILITY_HEADS[id])] as [string, typeof HOME_HEAD],
    ),
    ...REGION_IDS.map((id) => [`/deeplink/atlas/${id}`, titled(REGION_HEADS[id])] as [string, typeof HOME_HEAD]),
  ];
  const out: Record<string, unknown> = {};
  for (const [path, head] of pages) {
    out[`dl${path.slice('/deeplink'.length)}`] = {
      ...(await page(path, head)),
      // The walk counts metres along its route.
      ...(path === '/deeplink' ? { stations: STATIONS.map((s) => s.s) } : {}),
    };
  }
  return out;
}
