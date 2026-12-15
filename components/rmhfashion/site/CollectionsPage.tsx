/**
 * /rmh-fashion/collections — "The plan". The four collections are four places on the plan of a palace and its
 * gardens, and you read the season by walking the axis: an orthogonal site plan (the Hall of Mirrors with its
 * seventeen arches, a parterre, the Grand Canal as a cross, the Orangerie's curved wall, the Petit Trianon in the
 * park) with a rose path through 1 to 4 that draws as you scroll. Markers are real links; focusing or hovering
 * one lifts its Heideloff plate off the plan. Under the plan: the four rooms (the "fly through the galleries" control
 * stays), then the défilé, all sixteen looks in a native scroller.
 *
 * Still path: the whole path is drawn, every caption is shown, the scroller is a plain scroller.
 */
import { useEffect, useRef } from 'react';
import type { RefObject } from 'react';
import { useTranslation } from 'react-i18next';
import { Flythrough, FlythroughSection } from '@/components/venture-fx';
import { outfitForLook } from '@/lib/fashion/collections';
import { useCollections } from './copy';
import { FLink } from './shared';
import { FashionPlate } from './FashionPlate';
import { PLATES } from './plates';
import { motionStill } from '@/lib/appearance/prefs';

/** The walking path through the four places, in the data's own order (1 Glaces, 2 Trianon, 3 Nuit, 4 Orangerie). */
const WALK = 'M270 320C262 220 230 150 188 76C330 40 700 80 940 250L980 322C900 480 640 600 470 570';

/** Where each marker sits on the 1200 x 640 plan, in percent. */
const MARKS = [
  { x: 22.5, y: 50, side: 'end' },
  { x: 15.7, y: 11.9, side: 'end' },
  { x: 81.7, y: 50.3, side: 'start' },
  { x: 39.2, y: 89, side: 'end' },
] as const;

/** Seventeen arches along the Hall of Mirrors (y from 215 to 425). */
const ARCHES = Array.from({ length: 17 }, (_, i) => 215 + (i + 0.5) * (210 / 17));

/** A deterministic scatter of park trees: no random, so server and client agree. */
const TREES = Array.from({ length: 46 }, (_, i) => {
  const a = (i * 2.399963) % (Math.PI * 2);
  const r = 24 + ((i * 37) % 90);
  return { x: 170 + Math.cos(a) * r * 1.5, y: 84 + Math.sin(a) * r * 0.55 };
}).filter((p) => p.x > 30 && p.y > 24 && p.y < 150 && !(p.x > 160 && p.x < 215 && p.y > 56 && p.y < 98));

function Plan({ walk }: { walk: RefObject<SVGPathElement | null> }) {
  return (
    <svg className="pl-svg" viewBox="0 0 1200 640" fill="none" aria-hidden="true" focusable="false">
      <defs>
        <mask id="pl-walk-mask" maskUnits="userSpaceOnUse" x="0" y="0" width="1200" height="640">
          <path ref={walk} d={WALK} stroke="#fff" strokeWidth="14" pathLength="1" strokeDasharray="1" strokeDashoffset="0" />
        </mask>
        <pattern id="pl-water" width="8" height="8" patternUnits="userSpaceOnUse">
          <path d="M0 6Q2 4 4 6T8 6" stroke="currentColor" strokeWidth=".7" opacity=".5" />
        </pattern>
      </defs>
      {/* neatline */}
      <rect x="10" y="10" width="1180" height="620" stroke="currentColor" strokeWidth="1.5" />
      <rect x="16" y="16" width="1168" height="608" stroke="currentColor" strokeWidth=".6" />
      {/* the palace: two wings and the Hall of Mirrors on the garden front */}
      <g stroke="currentColor" strokeWidth="1.4">
        <path d="M44 172H250V232H290V412H250V470H44V410H214V232H44Z" />
        <rect x="250" y="215" width="40" height="210" strokeWidth="2" />
        <path d="M70 196H190M70 446H190M70 330H190" strokeWidth=".6" strokeDasharray="2 4" />
      </g>
      <g stroke="currentColor" strokeWidth="1">
        {ARCHES.map((y) => (
          <path key={y} d={`M250 ${y.toFixed(1)}h-9`} />
        ))}
      </g>
      {/* the parterre */}
      <g stroke="currentColor" strokeWidth=".8">
        <rect x="320" y="200" width="300" height="240" />
        <path d="M320 320H620M470 200V440" />
        {[0, 1, 2, 3].map((i) => (
          <rect key={i} x={336 + (i % 2) * 150} y={214 + Math.floor(i / 2) * 114} width="120" height="98" strokeDasharray="1 5" strokeLinecap="round" />
        ))}
        <circle cx="400" cy="320" r="22" />
        <circle cx="540" cy="320" r="22" />
        <circle cx="470" cy="320" r="8" />
      </g>
      {/* avenues of trees */}
      <g stroke="currentColor" strokeWidth="4" strokeLinecap="round" strokeDasharray="0 11">
        <path d="M300 190H640M300 450H640M650 296H1160M650 348H1160" />
      </g>
      {/* the Grand Canal and its cross-arm */}
      <g stroke="currentColor" strokeWidth="1.4">
        <rect x="660" y="308" width="500" height="28" />
        <rect x="968" y="170" width="28" height="300" />
      </g>
      <rect x="660" y="308" width="500" height="28" fill="url(#pl-water)" />
      <rect x="968" y="170" width="28" height="300" fill="url(#pl-water)" />
      {/* the Orangerie: a curved wall below the south parterre, with its two stairs */}
      <g stroke="currentColor" strokeWidth="2">
        <path d="M310 500Q470 620 630 500" />
        <path d="M322 496Q470 596 618 496" strokeWidth=".8" />
        <path d="M296 486l22 22M644 486l-22 22" strokeWidth="1.4" />
      </g>
      {/* the Petit Trianon in its park */}
      <rect x="178" y="64" width="22" height="22" stroke="currentColor" strokeWidth="1.5" />
      <rect x="184" y="70" width="10" height="10" stroke="currentColor" strokeWidth=".8" />
      <g stroke="currentColor" strokeWidth="1" opacity=".75">
        {TREES.map((p, i) => (
          <circle key={i} cx={p.x.toFixed(1)} cy={p.y.toFixed(1)} r={3 + (i % 3)} />
        ))}
      </g>
      {/* north, and a scale */}
      <g stroke="currentColor" strokeWidth="1.2">
        <path d="M1130 96V56M1121 70L1130 52L1139 70" />
        <path d="M1000 584H1150M1000 578V590M1075 580V588M1150 578V590" />
      </g>
      {/* the walk */}
      <path d={WALK} stroke="var(--p-accent)" strokeWidth="3.5" strokeDasharray="10 8" strokeLinecap="round" mask="url(#pl-walk-mask)" />
    </svg>
  );
}

export default function CollectionsPage() {
  const { t } = useTranslation('c-rmhfashion');
  const collections = useCollections();
  const frame = useRef<HTMLDivElement>(null);
  const walk = useRef<SVGPathElement>(null);

  // The path draws as the plan is scrolled past: one attribute write per frame, none when nothing moves.
  useEffect(() => {
    const el = frame.current;
    const path = walk.current;
    if (!el || !path || motionStill()) return;
    let raf = 0;
    const draw = () => {
      raf = 0;
      const r = el.getBoundingClientRect();
      const vh = window.innerHeight;
      const p = Math.min(1, Math.max(0.16, (vh * 0.62 - r.top) / (r.height * 0.95)));
      path.setAttribute('stroke-dashoffset', String(1 - p));
    };
    const onScroll = () => {
      if (!raf) raf = requestAnimationFrame(draw);
    };
    draw();
    window.addEventListener('scroll', onScroll, { passive: true });
    return () => {
      window.removeEventListener('scroll', onScroll);
      if (raf) cancelAnimationFrame(raf);
    };
  }, []);

  return (
    <div className="pl">
      <header className="pl-head fx-wrap">
        <p className="fx-caps pl-kicker">{t('nav.collections', { defaultValue: 'Collections' })}</p>
        <h1 className="pl-title fx-stitch-under">{t('collections.title', { defaultValue: 'Four rooms of a palace' })}</h1>
        <div className="pl-head-row">
          <p className="pl-sub fx-caps">{t('collections.script', { defaultValue: 'Quatre collections, seize silhouettes' })}</p>
          <p className="pl-lede">
            {t('collections.lede', {
              defaultValue:
                'Each collection is named for a room or a garden at Versailles and dressed for what happened there: a mirrored gallery, a model farm, a night of fireworks, a glasshouse in winter. Four looks each, every one dressable on the 3D figure.',
            })}
          </p>
        </div>
      </header>

      <section className="fx-wrap pl-plan" aria-label={t('collections.plan-label', { defaultValue: 'Plan of the palace and its gardens, with the four collections marked' })}>
        <div ref={frame} className="pl-frame">
          <Plan walk={walk} />
          {collections.map((c, i) => {
            const m = MARKS[i]!;
            return (
              <FLink
                key={c.id}
                to={`/rmh-fashion/collections/${c.id}`}
                className="pl-mark"
                data-side={m.side}
                style={{ left: `${m.x}%`, top: `${m.y}%` }}
                aria-label={t('collections.mark-label', { defaultValue: '{{n}}. {{name}}, {{season}}: open the collection', n: i + 1, name: c.copy.name, season: c.copy.season })}
              >
                <span className="pl-n" aria-hidden="true">
                  {i + 1}
                </span>
                <span className="pl-mark-name" aria-hidden="true">
                  {c.copy.name}
                </span>
                <span className="pl-pop" aria-hidden="true">
                  <img suppressHydrationWarning src={PLATES[c.id].src} width={PLATES[c.id].width} height={PLATES[c.id].height} alt="" loading="lazy" decoding="async" />
                  <span className="pl-pop-season fx-caps">{c.copy.season}</span>
                  <span className="pl-pop-motto">{c.copy.motto}</span>
                </span>
              </FLink>
            );
          })}
        </div>
        <ol className="pl-legend">
          {collections.map((c, i) => (
            <li key={c.id}>
              <span className="pl-n pl-n-sm" aria-hidden="true">
                {i + 1}
              </span>
              <div>
                <p className="pl-legend-season fx-caps">{c.copy.season}</p>
                <FLink to={`/rmh-fashion/collections/${c.id}`} className="pl-legend-name fx-link">
                  {c.copy.name}
                </FLink>
                <p className="pl-legend-motto">{c.copy.motto}</p>
              </div>
            </li>
          ))}
        </ol>
      </section>

      <section className="fx-wrap pl-rooms" aria-label={t('collections.list-label', { defaultValue: 'The collections' })}>
        <Flythrough
          enterLabel={t('collections.fly-on', { defaultValue: 'Fly through the galleries' })}
          exitLabel={t('collections.fly-off', { defaultValue: 'Back to the page' })}
          navLabel={t('collections.fly-nav', { defaultValue: 'Collections' })}
          toggleClassName="fx-btn pl-fly"
        >
          {collections.map((c, i) => (
            <FlythroughSection key={c.id} label={c.copy.name} className="pl-room">
              <img
              suppressHydrationWarning
                className="pl-room-plate"
                src={PLATES[c.id].src}
                width={PLATES[c.id].width}
                height={PLATES[c.id].height}
                alt=""
                loading="lazy"
                decoding="async"
              />
              <div className="pl-room-copy">
                <p className="fx-caps pl-room-meta">
                  {String(i + 1).padStart(2, '0')} · {c.copy.season}
                </p>
                <h2 className="pl-room-name">
                  <FLink to={`/rmh-fashion/collections/${c.id}`} className="fx-link">
                    {c.copy.name}
                  </FLink>
                </h2>
                <p className="pl-room-motto">{c.copy.motto}</p>
                <p className="pl-room-lede">{c.copy.lede}</p>
                <FLink to={`/rmh-fashion/collections/${c.id}`} className="fx-btn">
                  {t('collections.open', { defaultValue: 'Open the collection' })}
                </FLink>
              </div>
            </FlythroughSection>
          ))}
        </Flythrough>
      </section>

      <section className="pl-defile" aria-labelledby="rmhf-runway">
        <div className="fx-wrap">
          <p className="fx-caps pl-kicker">{t('collections.runway-kicker', { defaultValue: 'The défilé' })}</p>
          <h2 id="rmhf-runway" className="pl-h2">
            {t('collections.runway-heading', { defaultValue: 'Every look, in order.' })}
          </h2>
        </div>
        <ol className="pl-strip" aria-label={t('collections.runway-label', { defaultValue: 'All sixteen looks' })} tabIndex={0}>
          {collections.flatMap((c) => c.looks.map((l) => ({ c, l }))).map(({ c, l }, i) => (
            <li key={l.look.id}>
              <FLink to={`/rmh-fashion/collections/${c.id}`} hash={l.look.id} className="pl-look">
                <span className="pl-look-no fx-caps">{String(i + 1).padStart(2, '0')}</span>
                <span className="pl-look-frame">
                  <FashionPlate outfit={outfitForLook(l.look.id)} />
                </span>
                <span className="pl-look-name">{l.copy.name}</span>
                <span className="pl-look-col fx-caps">{c.copy.name}</span>
              </FLink>
            </li>
          ))}
        </ol>
        <div className="fx-wrap pl-back">
          <FLink to="/rmh-fashion/studio" className="fx-btn fx-btn-solid">
            {t('home.cta-studio', { defaultValue: 'Enter the studio' })}
          </FLink>
        </div>
      </section>
    </div>
  );
}
