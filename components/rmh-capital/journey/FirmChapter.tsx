/**
 * The journey's last chapter (Journey.tsx), at /rmh-capital/firm: who the firm is, on paper ground. Three screens, each
 * composed on the content box's 12 columns.
 *
 * 1. Who we are: on a desktop a pinned stack (tape/Stack.tsx, the model is Contact's offices): the section's plain name
 *    and, under it, the current city's picture beside the globe stay while the twelve offices, west to east, scroll up
 *    in the window beside them, each a row of name, local time and role; the globe turns to the current row and the
 *    picture changes to its city (Contact's office pictures, shown here too at the owner's request). On a phone a
 *    picture of people at work has a screen, and the offices (FirmOffices.tsx: the globe and twelve buttons) a screen
 *    of their own, "Our offices".
 * 2. Our principles: the name at the top left, the six under it in three columns of two across the whole width (a
 *    phone: one column on one screen).
 * 3. How the firm is run: one sentence and the links to Team, Our platform, History and Insights on the left, each row
 *    with one muted line; beside it, across a hairline, the close, "Talk to us.", one line and the journey's one
 *    Contact us button (a panel of its own on a desktop, sharing the stop; on a tall phone it stands under the rows on
 *    the same screen; on a short phone it has a screen and a stop of its own).
 *    The end panel follows it.
 *
 * It neither lists nor counts the businesses (the chapter before the transactions does) and says nothing of risk
 * systems, incentives or who can overrule whom: the one mention of risk on the journey is the principle that
 * reads "We understand a risk before we take it." On a phone the first screen holds the name and the picture.
 */
import { useSyncExternalStore } from 'react';
import { useTranslation } from 'react-i18next';
import { useAxes } from '../chrome/axes';
import { Ink } from '../ink/Ink';
import { Globe } from '../scene/globe/Globe';
import { Chapter } from '../tape/Chapter';
import { Panel } from '../tape/Panel';
import { Stack, StackItem } from '../tape/Stack';
import { useTapeState } from '../tape/store';
import { CapLink } from '../ui/CapLink';
import type { CapStaticTo } from '../ui/CapLink';
import { Cta } from '../ui/Cta';
import { OFFICE_AXIS, OFFICE_IDS, useClocks, useOffices } from '../ui/offices';
import { Plate } from '../ui/Plate';
import { FirmOffices } from './FirmOffices';

/**
 * The screen the chapter is composed for. A desktop is 820px wide and 31.25em tall or more; below it the chapter is
 * composed for a phone (the principles in one column on one screen). A tall phone (800px and up) has room for the close
 * under the rows of How the firm is run; a short one gives the close a screen of its own. The server renders the
 * desktop's.
 */
type Screen = 'desktop' | 'phone' | 'short';
const DESKTOP = '(min-width: 820px) and (not (max-height: 31.25em))';
const TALL = '(min-height: 800px)';
const subscribe = (cb: () => void) => {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return () => {};
  const qs = [window.matchMedia(DESKTOP), window.matchMedia(TALL)];
  for (const q of qs) q.addEventListener('change', cb);
  return () => {
    for (const q of qs) q.removeEventListener('change', cb);
  };
};
const screenNow = (): Screen => {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return 'desktop';
  if (window.matchMedia(DESKTOP).matches) return 'desktop';
  return window.matchMedia(TALL).matches ? 'phone' : 'short';
};
const serverScreen = (): Screen => 'desktop';

/** The stack of offices on a desktop's "Who we are". Its own id: Contact's stack is a different tape. */
export const FIRM_OFFICES_STACK_ID = 'firm-offices';
/** The meridians of the twelve rows, in order (one array for the page's life, so the globe is not told anew each render). */
const OFFICE_LONS: readonly number[] = OFFICE_AXIS.map((o) => o.lon);

export function FirmChapter() {
  const { t } = useTranslation('c-rmh-capital');
  const axes = useAxes();
  const screen = useSyncExternalStore(subscribe, screenNow, serverScreen);
  const desktop = screen === 'desktop';
  const offices = useOffices();
  const clock = useClocks();
  const current = useTapeState((s) => s.stacks[FIRM_OFFICES_STACK_ID]?.current ?? 0);
  /** Whether the close stands on its own panel (a desktop's, beside the run; a short phone's, a screen) or under the rows. */
  const closeApart = screen !== 'phone';

  const values = [
    {
      id: 'clients',
      title: t('value-clients-first-title', { defaultValue: 'Clients first' }),
      body: t('ax-firm-value-clients-first-body-r5', {
        defaultValue: 'We measure ourselves by our clients’ results.',
      }),
    },
    {
      id: 'risk',
      title: t('value-risk-discipline-title', { defaultValue: 'Risk discipline' }),
      body: t('ax-firm-value-risk-discipline-body-r3', {
        defaultValue: 'We understand a risk before we take it.',
      }),
    },
    {
      id: 'rigor',
      title: t('value-intellectual-rigor-title', { defaultValue: 'Intellectual rigor' }),
      body: t('ax-firm-value-rigor-body-r4', {
        defaultValue: 'We hire people who argue for the right answer.',
      }),
    },
    {
      id: 'integrity',
      title: t('ax-firm-value-integrity', { defaultValue: 'Integrity' }),
      body: t('ax-firm-value-integrity-conf-r5', {
        defaultValue: 'We keep our clients’ confidences.',
      }),
    },
    {
      id: 'one-firm',
      title: t('value-one-firm-title', { defaultValue: 'One firm' }),
      body: t('ax-firm-value-one-firm-body-r3', {
        defaultValue: 'Our bankers advise the client, whatever the product.',
      }),
    },
    {
      id: 'long-term',
      title: t('value-long-term-title', { defaultValue: 'The long term' }),
      body: t('ax-firm-value-long-term-r3', {
        defaultValue: 'We build relationships and careers to last.',
      }),
    },
  ];

  const reading: { to: CapStaticTo; title: string; line: string }[] = [
    {
      to: '/rmh-capital/team',
      title: t('ax-firm-link-team', { defaultValue: 'Team' }),
      line: t('ax-firm-row-team-r4', { defaultValue: 'Our business leaders.' }),
    },
    {
      to: '/rmh-capital/platform',
      title: t('ax-firm-link-platform', { defaultValue: 'Our platform' }),
      line: t('ax-firm-row-platform-r5', { defaultValue: 'How the six businesses work together.' }),
    },
    {
      to: '/rmh-capital/history',
      title: t('nav-history', { defaultValue: 'History' }),
      line: t('ax-firm-row-history-r5', { defaultValue: 'The firm since 1397.' }),
    },
    {
      to: '/rmh-capital/insights',
      title: t('nav-insights', { defaultValue: 'Insights' }),
      line: t('ax-firm-row-insights-r4', { defaultValue: 'Letters and views.' }),
    },
  ];

  const officesName = t('ax-contact-offices', { defaultValue: 'Our offices' });
  const whoName = t('ax-firm-h-who-r4', { defaultValue: 'Who we are' });
  const whoPicture = (
    <Plate
      name="photo-firm"
      sizes="(min-width: 820px) 46vw, 92vw"
      alt={t('ax-firm-photo-alt', {
        defaultValue:
          'Three people in silhouette talking at a high table in front of a wall of windows, with a row of canal houses across the street.',
      })}
    />
  );

  /** The close: Talk to us, one line and the journey's one Contact button. On a desktop it is the panel beside the run
   *  of the firm; on a phone it stands under the rows, on the same screen. */
  const close = (
    <div className="rc-firm-close">
      <Ink as="h2" id="rc-firm-close-title" className="rc-t-section">
        {t('ax-firm-close-heading-r3', { defaultValue: 'Talk to us.' })}
      </Ink>
      <p className="rc-firm-para">{t('ax-firm-close-line-r4', { defaultValue: 'One call reaches every business.' })}</p>
      <Cta to="/rmh-capital/contact" hero>
        {t('contact-us', { defaultValue: 'Contact us' })}
      </Cta>
    </div>
  );

  return (
    <Chapter
      id="firm"
      path="/rmh-capital/firm"
      label={t('ax-chrome-nav-firm', { defaultValue: 'Our firm' })}
      axis={{ label: axes.firm }}
      tone="paper"
      className="rc-firm"
    >
      {/* 1. Who we are. A desktop: a stack, the picture, the name and the globe pinned while the twelve offices scroll
          up beside them, west to east, and the globe turns to each. A phone: the name and the picture, then a screen of
          offices (below). */}
      {desktop ? (
        <Stack
          id={FIRM_OFFICES_STACK_ID}
          variant="scenes"
          pace="rows"
          className="rc-firm-stack"
          labelledBy="rc-firm-title"
          tick={t('ax-firm-tick-who-r3', { defaultValue: 'Who we are' })}
          x={OFFICE_AXIS[0].lon}
          aside={
            <div className="rc-firm-grid">
              <Ink as="h2" id="rc-firm-title" className="rc-t-section">
                {whoName}
              </Ink>
              {/* The twelve city pictures stand in one box; the current row's shows, the others wait under it. */}
              <div className="rc-firm-pic">
                {offices.map((o, i) => (
                  <Plate
                    key={o.id}
                    name={o.plate}
                    alt={i === current ? o.alt : ''}
                    sizes="(min-width: 820px) 28vw, 80vw"
                    className={i === current ? 'rc-firm-city-plate rc-firm-city-plate--on' : 'rc-firm-city-plate'}
                  />
                ))}
              </div>
              <div className="rc-firm-globe">
                {/* The globe follows the item on the reading line as a fraction (`at`): whole at each row's own stop,
                    between two rows' meridians while the tape moves between them. The lit pin follows the current row. */}
                <Globe
                  stackId={FIRM_OFFICES_STACK_ID}
                  office={OFFICE_IDS[current]}
                  stops={OFFICE_LONS}
                  className="rc-scene--fill"
                />
              </div>
            </div>
          }
        >
          {offices.map((o) => (
            <StackItem
              key={o.id}
              id={`firm-office-${o.id}`}
              tick={o.city}
              x={o.lon}
              labelledBy={`rc-firm-city-${o.id}`}
              className="rc-firm-office"
            >
              <div className="rc-firm-office-head">
                <h3 id={`rc-firm-city-${o.id}`} className="rc-t-title rc-firm-office-name">
                  {o.city}
                </h3>
                <p className="rc-t-figure rc-firm-office-time">{clock(o.zone)}</p>
              </div>
              <p className="rc-t-body rc-firm-office-role">{o.role}</p>
            </StackItem>
          ))}
        </Stack>
      ) : (
        <Panel
          size="screen"
          className="rc-firm-lead"
          labelledBy="rc-firm-title"
          tick={t('ax-firm-tick-who-r3', { defaultValue: 'Who we are' })}
        >
          <div className="rc-firm-grid">
            <div className="rc-firm-pic">{whoPicture}</div>
            <div className="rc-firm-text">
              <Ink as="h2" id="rc-firm-title" className="rc-t-section">
                {whoName}
              </Ink>
            </div>
          </div>
        </Panel>
      )}
      {desktop ? null : (
        <Panel size="screen" className="rc-firm-officesp" labelledBy="rc-firm-offices-title" tick={officesName}>
          <div className="rc-firm-offices-col">
            <Ink as="h2" id="rc-firm-offices-title" className="rc-t-section">
              {officesName}
            </Ink>
            <FirmOffices label={officesName} />
          </div>
        </Panel>
      )}

      {/* 2. Our principles: the name on the left, six on the right */}
      <Panel
        size="screen"
        className="rc-firm-values"
        labelledBy="rc-firm-values-title"
        tick={t('ax-firm-tick-values', { defaultValue: 'Our principles' })}
      >
        <div className="rc-firm-vgrid">
          <Ink as="h2" id="rc-firm-values-title" className="rc-t-section rc-firm-vhead">
            {t('ax-firm-values-title', { defaultValue: 'Our principles' })}
          </Ink>
          <ul className="rc-firm-vals">
            {values.map((v) => (
              <li key={v.id} className="rc-firm-val">
                <h3 className={desktop ? 'rc-t-title' : 'rc-t-head'}>{v.title}</h3>
                <p className="rc-firm-para">{v.body}</p>
              </li>
            ))}
          </ul>
        </div>
      </Panel>

      {/* 3. How the firm is run, and the close: two panels that share one screen (a screen each on a phone) */}
      <Panel
        size="screen"
        rest="edge"
        className="rc-firm-people"
        labelledBy="rc-firm-people-title"
        tick={t('ax-firm-tick-run', { defaultValue: 'How the firm is run' })}
      >
        <div className="rc-firm-people-text">
          <Ink as="h2" id="rc-firm-people-title" className="rc-t-section">
            {t('ax-firm-run-heading', { defaultValue: 'How the firm is run' })}
          </Ink>
          <p className="rc-firm-statement">
            {t('ax-firm-people-statement-r5', {
              defaultValue: 'Adaeze Okpara chairs the Operating Committee.',
            })}
          </p>
          <nav className="rc-firm-reading" aria-labelledby="rc-firm-people-title">
            <ul className="rc-firm-rows">
              {reading.map((l) => (
                <li key={l.to} className="rc-firm-row">
                  <CapLink to={l.to} className="rc-firm-link">
                    <span className="rc-t-title rc-firm-link-title">{l.title}</span>
                    <span className="rc-firm-link-line">{l.line}</span>
                  </CapLink>
                </li>
              ))}
            </ul>
          </nav>
          {closeApart ? null : close}
        </div>
      </Panel>
      {closeApart ? (
        <Panel
          size="screen"
          stop={!desktop}
          className="rc-firm-closep"
          labelledBy="rc-firm-close-title"
          tick={t('ax-firm-tick-close', { defaultValue: 'Talk to us' })}
        >
          {close}
        </Panel>
      ) : null}
    </Chapter>
  );
}
