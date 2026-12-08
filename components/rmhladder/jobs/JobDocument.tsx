/**
 * The job as a travel document: the data page of a passport for one posting. The company is the holder's surname, the
 * role the given names; the seven verification checks are stamped on the page (a present check is an inked stamp, an
 * absent one a dashed outline that says "not seen"); the foot carries a two-line machine-readable zone with real
 * ICAO 9303 check digits. Each page reads a little differently: the programme type the
 * class letter, the job the guilloché. Everything the old page did stays: apply, the three tracking actions, sign-in,
 * a member's own-job controls, interview reports.
 */
import { Bookmark, CheckCircle, ExternalLink, EyeOff } from 'lucide-react';
import { Link } from '@tanstack/react-router';
import { useId, useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import type { JobActionValue } from '@/lib/rmhladder/server/actions';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { isOwnJob } from '@/lib/rmhladder/own-jobs';
import {
  documentClass,
  entryChecks,
  guilloche,
  hash32,
  isOfficialFeed,
  machineZone,
  stampTilt,
  type CheckId,
} from '@/lib/rmhladder/job-document';
import { Button } from '@/components/rmhladder/ui/button';
import { InterviewReports } from '../InterviewReports';
import { OwnJobControls } from '../OwnJobControls';
import { PayBadge } from '../PayBadge';
import { safeExternalUrl, sourceDomain, trackApplyClick } from '../url';
import { programLabel } from './labels';

type JobDetailRow = Record<string, unknown>;

function checkLabel(t: (k: string, o: Record<string, unknown>) => string, id: CheckId, official: boolean): string {
  switch (id) {
    case 'sourced':
      return official
        ? t('doc.check.feed', { ns: 'c-rmhladder', defaultValue: 'Read from the company feed' })
        : t('doc.check.page', { ns: 'c-rmhladder', defaultValue: 'Read from the company page' });
    case 'title':
      return t('doc.check.title', { ns: 'c-rmhladder', defaultValue: 'Title matched' });
    case 'company':
      return t('doc.check.company', { ns: 'c-rmhladder', defaultValue: 'Company named' });
    case 'location':
      return t('doc.check.location', { ns: 'c-rmhladder', defaultValue: 'Location in the US' });
    case 'apply':
      return t('doc.check.apply', { ns: 'c-rmhladder', defaultValue: 'Way to apply' });
    case 'requisition':
      return t('doc.check.requisition', { ns: 'c-rmhladder', defaultValue: 'Requisition number' });
    case 'open':
      return t('doc.check.open', { ns: 'c-rmhladder', defaultValue: 'Not marked closed' });
  }
}

function Field({ label, children, wide }: { label: string; children: React.ReactNode; wide?: boolean }) {
  return (
    <div className={wide ? 'lxd-f lxd-f--wide' : 'lxd-f'}>
      <dt className="lxd-f__k">{label}</dt>
      <dd className="lxd-f__v">{children}</dd>
    </div>
  );
}

export function JobDocument({
  job,
  isAuthenticated,
  onAction,
  onOwnJobChanged,
  onOwnJobDeleted,
}: {
  job: JobDetailRow;
  isAuthenticated: boolean;
  onAction: (action: JobActionValue) => Promise<void>;
  onOwnJobChanged?: () => void;
  onOwnJobDeleted?: () => void;
}) {
  const { t } = useTranslation(['c-rmhladder', 'site', 'f-ladder-homes']);
  const fmt = useLocaleFormat();
  const rosetteId = useId();
  const own = isOwnJob(job);
  const company = job.company as { id?: string; name?: string } | null;
  const companyName = company?.name ?? t('ladder.unknownCompany', { ns: 'site', defaultValue: 'Unknown company' });
  const verification = ((job.verifications as Array<Record<string, unknown>> | undefined) ?? [])[0];
  const evidence = typeof verification?.evidence === 'string' ? verification.evidence : null;
  const checkedAt = verification?.checkedAt as Date | string | undefined;
  const confidence = typeof verification?.confidence === 'number' ? verification.confidence : 0;
  const probable = verification?.status === 'verified_probable';
  const userAction = (job.userAction as string | null) ?? null;
  const applicationStatus = (job.application as { status?: string } | null)?.status ?? null;
  const applied = Boolean(applicationStatus && applicationStatus !== 'not_applied');
  const applyUrl = safeExternalUrl(job.originalPostingUrl);
  const location =
    [job.city, job.state].filter(Boolean).join(', ') ||
    (typeof job.locationRaw === 'string' && job.locationRaw ? job.locationRaw : '') ||
    t('ladder.locationMissing', { ns: 'site', defaultValue: 'Location not listed' });
  const programType = typeof job.programType === 'string' ? job.programType : null;
  const summary = typeof job.descriptionSummary === 'string' ? job.descriptionSummary : null;
  const id = job.id as string;
  const title = job.title as string;
  const posted = job.postingDate ? new Date(job.postingDate as Date | string) : null;
  const deadline = job.applicationDeadline ? new Date(job.applicationDeadline as Date | string) : null;

  const checks = useMemo(() => entryChecks(evidence), [evidence]);
  const official = isOfficialFeed(evidence);
  const klass = documentClass(programType);
  const seed = hash32(id);
  const rosette = useMemo(() => guilloche(seed), [seed]);
  const zone = useMemo(
    () =>
      machineZone({
        jobId: id,
        company: companyName,
        title,
        documentClass: klass,
        posted,
        expires: deadline ?? (checkedAt ? new Date(new Date(checkedAt).getTime() + 30 * 86_400_000) : null),
        confidence,
        checks,
      }),
    // posted/deadline are derived from the job; the ids are the real dependencies.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [id, companyName, title, klass, job.postingDate, job.applicationDeadline, checkedAt, confidence, checks],
  );

  const day = (d: Date | null) =>
    d ? fmt.date(d, { day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC' }) : null;
  const none = t('doc.none', { ns: 'c-rmhladder', defaultValue: 'Not stated' });

  const actions = [
    {
      value: 'saved' as const,
      icon: Bookmark,
      pressed: userAction === 'saved',
      label: t('ladder.save', { ns: 'site', defaultValue: 'Save job' }),
    },
    {
      value: 'applied' as const,
      icon: CheckCircle,
      pressed: applied,
      label: applied
        ? t('ladder.applied', { ns: 'site', defaultValue: 'Applied' })
        : t('ladder.markApplied', { ns: 'site', defaultValue: 'Mark as applied' }),
    },
    {
      value: 'ignored' as const,
      icon: EyeOff,
      pressed: userAction === 'ignored',
      label: t('ladder.ignore', { ns: 'site', defaultValue: 'Ignore job' }),
    },
  ].filter((a) => !own || a.value === 'applied');

  const stampT = (k: string, o: Record<string, unknown>) => t(k, { ns: 'c-rmhladder', ...o }) as string;

  return (
    <div className="lxp-doc lx-neutral" data-ground="paper">
      <div className="lxd-wrap">
        <nav className="lxd-back" aria-label={t('doc.backNav', { ns: 'c-rmhladder', defaultValue: 'Back' })}>
          <Link to="/rmhladder/jobs" className="lxd-back__link">
            {t('doc.backToJobs', { ns: 'c-rmhladder', defaultValue: 'All verified jobs' })}
          </Link>
        </nav>

        <article className="lxd-page" aria-labelledby="lxd-title">
          <svg className="lxd-guil" viewBox="0 0 600 600" aria-hidden focusable="false" preserveAspectRatio="xMidYMid slice">
            <defs>
              <path id={rosetteId} d={rosette.d} />
            </defs>
            {Array.from({ length: rosette.copies }, (_, i) => (
              <use
                key={i}
                href={`#${rosetteId}`}
                className={i % 2 ? 'lxd-guil__o' : undefined}
                transform={`rotate(${(i * 360) / rosette.copies / 2} 300 300)`}
              />
            ))}
          </svg>

          <header className="lxd-head">
            <p className="lxd-head__issuer">
              {t('doc.issuer', { ns: 'c-rmhladder', defaultValue: 'RMH Ladder · Entry document' })}
            </p>
            <p className="lxd-head__class" aria-label={t('doc.classLabel', { ns: 'c-rmhladder', defaultValue: 'Class' })}>
              {klass}
            </p>
          </header>

          <div className="lxd-bio">
            <div className="lxd-id">
              <p className="lxd-id__k">{t('doc.holder', { ns: 'c-rmhladder', defaultValue: 'Company' })}</p>
              <p className="lxd-id__company" dir="auto">
                {companyName}
              </p>
              <p className="lxd-id__k">{t('doc.role', { ns: 'c-rmhladder', defaultValue: 'Role' })}</p>
              <h1 id="lxd-title" className="lxd-id__title" dir="auto">
                {title}
              </h1>
              {own ? (
                <div className="lxd-own">
                  <OwnJobControls
                    job={job}
                    ownJobCount={0}
                    onChanged={() => onOwnJobChanged?.()}
                    onDeleted={() => onOwnJobDeleted?.()}
                  />
                </div>
              ) : null}
            </div>

            <dl className="lxd-fields">
              <Field label={t('doc.type', { ns: 'c-rmhladder', defaultValue: 'Type' })}>
                {programLabel(t, programType)}
              </Field>
              <Field label={t('doc.place', { ns: 'c-rmhladder', defaultValue: 'Place' })}>{location}</Field>
              <Field label={t('doc.issued', { ns: 'c-rmhladder', defaultValue: 'Posted' })}>
                {day(posted) ?? none}
              </Field>
              <Field label={t('doc.expires', { ns: 'c-rmhladder', defaultValue: 'Closes' })}>
                {day(deadline) ?? none}
              </Field>
              <Field label={t('doc.pay', { ns: 'c-rmhladder', defaultValue: 'Pay' })} wide>
                <PayBadge job={job} className="lxd-pay" />
                {!job.payMinAnnual || !job.payMaxAnnual ? none : null}
              </Field>
              {!own ? (
                <Field label={t('doc.evidence', { ns: 'c-rmhladder', defaultValue: 'Evidence' })} wide>
                  <span className="lxd-score">{Math.round(confidence)}</span>
                  <span className="lxd-score__of"> / 100 </span>
                  <span className="lxd-score__word">
                    {probable
                      ? t('jobs.ev.probable', { ns: 'c-rmhladder', defaultValue: 'Probable' })
                      : t('jobs.ev.verified', { ns: 'c-rmhladder', defaultValue: 'Verified' })}
                  </span>
                </Field>
              ) : null}
            </dl>
          </div>

          {!own && verification ? (
            <section className="lxd-visas" aria-labelledby="lxd-visas-h">
              <h2 id="lxd-visas-h" className="lxd-h">
                {t('doc.checks', { ns: 'c-rmhladder', defaultValue: 'Entries' })}
              </h2>
              <ul className="lxd-stamps">
                {checks.map((c, i) => (
                  <li
                    key={c.id}
                    className="lxd-stamp"
                    data-present={c.present ? 'true' : 'false'}
                    style={{ '--tilt': `${stampTilt(seed, i)}deg` } as React.CSSProperties}
                  >
                    <StampShape id={c.id} />
                    <span className="lxd-stamp__mark" aria-hidden>
                      {c.present ? '✓' : '–'}
                    </span>
                    <span className="lxd-stamp__text">{checkLabel(stampT, c.id, official)}</span>
                    <span className="lxd-stamp__state">
                      {c.present
                        ? t('doc.seen', { ns: 'c-rmhladder', defaultValue: 'seen' })
                        : t('doc.notSeen', { ns: 'c-rmhladder', defaultValue: 'not seen' })}
                    </span>
                  </li>
                ))}
              </ul>
              {evidence ? (
                <p className="lxd-evidence">
                  {evidence}
                  {checkedAt ? (
                    <>
                      {' '}
                      <span className="lxd-evidence__when">
                        {t('ladder.lastVerified', {
                          ns: 'site',
                          defaultValue: 'Last verified {{time}}',
                          time: fmt.relative(checkedAt),
                        })}
                      </span>
                    </>
                  ) : null}
                </p>
              ) : null}
            </section>
          ) : null}

          {summary ? (
            <section className="lxd-remarks" aria-labelledby="lxd-remarks-h">
              <h2 id="lxd-remarks-h" className="lxd-h">
                {t('ladder.summary', { ns: 'site', defaultValue: 'Role summary' })}
              </h2>
              <p className="lxd-remarks__text">{summary}</p>
            </section>
          ) : null}

          <div className="lxd-desk">
            {applyUrl ? (
              <Button asChild size="lg" variant="primary" className="lxd-apply">
                <a href={applyUrl} target="_blank" rel="noopener noreferrer" onClick={() => trackApplyClick(id, applyUrl)}>
                  {t('ladder.applyOn', { ns: 'site', defaultValue: 'Apply on {{domain}}', domain: sourceDomain(applyUrl) })}
                  <ExternalLink aria-hidden />
                </a>
              </Button>
            ) : !own ? (
              <p className="lxd-unavailable">
                {t('ladder.applyUnavailable', { ns: 'site', defaultValue: 'The source application link is unavailable.' })}
              </p>
            ) : null}

            {isAuthenticated ? (
              <div
                className="lxd-actions"
                role="group"
                aria-label={t('ladder.jobActions', { ns: 'site', defaultValue: 'Job tracking actions' })}
              >
                {actions.map(({ value, label, icon: Icon, pressed }) => (
                  <Button
                    key={value}
                    type="button"
                    size="sm"
                    variant="default"
                    aria-pressed={pressed}
                    className="min-h-11"
                    onClick={() => {
                      if (value === 'applied' && applied) return;
                      void onAction(userAction === value ? null : value);
                    }}
                  >
                    <Icon aria-hidden />
                    {label}
                  </Button>
                ))}
              </div>
            ) : (
              <Button asChild variant="default" className="min-h-11">
                <Link to="/login" search={{ callbackURL: `/rmhladder/jobs/${id}` }}>
                  {t('ladder.signInToTrack', { ns: 'site', defaultValue: 'Sign in to track this job' })}
                </Link>
              </Button>
            )}
          </div>

          <p className="lxd-mrz" aria-hidden>
            <span>{zone.line1}</span>
            <span>{zone.line2}</span>
          </p>
        </article>

        {!own && company?.id ? (
          <div className="lxd-reports">
            <InterviewReports
              companyId={company.id}
              companyName={companyName}
              roleTitle={title}
              isAuthenticated={isAuthenticated}
            />
          </div>
        ) : null}
      </div>
    </div>
  );
}

/** Each check keeps its own outline, so the seven stamps are told apart by shape as well as by word. */
const STAMP_SHAPES: Record<CheckId, React.ReactNode> = {
  sourced: (
    <>
      <rect x="1" y="1" width="98" height="38" />
      <rect x="4.5" y="4.5" width="91" height="31" />
    </>
  ),
  title: <ellipse cx="50" cy="20" rx="49" ry="19" />,
  company: <polygon points="8,1 92,1 99,20 92,39 8,39 1,20" />,
  location: <polygon points="1,1 86,1 99,20 86,39 1,39" />,
  apply: <path d="M1 1H99V15a5 5 0 0 0 0 10V39H1V25a5 5 0 0 0 0-10Z" />,
  requisition: <polygon points="1,39 1,13 50,1 99,13 99,39" />,
  open: <polygon points="12,1 88,1 99,12 99,28 88,39 12,39 1,28 1,12" />,
};

function StampShape({ id }: { id: CheckId }) {
  return (
    <svg className="lxd-stamp__shape" viewBox="0 0 100 40" preserveAspectRatio="none" aria-hidden focusable="false">
      {STAMP_SHAPES[id]}
    </svg>
  );
}
