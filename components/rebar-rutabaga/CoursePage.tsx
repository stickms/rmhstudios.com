/**
 * One course, as a plate: its numeral in blackletter, its sphere drawn to scale
 * on a pewter charger (the pearl swells to its true size as the plate scrolls
 * by), what it is, how it is set, what is poured with it, what is in it, where
 * it comes from, and the courses either side.
 */
import { useTranslation } from 'react-i18next';
import type { TFunction } from 'i18next';
import { COURSES } from '@/lib/rebar-rutabaga/menu';
import type { CourseId } from '@/lib/rebar-rutabaga/course-ids';
import { courseText, juicePairing, techniqueText } from './copy';
import { Cartouche, Frame, Pearl, PeelRule } from './ornament';
import { ClosingBand, RrLink, SectionHead } from './shared';
import { useGsapScope } from './motion/useGsapScope';
import { PIN_QUERY } from './motion/prefers';

/** The charger the sphere is drawn on is this many millimetres across, so 38 mm fills just under half of it. */
export const CHARGER_MM = 80;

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

export function CoursePage({ id }: { id: CourseId }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const index = COURSES.findIndex((c) => c.id === id);
  const course = COURSES[index]!;
  const text = courseText(id, t);
  const tech = techniqueText(course.technique, t);
  const prev = COURSES[index - 1];
  const next = COURSES[index + 1];
  const share = course.diameterMm / CHARGER_MM;

  const ref = useGsapScope<HTMLElement>(({ gsap, root }) => {
    const mm = gsap.matchMedia();
    mm.add(PIN_QUERY, () => {
      gsap.fromTo(
        root.querySelector('.rr-scale-pearl'),
        { scale: 0.15, opacity: 0.4 },
        {
          scale: 1,
          opacity: 1,
          ease: 'power2.out',
          scrollTrigger: { trigger: root.querySelector('.rr-scale'), start: 'top 85%', end: 'center 45%', scrub: 0.6 },
        },
      );
    });
    return () => mm.revert();
  }, [id]);

  return (
    <>
      <section className="rr-phead" ref={ref} aria-labelledby="rr-course-title">
        <div className="rr-phead-light" aria-hidden="true" />
        <div className="rr-wrap rr-course">
          <Frame as="figure" className="rr-course-plate">
            <span className="rr-course-no" aria-hidden="true">
              {course.no}
            </span>
            <div className="rr-scale">
              <Pearl course={id} className="rr-scale-pearl" style={{ ['--size' as string]: `${Math.max(3, share * 100)}%` }} />
            </div>
            <figcaption className="rr-scale-bar">
              <span style={{ ['--bar' as string]: `calc(min(340px, 66vw) * ${10 / CHARGER_MM})` }} aria-hidden="true" />
              <span>{t('course.scale', { defaultValue: '10 mm, at the scale of the sphere above' })}</span>
            </figcaption>
          </Frame>
          <div className="rr-phead-text">
            <Cartouche>
              {t('course.kicker', { defaultValue: 'Course {{no}} of nine', no: course.no })}
            </Cartouche>
            <h1 className="rr-display" id="rr-course-title">
              {text.name}
            </h1>
            {course.signature ? <p className="rr-bill-sig">{t('menu.signature', { defaultValue: 'The one on the sign' })}</p> : null}
            <p className="rr-lede">{text.blurb}</p>
            <dl className="rr-facts" style={{ width: '100%', marginBlockStart: 12 }}>
              <div>
                <dt>{t('course.technique', { defaultValue: 'Technique' })}</dt>
                <dd>{tech.name}</dd>
              </div>
              <div>
                <dt>{t('course.diameter', { defaultValue: 'Diameter' })}</dt>
                <dd>{t('site.course.mm', { defaultValue: '{{mm}} mm', mm: course.diameterMm })}</dd>
              </div>
              <div>
                <dt>{t('course.served', { defaultValue: 'Served at' })}</dt>
                <dd>{t('site.course.temp', { defaultValue: '{{temp}} °C', temp: course.tempC })}</dd>
              </div>
              <div>
                <dt>{t('course.bath', { defaultValue: 'The bath' })}</dt>
                <dd>{text.bath}</dd>
              </div>
              <div>
                <dt>{t('course.wine', { defaultValue: 'In the glass' })}</dt>
                <dd>{text.pairing}</dd>
              </div>
              <div>
                <dt>{t('course.juice', { defaultValue: 'Juice pairing' })}</dt>
                <dd>{juicePairing(id, t)}</dd>
              </div>
              <div>
                <dt>{t('course.allergens', { defaultValue: 'Allergens' })}</dt>
                <dd>{text.allergens}</dd>
              </div>
            </dl>
          </div>
        </div>
      </section>

      <section className="rr-section rr-section-tight">
        <div className="rr-wrap rr-split rr-split-even">
          <div>
            <SectionHead kicker={t('course.howKicker', { defaultValue: 'How it is set' })} title={tech.name} />
            <p className="rr-body">{tech.body}</p>
            <p style={{ marginBlockStart: 18 }}>
              <RrLink to="/rebar-rutabaga/kitchen" className="rr-more rr-link">
                {t('course.kitchenLink', { defaultValue: 'All six techniques, in the kitchen' })}
              </RrLink>
            </p>
          </div>
          <div>
            <SectionHead kicker={t('course.fromKicker', { defaultValue: 'Where it comes from' })} title={t('course.fromTitle', { defaultValue: 'The producer' })} />
            <p className="rr-body">{origin(id, t)}</p>
          </div>
        </div>
        <div className="rr-wrap" style={{ marginBlockStart: 64 }}>
          <PeelRule />
          <nav className="rr-course-nav" aria-label={t('course.navLabel', { defaultValue: 'Neighbouring courses' })}>
            {prev ? (
              <RrLink to={`/rebar-rutabaga/menu/${prev.id}`}>
                <span className="rr-small">{t('course.prev', { defaultValue: 'Before it, course {{no}}', no: prev.no })}</span>
                <span className="rr-heading">{courseText(prev.id, t).name}</span>
              </RrLink>
            ) : (
              <RrLink to="/rebar-rutabaga/menu">
                <span className="rr-small">{t('course.start', { defaultValue: 'The first course' })}</span>
                <span className="rr-heading">{t('course.backToMenu', { defaultValue: 'Back to the bill of fare' })}</span>
              </RrLink>
            )}
            {next ? (
              <RrLink to={`/rebar-rutabaga/menu/${next.id}`} className="rr-course-nav-next">
                <span className="rr-small">{t('course.next', { defaultValue: 'After it, course {{no}}', no: next.no })}</span>
                <span className="rr-heading">{courseText(next.id, t).name}</span>
              </RrLink>
            ) : (
              <RrLink to="/rebar-rutabaga/cellar" className="rr-course-nav-next">
                <span className="rr-small">{t('course.end', { defaultValue: 'The last course' })}</span>
                <span className="rr-heading">{t('course.toCellar', { defaultValue: 'Then coffee, or the cellar' })}</span>
              </RrLink>
            )}
          </nav>
        </div>
      </section>
      <ClosingBand line={t('course.closingLine', { defaultValue: 'It holds for four minutes at the table. Come and see.' })} />
    </>
  );
}
