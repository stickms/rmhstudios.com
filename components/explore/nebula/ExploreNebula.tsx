/**
 * Explore's landing view as a NEBULA: the map of the site (`lib/explore-index.ts`) drawn as a region of space that
 * runs from the stem to the window's far edge, one window tall, under a sky that runs to both edges of the window and
 * up behind the page's head (nebula.css). Every kind of place is a planet, the things in it are
 * moons on orbits around it, and filaments of light tie the planets together. It opens with a supernova and closes,
 * when the reader leaves Explore from it, into a black hole (./engine.ts says what moves and what it costs).
 *
 * Owner, 2026-12-14: "i want the 'everything' or explore page to be a full-screen (sidebar can still be there)
 * 'nebula' experience with interconnected graphs, nodes, etc, that react and scroll [...] an 'expansive' supernova-like
 * opening/navigation to animation and like a blackhole-style closing/navigate-away animation". That supersedes the
 * 2026-12-08 call that kept Explore in the reading column: the stage is the one part of the page wider than it, and the
 * margin steps aside for it (`NoMargin`); the sections after it are in the column as on every page.
 *
 * References (docs/design-sources.md SR1): Securing Space (securingspace.earth) for constellation lines of light
 * between bright points on a deep blue field; Space Advisor (space-advisor.ca) for places as bodies in space that the
 * camera falls towards; NASA Spacecrafts (nasaspacecraft.com) for a catalog read as objects in orbit. Ideas only; no
 * code, image or asset of theirs is used.
 *
 * Every planet and moon is a real link, in reading order (a planet, then its moons), placed by CSS at its seat so the
 * server HTML is the map; the engine moves each by `translate` with its drawing. Pointing at or focusing a planet or
 * a moon lights its cluster (the stylesheet with `:has()`, the engine for the drawing).
 */
import type { CSSProperties, ReactNode } from 'react';
import { Link, useBlocker } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { formatCount } from '@/lib/utils';
import type { ExploreIndexModel, IndexHub } from '@/lib/explore-index';
import { NoMargin } from '@/components/shell/NoMargin';
import { exploreSectionHref, useHubLabels, useStatCaption } from '../ExploreIndex';
import { collapseNebula, nebulaCanvas } from './ref';
import './nebula.css';

type Seat = CSSProperties & Record<'--x' | '--y' | '--tx' | '--ty', number>;

/** An internal path renders as a router link; anything else (an off-site entry) as a plain anchor. */
function Body({
  href,
  node,
  className,
  style,
  flip,
  children,
}: {
  href: string;
  node: string;
  className: string;
  style: Seat;
  flip: boolean;
  children: ReactNode;
}) {
  const props = { className, style, 'data-xn-node': node, 'data-flip': flip ? '' : undefined };
  const q = href.indexOf('?');
  return href.startsWith('/') ? (
    <Link
      to={(q < 0 ? href : href.slice(0, q)) as string}
      search={q < 0 ? undefined : (Object.fromEntries(new URLSearchParams(href.slice(q + 1))) as never)}
      {...props}
    >
      {children}
    </Link>
  ) : (
    <a href={href} rel="noopener" {...props}>
      {children}
    </a>
  );
}

const seat = (wide: { x: number; y: number }, tall: { x: number; y: number }): Seat => ({
  '--x': wide.x,
  '--y': wide.y,
  '--tx': tall.x,
  '--ty': tall.y,
});

/**
 * A hub and its moons. The hub opens its section of Explore on its own (owner, 2026-12-18: "clicking the galaxy doesnt
 * take you to the section; games should also take you to the section and not the page right away"); a moon is a
 * thing, and goes to its own page.
 */
function Planet({ hub, n, label }: { hub: IndexHub; n: number; label: string }) {
  return (
    <div className="xn-cluster" data-hub={hub.id} style={{ '--i': n } as CSSProperties}>
      <Body
        href={exploreSectionHref(hub.id)}
        node={`h${n}`}
        className="xn-node xn-hub"
        style={seat(hub.wide, hub.tall)}
        flip={hub.wide.x > 780}
      >
        <span className="xn-label xn-hub__label">
          {label} <span className="xn-hub__count">{formatCount(hub.total)}</span>
        </span>
      </Body>
      {hub.leaves.map((leaf, j) => (
        <Body
          key={leaf.key}
          href={leaf.href}
          node={`h${n}l${j}`}
          className="xn-node xn-moon"
          style={seat(leaf.wide, leaf.tall)}
          flip={leaf.wide.x > 700}
        >
          {leaf.image ? (
            <img
              className={leaf.round ? 'xn-moon__pic xn-moon__pic--round' : 'xn-moon__pic'}
              src={leaf.image}
              alt=""
              width={20}
              height={20}
              loading="lazy"
              decoding="async"
            />
          ) : null}
          <span className="xn-label xn-moon__label">{leaf.title}</span>
        </Body>
      ))}
    </div>
  );
}

export function ExploreNebula({ model }: { model: ExploreIndexModel }) {
  const { t } = useTranslation('site');
  const labels = useHubLabels();
  const caption = useStatCaption();
  // Leaving Explore from the stage closes it into the black hole first (at once under Still, or when the stage is out
  // of sight). The wait is the closing's length (COLLAPSE_MS), and the next page's data loads on the link's intent.
  // The closing leaves its dark over the page, and the next page comes up through it (lib/orbit-dusk.ts).
  useBlocker({
    shouldBlockFn: async ({ current, next }) => {
      if (next.pathname !== current.pathname) await collapseNebula(next.pathname);
      return false;
    },
    enableBeforeUnload: false,
  });
  if (model.hubs.length === 0) return null;
  return (
    <section className="xn" data-xn="" aria-labelledby="explore-index-title">
      <NoMargin />
      <canvas className="xn-canvas" aria-hidden="true" ref={nebulaCanvas(model)} />
      <h2 id="explore-index-title" className="sr-only">
        {t('explore-index-title', { defaultValue: 'Everything on RMH Studios' })}
      </h2>
      <nav className="xn-map" aria-label={t('explore-index-map', { defaultValue: 'Map of the site' })}>
        {/* The engine moves this wrapper with the camera's parallax and shake, on the compositor (nebula.css). */}
        <div className="xn-map__drift">
          {model.hubs.map((hub, i) => (
            <Planet key={hub.id} hub={hub} n={i} label={labels[hub.id]} />
          ))}
        </div>
      </nav>
      {model.stats.length > 0 && (
        <ul className="xn-stats">
          {model.stats.map((stat) => (
            <li key={stat.id} className="xn-label xn-stat">
              {caption(stat)}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
