/**
 * /elections/newswire: a wire-service roll. One 66ch column of copy paper with sprocket holes down both edges, set in
 * a clean mono: the desk's plain-English bulletin, the night's takes in order (priority tags and five-bar end marks),
 * then the outside wires. Alert settings sit on the dark desk beside the roll at wide widths.
 */
import { useTranslation } from 'react-i18next';
import { useElectionsLive } from './context';
import { Skel } from './Skel';
import { AiDesk } from '../AiDesk';
import { NewsWire } from '../NewsWire';
import { NightTimeline, eventTag } from '../NightTimeline';
import { AlertsPanel } from '../AlertsPanel';
import { HOST_NAME } from '../BriefingPortrait';
import { EditionHead } from './EditionHead';

export function NewswirePage() {
  const { t } = useTranslation('c-elections');
  const { param, live, bullets, hasData, wireState, events, alertPrefs, setAlertPrefs, openState, snapshot, cycle } =
    useElectionsLive();
  // Only the takes that print are numbered: with the AI desk empty, the night is Take 1.
  const take = (n: number) => t('wire.take', { defaultValue: 'Take {{n}}', n: n + (hasData ? 0 : -1) });
  const flashes = events.filter((e) => e.kind !== 'news' && eventTag(e.importance) === 'flash').length;
  return (
    <div className="pg" data-page="newswire">
      <div className="pg__in">
        <EditionHead page={t('site.nav.newswire', { defaultValue: 'Newswire' })} />
        <div className="nw">
          <article className="nw-roll">
            <header className="nw-head">
              <p className="nw-dateline">
                <span>{cycle.title}</span>
                <span aria-live="polite">
                  <span aria-hidden>[BEL] </span>
                  {t('wire.flashes', { count: Number(flashes), defaultValue_one: '{{n}} flash tonight', defaultValue: '{{n}} flashes tonight', n: flashes })}
                </span>
              </p>
              <h1>{t('wire.h1', { defaultValue: 'The wire' })}</h1>
              <p className="nw-lede">
                {t('site.wire.lede', {
                  defaultValue:
                    'The desk in plain English, every call, flip and closing poll in order, and the wires as they land.',
                })}
              </p>
            </header>

            {hasData ? (
              <section id="desk" className="nw-sec" aria-labelledby="nw-h-desk">
                <h2 id="nw-h-desk">
                  <span>{take(1)}</span>
                  {t('site.wire.desk', { defaultValue: 'The AI desk' })}
                </h2>
                <p className="nw-from">
                  {t('briefing.leadEyebrow', { defaultValue: 'From the Briefing Room' })} · {HOST_NAME},{' '}
                  {t('portrait.role', { defaultValue: 'Briefing Room host' })}.{' '}
                  {t('portrait.generatedShort', { defaultValue: 'Summaries are generated automatically.' })}
                </p>
                <AiDesk cycle={param} live={live} bullets={bullets} />
              </section>
            ) : snapshot ? null : (
              <Skel />
            )}

            <section id="timeline" className="nw-sec" aria-labelledby="nw-h-night">
              <h2 id="nw-h-night">
                <span>{take(2)}</span>
                {t('timeline.h2', { defaultValue: 'The night, as it happened' })}
              </h2>
              <NightTimeline events={events} onSelectState={openState} />
            </section>

            <section id="wire" className="nw-sec" aria-labelledby="nw-h-wire">
              <h2 id="nw-h-wire">
                <span>{take(3)}</span>
                {t('wire.h2', { defaultValue: 'Outside wires' })}
              </h2>
              <p className="nw-from">{t('wire.lede', { defaultValue: 'Headlines from NPR, PBS, Politico, the Guardian and more, as they land.' })}</p>
              <NewsWire state={wireState} live={live} />
            </section>
            <p className="nw-end" aria-hidden>
              — 30 —
            </p>
          </article>

          <aside className="nw-desk" aria-label={t('alerts.title', { defaultValue: 'Alerts' })}>
            <AlertsPanel prefs={alertPrefs} onChange={setAlertPrefs} />
          </aside>
        </div>
      </div>
    </div>
  );
}
