/**
 * RMH Deeplink's shell. The front page is the clinic walk, which brings its own header; every other page sits in the
 * clinic frame: the header, a strip that names the room the page belongs to and leads back to it, the page, and the
 * footer. The layout writes the leaf route's key on `.dl-root` (`data-dl-page`) and the page's sheet binds to it.
 * `children` is the page (the route's `<Outlet />`, or its error or not-found page, which also pass `status`).
 */
import { useEffect } from 'react';
import type { ReactNode } from 'react';
import { Outlet, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Footer, ClinicHeader, RoomStrip } from './Chrome';
import { roomOfPath } from './clinic/rooms';
import { useDeeplinkMorph } from './clinic/morph';

/** Leaf route id to page key. Anything else is an error or not-found page. */
const PAGE_KEYS: Readonly<Record<string, string>> = {
  '/deeplink/': 'clinic',
  '/deeplink/overview': 'index',
  '/deeplink/bibliography': 'bib',
  '/deeplink/glossary': 'gloss',
  '/deeplink/charter': 'charter',
  '/deeplink/atlas/': 'atlas',
  '/deeplink/atlas/$region': 'region',
  '/deeplink/capabilities/': 'caps',
  '/deeplink/capabilities/$id': 'cap',
  '/deeplink/co-scientist': 'cosci',
  '/deeplink/instrument': 'instrument',
  '/deeplink/methods': 'methods',
  '/deeplink/ethics': 'ethics',
  '/deeplink/open-problems': 'open',
};

export default function DeeplinkLayout({ children, status = false }: { children?: ReactNode; status?: boolean }) {
  const { t } = useTranslation('c-deeplink');
  const leaf = useRouterState({ select: (s) => s.matches.at(-1)?.routeId });
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const key = status ? 'status' : (PAGE_KEYS[leaf ?? ''] ?? 'status');
  const walk = key === 'clinic';
  const room = roomOfPath(pathname);
  useDeeplinkMorph();
  // The room a subpage belongs to is the room whose panel the morph grows from and shrinks back to (see `morph.ts`).
  useEffect(() => {
    if (!walk && !status) document.documentElement.dataset.dlRoom = room.id;
  }, [walk, status, room.id]);
  return (
    <div className="dl-root" data-dl-page={key} data-dl-scheme="clinic">
      <a className="dl-skip" href="#main">
        {t('skip', { defaultValue: 'Skip to content' })}
      </a>
      {walk ? null : <ClinicHeader />}
      {walk || status ? null : <RoomStrip room={room} />}
      <main id="main">{children ?? <Outlet />}</main>
      {walk ? null : <Footer />}
    </div>
  );
}
