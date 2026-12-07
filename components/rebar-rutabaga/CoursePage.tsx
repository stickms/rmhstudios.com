/**
 * One course, as a specimen: its sphere pinned at its own scale and in its own colour (the food's, on a stage tinted
 * to it) while the datasheet, on the site's steel, scrolls past, and you can bite it. The name is set in Besley, whose
 * size is the sphere's diameter and whose weight is its serving temperature, so the type itself carries two facts.
 * Split screen; on a phone the stage is a sticky band on top and the sheet scrolls under it.
 */
import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { TFunction } from 'i18next';
import { COURSES } from '@/lib/rebar-rutabaga/menu';
import type { CourseId } from '@/lib/rebar-rutabaga/course-ids';
import { courseThemeVars } from '@/lib/rebar-rutabaga/theme';
import { titleSize, weightAxis } from '@/lib/rebar-rutabaga/specimen';
import { courseText, juicePairing, techniqueText } from './copy';
import { RrLink } from './shared';
import { Specimen } from './Specimen';
import { prefersReducedMotion } from './motion/prefers';

/** Where each course's main ingredient comes from. Keys match `Course.id`. */
function origin(id: CourseId, t: TFunction): string {
  switch (id) {
    case 'birch-caviar':
      return t('c-rebar-rutabaga:origin.birch-caviar', {
        defaultValue: 'A stand of 140 birches north of Alingsås, 45 km away, tapped for eleven days each April. Forty litres of sap reduce to one of syrup.',
      });
    case 'rye-espuma':
      return t('c-rebar-rutabaga:origin.rye-espuma', {
        defaultValue: 'Rye stone-milled in Västergötland; butter churned in the kitchen every Tuesday from cream that left the farm on Monday.',
      });
    case 'oyster-reverse':
      return t('c-rebar-rutabaga:origin.oyster-reverse', {
        defaultValue: 'Flat oysters from the Bohuslän coast, 150 km north, lifted by hand and here within the day. October to April only.',
      });
    case 'rutabaga-400':
      return t('c-rebar-rutabaga:origin.rutabaga-400', {
        defaultValue: 'Swedes from one field outside Varberg, buried in grey salt in the foundry’s old oil store. Each batch is started 400 days before it is served.',
      });
    case 'cod-nitro':
      return t('c-rebar-rutabaga:origin.cod-nitro', {
        defaultValue: 'Line-caught Skagerrak cod, bought whole at the Göteborg fish auction; the collars are the part we ask for. Barley koji grown in the kitchen.',
      });
    case 'marrow-pearls':
      return t('c-rebar-rutabaga:origin.marrow-pearls', {
        defaultValue: 'Marrow bones from a Halland butcher who keeps them back for us on Wednesdays; lingonberries picked in Dalsland and frozen in September.',
      });
    case 'reindeer-smoke':
      return t('c-rebar-rutabaga:origin.reindeer-smoke', {
        defaultValue: 'Reindeer from a Sámi herding family near Sarek, 1,100 km north, aged twenty-one days in our own room. Juniper cut on the west coast.',
      });
    case 'cloudberry-frozen':
      return t('c-rebar-rutabaga:origin.cloudberry-frozen', {
        defaultValue: 'Cloudberries from one family in Norrbotten who pick in August and will not tell us where. They arrive frozen, by bus.',
      });
    default:
      return t('c-rebar-rutabaga:origin.gravel', {
        defaultValue: 'Chocolate made from the bean in Göteborg; buckwheat and black malt from the brewery that also pours the pilsner.',
      });
  }
}


/** m:ss */
const clock = (s: number) => `${Math.floor(s / 60)}:${String(Math.round(s % 60)).padStart(2, '0')}`;

/** The bath as a ring that fills as you scroll past it; with no motion it is drawn full and says its time. */
function BathRing({ sec }: { sec: number }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const box = useRef<HTMLDivElement>(null);
  const arc = useRef<SVGCircleElement>(null);
  const label = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    const el = box.current;
    if (!el || sec === 0 || prefersReducedMotion()) return;
    let on = false;
    let raf = 0;
    const paint = () => {
      raf = 0;
      const r = el.getBoundingClientRect();
      const p = Math.min(1, Math.max(0, (window.innerHeight - r.top) / (window.innerHeight * 0.75)));
      arc.current?.setAttribute('stroke-dashoffset', String(1 - p));
      if (label.current) label.current.textContent = clock(sec * p);
    };
    const onScroll = () => {
      if (!raf) raf = requestAnimationFrame(paint);
    };
    const io = new IntersectionObserver(([e]) => {
      on = !!e?.isIntersecting;
      if (on) {
        window.addEventListener('scroll', onScroll, { passive: true });
        onScroll();
      } else window.removeEventListener('scroll', onScroll);
    });
    io.observe(el);
    return () => {
      io.disconnect();
      window.removeEventListener('scroll', onScroll);
      cancelAnimationFrame(raf);
    };
  }, [sec]);
  return (
    <div ref={box} className="rp-ring">
      <svg viewBox="0 0 120 120" width="120" height="120" aria-hidden="true">
        <circle cx="60" cy="60" r="52" fill="none" stroke="var(--p-muted)" strokeOpacity="0.4" strokeWidth="6" />
        <circle ref={arc} cx="60" cy="60" r="52" fill="none" stroke="var(--p-accent)" strokeWidth="6" pathLength={1} strokeDasharray="1" strokeDashoffset="0" transform="rotate(-90 60 60)" />
      </svg>
      <span ref={label} className="rp-ring-n">
        {sec === 0 ? '·' : clock(sec)}
      </span>
      <span className="rp-ring-k">
        {sec === 0
          ? t('course.noBath', { defaultValue: 'No bath: set by cold or folded in' })
          : t('course.bathTime', { defaultValue: 'Time in the bath: {{time}}', time: clock(sec) })}
      </span>
    </div>
  );
}

/** Four hundred days in salt, a tick a day, the last fourteen lit by the candle. */
function SaltStrip() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const old: string[] = [];
  const fresh: string[] = [];
  for (let d = 0; d < 400; d++) (d >= 386 ? fresh : old).push(`M${d * 2 + 1} 0v${d % 10 === 0 ? 18 : 10}`);
  return (
    <figure className="rp-salt">
      <svg viewBox="0 0 800 20" preserveAspectRatio="none" aria-hidden="true" width="100%" height="20">
        <path d={old.join('')} stroke="var(--p-muted)" strokeWidth="1" />
        <path d={fresh.join('')} stroke="var(--rr-candle)" strokeWidth="1.6" />
      </svg>
      <figcaption>{t('course.salt', { defaultValue: '400 days in salt, a tick a day. The last fourteen are lit.' })}</figcaption>
    </figure>
  );
}

export function CoursePage({ id }: { id: CourseId }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const [bitten, setBitten] = useState(false);
  const index = COURSES.findIndex((c) => c.id === id);
  const course = COURSES[index]!;
  const text = courseText(id, t);
  const tech = techniqueText(course.technique, t);
  const prev = COURSES[index - 1];
  const next = COURSES[index + 1];
  const size = titleSize(course.diameterMm);
  const wght = weightAxis(course.tempC);

  const facts: [string, string][] = [
    [t('course.technique', { defaultValue: 'Technique' }), tech.name],
    [t('course.diameter', { defaultValue: 'Diameter' }), t('site.course.mm', { defaultValue: '{{mm}} mm', mm: course.diameterMm })],
    [t('course.served', { defaultValue: 'Served at' }), t('site.course.temp', { defaultValue: '{{temp}} °C', temp: course.tempC })],
    [t('course.bath', { defaultValue: 'The bath' }), text.bath],
    [t('course.wine', { defaultValue: 'In the glass' }), text.pairing],
    [t('course.juice', { defaultValue: 'Juice pairing' }), juicePairing(id, t)],
    [t('course.allergens', { defaultValue: 'Allergens' }), text.allergens],
  ];

  return (
    <div className="rp-page rp-site rp-p-course" data-frozen={course.technique === 'frozen-reverse' ? 'true' : 'false'} style={courseThemeVars(id)}>
      <div className="rp-course">
        <aside className="rp-stage" aria-label={t('course.stage', { defaultValue: 'Specimen' })}>
          <Specimen id={id} technique={course.technique} diameterMm={course.diameterMm} tempC={course.tempC} bitten={bitten} />
          <div className="rp-stage-foot">
            <button type="button" className="rp-btn rp-bite" aria-pressed={bitten} onClick={() => setBitten((b) => !b)}>
              {bitten ? t('course.biteBack', { defaultValue: 'Put it back' }) : t('course.bite', { defaultValue: 'Bite' })}
            </button>
            <p className="rp-bite-note" aria-live="polite">
              {bitten
                ? t('course.bitten', { defaultValue: 'The skin gives at {{temp}} °C and the middle is liquid again.', temp: course.tempC })
                : t('course.intact', { defaultValue: 'Intact. It holds for about four minutes at the table.' })}
            </p>
          </div>
        </aside>

        <article className="rp-sheet" aria-labelledby="rp-course-title">
          <header className="rp-sheet-head">
            <span className="rp-ghost-no" aria-hidden="true">
              {String(course.no).padStart(2, '0')}
            </span>
            <p className="rp-kicker">{t('course.kicker', { defaultValue: 'Course {{no}} of nine', no: course.no })}</p>
            <h1 id="rp-course-title" className="rp-course-title" style={{ fontSize: `max(24px, min(${size}px, ${((size / 96) * 10.5).toFixed(2)}vw))`, fontWeight: wght }}>
              {text.name}
            </h1>
            <p className="rp-axes">
              {t('course.axes2', { defaultValue: 'Type size from the {{mm}} mm sphere · weight {{wt}} from {{temp}} °C', wt: wght, mm: course.diameterMm, temp: course.tempC })}
            </p>
            {course.signature ? <p className="rp-flag">{t('menu.signature', { defaultValue: 'The one on the sign' })}</p> : null}
            {course.signature ? <SaltStrip /> : null}
            <p className="rp-lede">{text.blurb}</p>
          </header>

          <dl className="rp-facts">
            {facts.map(([k, v]) => (
              <div key={k}>
                <dt>{k}</dt>
                <dd>{v}</dd>
              </div>
            ))}
          </dl>

          <section className="rp-block" aria-labelledby="rp-how">
            <div className="rp-rule" aria-hidden="true" />
            <p className="rp-kicker">{t('course.howKicker', { defaultValue: 'How it is set' })}</p>
            <h2 id="rp-how" className="rp-h2">
              {tech.name}
            </h2>
            <div className="rp-how">
              <BathRing sec={course.bathSec} />
              <div>
                <p>{tech.body}</p>
                <p>
                  <RrLink to="/rebar-rutabaga/kitchen" className="rp-textlink">
                    {t('course.kitchenLink', { defaultValue: 'All six techniques, in the kitchen' })}
                  </RrLink>
                </p>
              </div>
            </div>
          </section>

          <section className="rp-block" aria-labelledby="rp-from">
            <div className="rp-rule" aria-hidden="true" />
            <p className="rp-kicker">{t('course.fromKicker', { defaultValue: 'Where it comes from' })}</p>
            <h2 id="rp-from" className="rp-h2">
              {t('course.fromTitle', { defaultValue: 'The producer' })}
            </h2>
            <p>{origin(id, t)}</p>
          </section>

          <nav className="rp-pn" aria-label={t('course.navLabel', { defaultValue: 'Neighbouring courses' })}>
            {prev ? (
              <RrLink to={`/rebar-rutabaga/menu/${prev.id}`}>
                <span className="rp-kicker">{t('course.prev', { defaultValue: 'Before it, course {{no}}', no: prev.no })}</span>
                <span className="rp-pn-name">{courseText(prev.id, t).name}</span>
              </RrLink>
            ) : (
              <RrLink to="/rebar-rutabaga/menu">
                <span className="rp-kicker">{t('course.start', { defaultValue: 'The first course' })}</span>
                <span className="rp-pn-name">{t('course.backToMenu', { defaultValue: 'Back to the bill of fare' })}</span>
              </RrLink>
            )}
            {next ? (
              <RrLink to={`/rebar-rutabaga/menu/${next.id}`} className="rp-pn-next">
                <span className="rp-kicker">{t('course.next', { defaultValue: 'After it, course {{no}}', no: next.no })}</span>
                <span className="rp-pn-name">{courseText(next.id, t).name}</span>
              </RrLink>
            ) : (
              <RrLink to="/rebar-rutabaga/cellar" className="rp-pn-next">
                <span className="rp-kicker">{t('course.end', { defaultValue: 'The last course' })}</span>
                <span className="rp-pn-name">{t('course.toCellar', { defaultValue: 'Then coffee, or the cellar' })}</span>
              </RrLink>
            )}
          </nav>

          <p className="rp-close">{t('course.closingLine', { defaultValue: 'It holds for four minutes at the table. Come and see.' })}</p>
          <p>
            <RrLink to="/rebar-rutabaga/reservations" className="rp-btn rp-btn-solid">
              {t('site.closing.reserve', { defaultValue: 'Take a table' })}
            </RrLink>
          </p>
        </article>
      </div>
    </div>
  );
}
