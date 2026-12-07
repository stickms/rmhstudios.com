/**
 * The ledger: one ruled row per verified job, quoted like a price. Role and company, where, pay, deadline, and the
 * evidence bar (ten segments for the verification confidence, solid when the posting was read from the company's own
 * feed or page and hatched when it is probable, with the score and the word beside it). Seven columns on a wide page;
 * under 60rem each row is a card of three lines. A real table's roles are written out so the reflow keeps them.
 */
import { Bookmark, CheckCircle, ExternalLink, EyeOff } from 'lucide-react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import type { JobRow } from '@/lib/rmhladder/server/queries';
import type { JobActionValue } from '@/lib/rmhladder/server/actions';
import { daysUntil, evidenceTens } from '@/lib/rmhladder/job-ledger';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { ARRIVE, useArrivingKeys } from '@/components/rmhladder/ui/arrive';
import { Button } from '@/components/rmhladder/ui/button';
import { cn } from '@/lib/utils';
import { PayBadge } from '../PayBadge';
import { safeExternalUrl, sourceDomain, trackApplyClick } from '../url';
import { programLabel } from './labels';

function EvidenceBar({ score, probable }: { score: number; probable: boolean }) {
  const { t } = useTranslation('c-rmhladder');
  const filled = evidenceTens(score);
  return (
    <span className="lxl-ev" data-kind={probable ? 'probable' : 'verified'}>
      <span className="lxl-ev__bar" aria-hidden>
        {Array.from({ length: 10 }, (_, i) => (
          <span key={i} className="lxl-ev__seg" data-on={i < filled ? 'true' : 'false'} />
        ))}
      </span>
      <span className="lxl-ev__score">{Math.round(score)}</span>
      <span className="lxl-ev__word">
        {probable
          ? t('jobs.ev.probable', { defaultValue: 'Probable' })
          : t('jobs.ev.verified', { defaultValue: 'Verified' })}
      </span>
    </span>
  );
}

function RowActions({
  jobId,
  userAction,
  applicationStatus,
  onAction,
}: {
  jobId: string;
  userAction: string | null;
  applicationStatus: string | null;
  onAction?: (jobId: string, action: JobActionValue) => Promise<void>;
}) {
  const { t } = useTranslation('site');
  if (!onAction) return null;
  const handler = onAction;
  const applied = Boolean(applicationStatus && applicationStatus !== 'not_applied');
  const actions = [
    {
      value: 'saved' as const,
      icon: Bookmark,
      pressed: userAction === 'saved',
      label:
        userAction === 'saved'
          ? t('ladder.unsave', { defaultValue: 'Unsave job' })
          : t('ladder.save', { defaultValue: 'Save job' }),
    },
    {
      value: 'applied' as const,
      icon: CheckCircle,
      pressed: applied,
      label: applied
        ? t('ladder.applied', { defaultValue: 'Applied' })
        : t('ladder.markApplied', { defaultValue: 'Mark as applied' }),
    },
    {
      value: 'ignored' as const,
      icon: EyeOff,
      pressed: userAction === 'ignored',
      label:
        userAction === 'ignored'
          ? t('ladder.unignore', { defaultValue: 'Unignore job' })
          : t('ladder.ignore', { defaultValue: 'Ignore job' }),
    },
  ];
  return (
    <span className="lxl-acts" role="group" aria-label={t('ladder.jobActions', { defaultValue: 'Job tracking actions' })}>
      {actions.map(({ value, icon: Icon, label, pressed }) => (
        <Button
          key={value}
          type="button"
          size="icon-sm"
          variant="default"
          aria-label={label}
          title={label}
          aria-pressed={pressed}
          onClick={() => {
            if (value === 'applied' && applied) return;
            void handler(jobId, userAction === value ? null : value);
          }}
        >
          <Icon aria-hidden />
        </Button>
      ))}
    </span>
  );
}

export function LedgerTable({
  rows,
  onAction,
}: {
  rows: JobRow[];
  onAction?: (jobId: string, action: JobActionValue) => Promise<void>;
}) {
  const { t } = useTranslation(['c-rmhladder', 'site']);
  const fmt = useLocaleFormat();
  const isNew = useArrivingKeys(rows.map((row) => row.id as string));
  const now = new Date();

  return (
    <>
      <p className="sr-only" role="status" aria-live="polite">
        {t('ladder.resultsCount', { ns: 'site', defaultValue: '{{count}} verified jobs', count: rows.length })}
      </p>
      <div role="table" className="lxl-table" aria-label={t('ladder.jobPostings', { ns: 'site', defaultValue: 'Job postings' })}>
        <div role="row" className="lxl-row lxl-row--head">
          <span role="columnheader" className="lxl-c lxl-c--role">
            {t('ladder.titleCompany', { ns: 'site', defaultValue: 'Title / Company' })}
          </span>
          <span role="columnheader" className="lxl-c lxl-c--where">
            {t('ladder.location', { ns: 'site', defaultValue: 'Location' })}
          </span>
          <span role="columnheader" className="lxl-c lxl-c--pay">
            {t('ladder.pay', { ns: 'site', defaultValue: 'Pay' })}
          </span>
          <span role="columnheader" className="lxl-c lxl-c--due">
            {t('ladder.deadline', { ns: 'site', defaultValue: 'Deadline' })}
          </span>
          <span role="columnheader" className="lxl-c lxl-c--ev">
            {t('jobs.evidence', { ns: 'c-rmhladder', defaultValue: 'Evidence' })}
          </span>
          <span role="columnheader" className="lxl-c lxl-c--act">
            {t('ladder.actions', { ns: 'site', defaultValue: 'Actions' })}
          </span>
        </div>
        {rows.map((row) => {
          const id = row.id as string;
          const city = row.city as string | null;
          const state = row.state as string | null;
          const company = (row.company as { name?: string } | null)?.name ?? t('ladder.unknownCompany', { ns: 'site', defaultValue: 'Unknown company' });
          const location = [city, state].filter(Boolean).join(', ') || t('ladder.locationMissing', { ns: 'site', defaultValue: 'Location not listed' });
          const verification = row.latestVerification as { status?: string; confidence?: number } | null;
          const probable = verification?.status === 'verified_probable';
          const applyUrl = safeExternalUrl(row.originalPostingUrl);
          const deadline = row.applicationDeadline ? new Date(row.applicationDeadline as Date | string) : null;
          const left = deadline ? daysUntil(deadline, now) : null;
          const closing = left !== null && left >= 0 && left <= 14;
          const seen = row.lastSeenAt ? fmt.relative(row.lastSeenAt as Date | string) : null;
          return (
            <div key={id} role="row" className={cn('lxl-row', isNew(id) && ARRIVE)}>
              <span role="cell" className="lxl-c lxl-c--role">
                <Link to="/rmhladder/jobs/$jobId" params={{ jobId: id }} className="lxl-role" dir="auto">
                  {row.title as string}
                </Link>
                <span className="lxl-company" dir="auto">
                  {company}
                </span>
              </span>
              <span role="cell" className="lxl-c lxl-c--where">
                <span>{location}</span>
                <span className="lxl-sub">{programLabel(t, row.programType as string)}</span>
              </span>
              <span role="cell" className="lxl-c lxl-c--pay">
                <PayBadge job={row} className="lxl-pay" />
              </span>
              <span role="cell" className="lxl-c lxl-c--due">
                {deadline ? (
                  <>
                    <span className={closing ? 'lxl-due lxl-due--soon' : 'lxl-due'}>
                      {fmt.date(deadline, { month: 'short', day: 'numeric', year: 'numeric' })}
                    </span>
                    {closing ? (
                      <span className="lxl-sub lxl-sub--soon">
                        {t('jobs.closesIn', {
                          ns: 'c-rmhladder',
                          defaultValue_one: 'Closes in {{count}} day',
                          defaultValue: 'Closes in {{count}} days',
                          count: left,
                        })}
                      </span>
                    ) : null}
                  </>
                ) : (
                  <span className="lxl-none" aria-label={t('jobs.noDeadline', { ns: 'c-rmhladder', defaultValue: 'No deadline stated' })}>
                    —
                  </span>
                )}
              </span>
              <span role="cell" className="lxl-c lxl-c--ev">
                <EvidenceBar score={verification?.confidence ?? 0} probable={probable} />
                <span className="lxl-sub">
                  {applyUrl ? sourceDomain(applyUrl) : null}
                  {applyUrl && seen ? ' · ' : null}
                  {seen
                    ? t('jobs.seen', { ns: 'c-rmhladder', defaultValue: 'seen {{when}}', when: seen })
                    : null}
                </span>
              </span>
              <span role="cell" className="lxl-c lxl-c--act">
                <RowActions
                  jobId={id}
                  userAction={row.userAction}
                  applicationStatus={row.applicationStatus}
                  onAction={onAction}
                />
                {applyUrl ? (
                  <Button asChild size="xs" variant="default" className="lxl-apply">
                    <a
                      href={applyUrl}
                      target="_blank"
                      rel="noopener noreferrer"
                      aria-label={t('ladder.applyOn', { ns: 'site', defaultValue: 'Apply on {{domain}}', domain: sourceDomain(applyUrl) })}
                      onClick={() => trackApplyClick(id, applyUrl)}
                    >
                      {t('ladder.apply', { ns: 'site', defaultValue: 'Apply' })}
                      <ExternalLink aria-hidden />
                    </a>
                  </Button>
                ) : null}
              </span>
            </div>
          );
        })}
      </div>
    </>
  );
}
