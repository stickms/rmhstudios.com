/**
 * The pipeline as an equipment rack. Seven bays, bottom to top, each marked with its rung number on a small rail mark; Offer is the top bay.
 * Each application is a blade slotted into the bay of its stage: a lamp, the company, the role and the date applied.
 * Rejected and withdrawn blades sit on a cold shelf beside the rack. Up and Down on a focused blade move it a bay.
 * A blade is a button (selecting it opens the drawer); the lamp is a shape and a word as well as a colour.
 */
import type { KeyboardEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { isOwnJob } from '@/lib/rmhladder/own-jobs';
import { YoursLabel } from '../YoursLabel';
import { RailMark } from '../site/RailMark';
import { CLIMB_STAGES, OFF_LADDER, rungNumber, stageLabel } from './stages';

type AnyRow = Record<string, unknown>;

function Blade({
  app,
  selected,
  onSelect,
  onMove,
}: {
  app: AnyRow;
  selected: boolean;
  onSelect: (app: AnyRow) => void;
  onMove: (app: AnyRow, direction: 1 | -1) => void;
}) {
  const fmt = useLocaleFormat();
  const { t } = useTranslation(['c-rmhladder', 'site']);
  const job = app.job as AnyRow | undefined;
  const company = (job?.company as AnyRow | undefined)?.name as string | undefined;
  const title = (job?.title as string | undefined) ?? t('ladder.pipeline.untitled', { ns: 'site', defaultValue: 'Untitled role' });
  const hasOffer = Boolean(app.offer);

  function handleKey(e: KeyboardEvent<HTMLButtonElement>) {
    if (e.key === 'ArrowUp') {
      e.preventDefault();
      onMove(app, 1);
    } else if (e.key === 'ArrowDown') {
      e.preventDefault();
      onMove(app, -1);
    }
  }

  return (
    <button
      type="button"
      className="lxr-blade"
      data-ground="paper"
      data-app-id={app.id as string}
      data-stage={app.status as string}
      aria-pressed={selected}
      onClick={() => onSelect(app)}
      onKeyDown={handleKey}
      aria-label={t('ladder.pipeline.cardLabel', {
        ns: 'site',
        defaultValue: '{{title}}{{company}} — {{stage}}. Arrow up or down moves stage.',
        title,
        company: company ? ` ${t('ladder.pipeline.at', { ns: 'site', defaultValue: 'at' })} ${company}` : '',
        stage: stageLabel(t, app.status as string),
      })}
    >
      <span className="lxr-blade__lamp" aria-hidden />
      <span className="lxr-blade__text">
        <span className="lxr-blade__company" dir="auto">
          {company ?? '—'}
        </span>
        <span className="lxr-blade__title" dir="auto">
          {title}
        </span>
      </span>
      <span className="lxr-blade__meta">
        {isOwnJob(job) ? <YoursLabel /> : null}
        {hasOffer ? <span className="lxr-blade__flag">{t('pipeline.hasOffer', { ns: 'c-rmhladder', defaultValue: 'Offer on file' })}</span> : null}
        {app.appliedDate ? (
          <span className="lxr-blade__date">
            {fmt.date(new Date(app.appliedDate as Date), { month: 'short', day: 'numeric', timeZone: 'UTC' })}
          </span>
        ) : null}
      </span>
    </button>
  );
}

export function Rack({
  applications,
  selectedId,
  onSelect,
  onMove,
}: {
  applications: AnyRow[];
  selectedId: string | null;
  onSelect: (app: AnyRow) => void;
  onMove: (app: AnyRow, direction: 1 | -1) => void;
}) {
  const { t } = useTranslation(['c-rmhladder', 'site']);
  const byStage = new Map<string, AnyRow[]>();
  for (const app of applications) {
    const key = app.status as string;
    if (!byStage.has(key)) byStage.set(key, []);
    byStage.get(key)!.push(app);
  }
  const cold = OFF_LADDER.flatMap((s) => byStage.get(s) ?? []);
  const topDown = [...CLIMB_STAGES].reverse();

  return (
    <div className="lxr-rack">
      <ol
        className="lxr-frame"
        aria-label={t('ladder.pipeline.ladderLabel', { ns: 'site', defaultValue: 'Application ladder, bottom to top' })}
      >
        {topDown.map((stage) => {
          const apps = byStage.get(stage) ?? [];
          const headId = `lxr-bay-${stage}`;
          return (
            <li key={stage} className="lxr-bay" data-stage={stage} data-empty={apps.length === 0 ? 'true' : 'false'} aria-labelledby={headId}>
              <span className="lxr-bay__u" aria-hidden>
                <RailMark lit={rungNumber(stage)} className="lxr-bay__rail" />
                <span className="lxr-bay__n">
                  {t('pipeline.rungNumber', { ns: 'c-rmhladder', defaultValue: '{{n}}', n: rungNumber(stage) })}
                </span>
              </span>
              <h2 id={headId} className="lxr-bay__plate">
                <span className="lxr-bay__name">{stageLabel(t, stage)}</span>
                <span className="lxr-bay__count" aria-label={t('pipeline.inBay', { ns: 'c-rmhladder', defaultValue_one: '{{count}} application', defaultValue: '{{count}} applications', count: apps.length })}>
                  {String(apps.length).padStart(2, '0')}
                </span>
              </h2>
              <div className="lxr-bay__face">
                {apps.length === 0 ? (
                  <span className="lxr-bay__blank">{t('pipeline.emptyBay', { ns: 'c-rmhladder', defaultValue: 'Empty bay' })}</span>
                ) : (
                  apps.map((app) => (
                    <Blade key={app.id as string} app={app} selected={selectedId === app.id} onSelect={onSelect} onMove={onMove} />
                  ))
                )}
              </div>
            </li>
          );
        })}
      </ol>

      <aside className="lxr-shelf" aria-label={t('ladder.pipeline.offLadder', { ns: 'site', defaultValue: 'Off the ladder' })}>
        <h2 className="lxr-shelf__head">{t('pipeline.coldShelf', { ns: 'c-rmhladder', defaultValue: 'Cold shelf' })}</h2>
        <p className="lxr-shelf__sub">{t('pipeline.coldShelfSub', { ns: 'c-rmhladder', defaultValue: 'Rejected and withdrawn' })}</p>
        {cold.length === 0 ? (
          <p className="lxr-shelf__empty">{t('ladder.pipeline.offLadderEmpty', { ns: 'site', defaultValue: 'Nothing here. Keep climbing.' })}</p>
        ) : (
          <div className="lxr-shelf__list">
            {cold.map((app) => (
              <div key={app.id as string} className="lxr-shelf__item">
                <span className="lxr-shelf__stage">{stageLabel(t, app.status as string)}</span>
                <Blade app={app} selected={selectedId === app.id} onSelect={onSelect} onMove={onMove} />
              </div>
            ))}
          </div>
        )}
      </aside>
    </div>
  );
}
