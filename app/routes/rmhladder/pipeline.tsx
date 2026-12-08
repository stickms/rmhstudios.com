/**
 * RMH Ladder — Pipeline (the signature page).
 *
 * Applications climb the ladder bottom→top; the editor panel on the right
 * edits the selected application (zod-validated server side).
 */

import { useEffect, useRef, useState } from 'react';
import { createFileRoute, Link, redirect, useRouter } from '@tanstack/react-router';
import { noindexHead } from '@/lib/seo';
import { createServerFn } from '@tanstack/react-start';
import { getRequest } from '@tanstack/react-start/server';
import { doUpdateApplicationSchema } from '@/lib/rmhladder/server-fn-schemas.server';
import { CalendarDays, Download, GitPullRequestArrow, X } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { auth } from '@/lib/auth';
import { prisma } from '@/lib/prisma.server';
import { listApplications, type QueriesPrisma } from '@/lib/rmhladder/server/queries';
import {
  updateApplication,
  type ActionsPrisma,
  type ApplicationPatch,
} from '@/lib/rmhladder/server/actions';
import { Rack } from '@/components/rmhladder/pipeline/Rack';
import { ALL_STAGES, nextStage, stageLabel } from '@/components/rmhladder/pipeline/stages';
import { preloadFont } from '@/lib/fonts/self-hosted';
import serifLatin from '@/app/fonts/vendor/@fontsource-variable/source-serif-4/files/source-serif-4-latin-wght-normal.woff2?url';
import rackCss from '@/components/rmhladder/pipeline/rack.css?url';
import { OfferForm, type OfferTarget } from '@/components/rmhladder/OfferForm';
import { AddOwnJobButton } from '@/components/rmhladder/AddOwnJobButton';
import { OwnJobControls } from '@/components/rmhladder/OwnJobControls';
import { isOwnJob } from '@/lib/rmhladder/own-jobs';
import { Button } from '@/components/rmhladder/ui/button';
import { EmptyState } from '@/components/rmhladder/ui/empty-state';
import { Input } from '@/components/rmhladder/ui/input';
import { Select } from '@/components/rmhladder/ui/select';
import { Textarea } from '@/components/rmhladder/ui/textarea';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';

const queriesPrisma = prisma as unknown as QueriesPrisma;
const actionsPrisma = prisma as unknown as ActionsPrisma;

type AnyRow = Record<string, unknown>;

const fetchApplications = createServerFn({ method: 'GET' }).handler(async () => {
  const request = getRequest();
  const session = await auth.api.getSession({ headers: request.headers });
  if (!session?.user)
    throw redirect({ to: '/login', search: { callbackURL: '/rmhladder/pipeline' } });
  const [applications, resumes] = await Promise.all([
    listApplications(queriesPrisma, session.user.id),
    prisma.ladderResume.findMany({
      where: { userId: session.user.id },
      select: {
        id: true,
        name: true,
        activeVersion: { select: { id: true, filename: true, versionNumber: true } },
      },
      orderBy: { updatedAt: 'desc' },
    }),
  ]);
  return {
    applications,
    resumeVersions: resumes.flatMap((resume) =>
      resume.activeVersion ? [{ ...resume.activeVersion, resumeName: resume.name }] : [],
    ),
  };
});

const doUpdateApplication = createServerFn({ method: 'POST' })
  .validator((input: unknown) => doUpdateApplicationSchema.parse(input))
  .handler(async ({ data }) => {
    const request = getRequest();
    const session = await auth.api.getSession({ headers: request.headers });
    if (!session?.user)
      throw redirect({ to: '/login', search: { callbackURL: '/rmhladder/pipeline' } });
    try {
      // Actions layer's applicationPatchSchema is the authority; cast here is safe.
      const row = await updateApplication(
        actionsPrisma,
        session.user.id,
        data.jobId,
        data.patch as ApplicationPatch,
      );
      return { ok: true as const, row };
    } catch (err) {
      return { ok: false as const, error: err instanceof Error ? err.message : String(err) };
    }
  });

export const Route = createFileRoute('/rmhladder/pipeline')({
  head: () => {
    const head = noindexHead('Pipeline | RMH Ladder');
    return {
      ...head,
      links: [
        ...((head as { links?: Array<Record<string, string>> }).links ?? []),
        preloadFont(serifLatin),
        { rel: 'stylesheet', href: rackCss },
      ],
    };
  },
  loader: () => fetchApplications(),
  component: PipelinePage,
});

function PipelinePage() {
  const { t } = useTranslation(['site', 'c-rmhladder']);
  const { applications, resumeVersions } = Route.useLoaderData();
  const router = useRouter();

  const [apps, setApps] = useState<AnyRow[]>(applications as AnyRow[]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [recording, setRecording] = useState<OfferTarget | null>(null);
  const ownJobCount = apps.filter((a) => isOwnJob(a.job as AnyRow | undefined)).length;
  const liveRef = useRef<HTMLParagraphElement>(null);

  const prevRef = useRef(applications);
  useEffect(() => {
    if (prevRef.current !== applications) {
      prevRef.current = applications;
      setApps(applications as AnyRow[]);
    }
  }, [applications]);

  const selected = apps.find((a) => a.id === selectedId) ?? null;

  function announce(text: string) {
    if (liveRef.current) liveRef.current.textContent = text;
  }

  async function applyPatch(app: AnyRow, patch: ApplicationPatch) {
    setSaveError(null);
    // optimistic
    setApps((prev) => prev.map((a) => (a.id === app.id ? { ...a, ...patch } : a)));
    const result = await doUpdateApplication({ data: { jobId: app.jobId as string, patch } });
    if (!result.ok) {
      setApps((prev) => prev.map((a) => (a.id === app.id ? app : a))); // revert
      setSaveError(result.error ?? t('ladder.pipeline.saveFailed', { defaultValue: 'Save failed' }));
      return false;
    }
    await router.invalidate();
    // Reaching Offer is the moment the numbers are known: open "Record the offer".
    if (patch.status === 'offer' && app.status !== 'offer' && !app.offer) {
      setRecording(offerTargetOf(app));
    }
    return true;
  }

  async function handleMove(app: AnyRow, direction: 1 | -1) {
    const to = nextStage(app.status as string, direction);
    if (!to) return;
    const ok = await applyPatch(app, { status: to });
    if (ok) {
      announce(
        t('ladder.pipeline.moved', {
          defaultValue: 'Moved to {{stage}}',
          stage: stageLabel(t, to),
        }),
      );
      // Card re-parents to a new rung on stage change, dropping focus to body.
      // rAF gives React one frame to commit the new DOM before we refocus.
      const appId = app.id as string;
      requestAnimationFrame(() => {
        (document.querySelector(`[data-app-id="${appId}"]`) as HTMLElement | null)?.focus();
      });
    }
  }

  const interviewing = apps.filter((a) => a.status === 'interviewing' || a.status === 'final_round').length;
  const offers = apps.filter((a) => a.status === 'offer').length;

  return (
    <div className="lxp-rack lx-neutral" data-ground="paper">
      <div className="lxr-wrap lxr-paper">
        <header className="lxr-head">
          <div>
            <p className="lxr-head__kicker">{t('pipeline.kicker', { ns: 'c-rmhladder', defaultValue: 'Your applications' })}</p>
            <h1 className="lxr-head__title">{t('pipeline.title', { ns: 'c-rmhladder', defaultValue: 'Every application in its bay' })}</h1>
            <p className="lxr-head__stats">
              {t('pipeline.stats', {
                ns: 'c-rmhladder',
                defaultValue: '{{total}} racked, {{live}} in interviews, {{offers}} with an offer',
                total: apps.length,
                live: interviewing,
                offers,
              })}
            </p>
          </div>
          <div className="lxr-head__tools">
            <AddOwnJobButton ownJobCount={ownJobCount} onAdded={() => void router.invalidate()} />
            <Button asChild size="sm" variant="default" className="min-h-11">
              <a href="/api/rmhladder/export?kind=applications" download>
                <Download aria-hidden />{' '}
                {t('ladder.pipeline.exportApplications', { ns: 'site', defaultValue: 'Export applications' })}
              </a>
            </Button>
            <Button asChild size="sm" variant="default" className="min-h-11">
              <a href="/api/rmhladder/calendar" download>
                <CalendarDays aria-hidden />{' '}
                {t('ladder.pipeline.exportCalendar', { ns: 'site', defaultValue: 'Export calendar' })}
              </a>
            </Button>
          </div>
        </header>
        <hr className="lxs-rule" aria-hidden />
        <p ref={liveRef} aria-live="polite" className="rl-visually-hidden" />
        {saveError && (
          <p role="alert" className="lxr-error">
            {saveError}
          </p>
        )}

        {apps.length === 0 ? (
          <div className="lxr-empty">
          <EmptyState
            icon={GitPullRequestArrow}
            title={t('ladder.pipeline.empty', { ns: 'site', defaultValue: 'No applications yet' })}
            description={t('ladder.pipeline.emptyHint', {
              ns: 'site',
              defaultValue: 'Mark a job as applied from the Jobs page and it appears on the ladder.',
            })}
          />
          </div>
        ) : null}
      </div>

      {apps.length > 0 ? (
        <div className="lxr-band" data-ground="board">
          <div className="lxr-wrap">
          <div className="lxr-layout" data-open={selected ? 'true' : 'false'}>
            <Rack
              applications={apps}
              selectedId={selectedId}
              onSelect={(app) => setSelectedId(app.id as string)}
              onMove={handleMove}
            />

            {selected && (
              <ApplicationEditor
                key={selected.id as string}
                app={selected}
                resumeVersions={resumeVersions}
                onPatch={(patch) => void applyPatch(selected, patch)}
                onRecordOffer={() => setRecording(offerTargetOf(selected))}
                ownJobCount={ownJobCount}
                onJobChanged={() => void router.invalidate()}
                onJobDeleted={() => {
                  setSelectedId(null);
                  void router.invalidate();
                }}
                onClose={() => setSelectedId(null)}
              />
            )}
          </div>
          </div>
        </div>
      ) : null}

      <div className="lxr-wrap">
        {recording && (
          <OfferForm
            key={recording.applicationId}
            open
            onOpenChange={(open) => !open && setRecording(null)}
            target={recording}
            onSaved={() => void router.invalidate()}
          />
        )}
      </div>
    </div>
  );
}

function offerTargetOf(app: AnyRow): OfferTarget {
  const job = app.job as AnyRow | undefined;
  return {
    applicationId: app.id as string,
    company: ((job?.company as AnyRow | undefined)?.name as string | undefined) ?? '',
    title: (job?.title as string | undefined) ?? '',
  };
}

function ApplicationEditor({
  app,
  resumeVersions,
  onPatch,
  onRecordOffer,
  ownJobCount,
  onJobChanged,
  onJobDeleted,
  onClose,
}: {
  app: AnyRow;
  resumeVersions: Array<{
    id: string;
    filename: string;
    versionNumber: number;
    resumeName: string;
  }>;
  onPatch: (patch: ApplicationPatch) => void;
  onRecordOffer: () => void;
  ownJobCount: number;
  onJobChanged: () => void;
  onJobDeleted: () => void;
  onClose: () => void;
}) { const fmt = useLocaleFormat(); 
  const { t } = useTranslation(['site', 'ladder-offers', 'c-rmhladder']);
  const job = app.job as AnyRow | undefined;

  // Local draft for text fields; saved on blur
  const [draft, setDraft] = useState({
    resumeVersion: (app.resumeVersion as string) ?? '',
    referralName: (app.referralName as string) ?? '',
    contactEmail: (app.contactEmail as string) ?? '',
    notes: (app.notes as string) ?? '',
  });
  const [interviewDraft, setInterviewDraft] = useState('');
  const interviewDates = ((app.interviewDates as Array<Date | string> | undefined) ?? []).map(
    (value) => new Date(value),
  );

  function textField(label: string, field: keyof typeof draft, multiline = false) {
    const shared = {
      id: `rl-app-${field}`,
      value: draft[field],
      onChange: (e: React.ChangeEvent<HTMLInputElement | HTMLTextAreaElement>) =>
        setDraft((d) => ({ ...d, [field]: e.target.value })),
      onBlur: () => {
        if (draft[field] !== ((app[field] as string) ?? '')) {
          onPatch({ [field]: draft[field] || null } as ApplicationPatch);
        }
      },
    };
    return (
      <label className="rl-field" htmlFor={shared.id}>
        <span className="rl-label">{label}</span>
        {multiline ? <Textarea rows={4} {...shared} /> : <Input type="text" {...shared} />}
      </label>
    );
  }

  function dateValue(raw: unknown): string {
    if (!raw) return '';
    return new Date(raw as Date).toISOString().slice(0, 10);
  }

  return (
    <aside
      className="rl-app-editor lxr-drawer"
      aria-label={t('ladder.pipeline.details', { defaultValue: 'Application details' })}
    >
      <div className="rl-app-editor__head">
        <div>
          <p className="rl-label" dir="auto">
            {((job?.company as AnyRow | undefined)?.name as string) ??
              t('ladder.pipeline.application', { defaultValue: 'Application' })}
          </p>
          <h2 className="site-section-label rl-app-editor__title" dir="auto">
            {(job?.title as string) ?? t('ladder.pipeline.untitled', { defaultValue: 'Untitled role' })}
          </h2>
        </div>
        <Button
          type="button"
          variant="ghost"
          size="icon-sm"
          onClick={onClose}
          aria-label={t('ladder.pipeline.close', { defaultValue: 'Close editor' })}
        >
          <X aria-hidden />
        </Button>
      </div>

      {job && isOwnJob(job) && (
        <OwnJobControls job={job} ownJobCount={ownJobCount} onChanged={onJobChanged} onDeleted={onJobDeleted} />
      )}

      <label className="rl-field" htmlFor="rl-app-status">
        <span className="rl-label">{t('ladder.pipeline.stage', { defaultValue: 'Stage' })}</span>
        <Select
          id="rl-app-status"
                    value={app.status as string}
          onChange={(e) => onPatch({ status: e.target.value as ApplicationPatch['status'] })}
        >
          {ALL_STAGES.map((s) => (
            <option key={s} value={s}>
              {stageLabel(t, s)}
            </option>
          ))}
        </Select>
      </label>

      {app.status === 'offer' &&
        (app.offer ? (
          <Button asChild variant="default">
            <Link to="/rmhladder/offers">
              {t('pipeline.viewOffer', { ns: 'ladder-offers', defaultValue: 'View the offer' })}
            </Link>
          </Button>
        ) : (
          <Button type="button" variant="default" onClick={onRecordOffer}>
            {t('pipeline.recordOffer', { ns: 'ladder-offers', defaultValue: 'Record the offer' })}
          </Button>
        ))}

      <label className="rl-field" htmlFor="rl-app-applied">
        <span className="rl-label">{t('ladder.pipeline.appliedDate', { defaultValue: 'Applied date' })}</span>
        <Input
          id="rl-app-applied"
          type="date"
          value={dateValue(app.appliedDate)}
          onChange={(e) =>
            onPatch({ appliedDate: e.target.value ? new Date(e.target.value) : null })
          }
        />
      </label>

      <label className="rl-field" htmlFor="rl-app-followup">
        <span className="rl-label">{t('ladder.pipeline.followUpDate', { defaultValue: 'Follow-up date' })}</span>
        <Input
          id="rl-app-followup"
          type="date"
          value={dateValue(app.followUpDate)}
          onChange={(e) =>
            onPatch({ followUpDate: e.target.value ? new Date(e.target.value) : null })
          }
        />
      </label>

      <label className="rl-field" htmlFor="rl-app-resume-version-id">
        <span className="rl-label">{t('ladder.pipeline.resume', { defaultValue: 'Submitted resume' })}</span>
        <Select
          id="rl-app-resume-version-id"
                    value={(app.resumeVersionId as string | null) ?? ''}
          onChange={(event) => {
            const selected = resumeVersions.find((version) => version.id === event.target.value);
            onPatch({
              resumeVersionId: selected?.id ?? null,
              resumeVersion: selected
                ? `${selected.resumeName} · v${selected.versionNumber}`
                : null,
            });
          }}
        >
          <option value="">{t('ladder.pipeline.noneSelected', { defaultValue: 'None selected' })}</option>
          {resumeVersions.map((version) => (
            <option key={version.id} value={version.id}>
              {version.resumeName} · v{version.versionNumber} · {version.filename}
            </option>
          ))}
        </Select>
      </label>

      <div className="rl-field">
        <span className="rl-label">{t('ladder.pipeline.interviews', { defaultValue: 'Interviews' })}</span>
        <div className="flex flex-wrap gap-2">
          <Input
            aria-label={t('ladder.pipeline.interviewAt', { defaultValue: 'Interview date and time' })}
            type="datetime-local"
            className="w-auto min-w-0 flex-1"
            value={interviewDraft}
            onChange={(event) => setInterviewDraft(event.target.value)}
          />
          <Button
            type="button"
            variant="default"
            disabled={!interviewDraft || interviewDates.length >= 25}
            onClick={() => {
              const next = new Date(interviewDraft);
              if (Number.isNaN(next.getTime())) return;
              onPatch({ interviewDates: [...interviewDates, next] });
              setInterviewDraft('');
            }}
          >
            {t('ladder.pipeline.addInterview', { defaultValue: 'Add interview' })}
          </Button>
        </div>
        <div className="flex flex-wrap gap-2">
          {interviewDates.map((date, index) => (
            <span
              key={`${date.toISOString()}-${index}`}
              className="inline-flex items-center gap-2 rounded-site-sm border border-site-accent/30 bg-site-bg-subtle py-1 pr-1 pl-3 text-sm"
            >
              {fmt.dateTime(date)}
              <button
                type="button"
                className="touch-target inline-flex size-8 items-center justify-center rounded-site-sm text-site-text-muted transition-colors hover:text-site-text"
                aria-label={t('ladder.pipeline.removeInterview', {
                  defaultValue: 'Remove interview {{date}}',
                  date: fmt.dateTime(date),
                })}
                onClick={() =>
                  onPatch({
                    interviewDates: interviewDates.filter(
                      (_, candidateIndex) => candidateIndex !== index,
                    ),
                  })
                }
              >
                <X className="size-4" aria-hidden />
              </button>
            </span>
          ))}
        </div>
      </div>

      {textField(t('ladder.pipeline.referral', { defaultValue: 'Referral' }), 'referralName')}
      {textField(t('ladder.pipeline.contactEmail', { defaultValue: 'Contact email' }), 'contactEmail')}
      {textField(t('ladder.pipeline.notes', { defaultValue: 'Notes' }), 'notes', true)}
    </aside>
  );
}
