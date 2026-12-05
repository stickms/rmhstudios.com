import { createFileRoute } from '@tanstack/react-router';
import { AdminBody } from '@/components/admin/AdminBody';
import { PageLayout } from '@/components/feed/PageLayout';
import { useCallback, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useConfirm } from '@/components/ui/confirm-dialog';
import { ShieldAlert, Trash2 } from 'lucide-react';
import { AdminRowsSkeleton } from '@/components/admin/AdminRowsSkeleton';
import { Button } from '@/components/ui/button';
import { Select } from '@/components/ui/select';
import { Textarea } from '@/components/ui/textarea';
import { EmptyState } from '@/components/ui/empty-state';
import { toast } from '@/lib/toast';
import { PageTabs } from '@/components/feed/PageTabs';
import { Badge } from '@/components/ui/badge';
import {
  listSecurityReports,
  updateSecurityReport,
  type SecurityReportDTO,
} from '@/lib/security-reports';
import {
  SECURITY_REPORT_STATUSES,
  SECURITY_STATUS_LABELS,
  securityCategoryLabel,
  type SecurityReportStatus,
} from '@/lib/security-report-schema';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';

export const Route = createFileRoute('/_site/admin/security-reports')({
  head: () => ({ meta: [{ title: 'Security Reports | RMH Studios' }] }),
  component: AdminSecurityReportsPage,
});

const SEVERITY_ORDER: Record<string, number> = { critical: 0, high: 1, medium: 2, low: 3 };

function AdminSecurityReportsPage() {
  const { t } = useTranslation('admin');
  const confirm = useConfirm();
  const [status, setStatus] = useState<SecurityReportStatus>('NEW');
  const [items, setItems] = useState<SecurityReportDTO[]>([]);
  const [counts, setCounts] = useState<Record<string, number>>({});
  const [loading, setLoading] = useState(true);
  const [busyId, setBusyId] = useState<string | null>(null);
  const arrival = useArrival(!loading);

  const load = useCallback(async (s: SecurityReportStatus) => {
    setLoading(true);
    try {
      const data = await listSecurityReports({ data: s });
      const sorted = [...data.items].sort(
        (a, b) => (SEVERITY_ORDER[a.severity] ?? 9) - (SEVERITY_ORDER[b.severity] ?? 9),
      );
      setItems(sorted);
      setCounts(data.counts ?? {});
    } catch {
      toast.error(t('reports-load-failed', { defaultValue: 'Failed to load reports' }));
    } finally {
      setLoading(false);
    }
  }, [t]);

  useEffect(() => {
    load(status);
  }, [status, load]);

  const changeStatus = async (id: string, next: SecurityReportStatus) => {
    setBusyId(id);
    try {
      const res = await updateSecurityReport({ data: { id, status: next } });
      if (res.ok) {
        toast.success(t('marked-status', { label: SECURITY_STATUS_LABELS[next], defaultValue: 'Marked {{label}}' }));
        if (next !== status) setItems((prev) => prev.filter((r) => r.id !== id));
        setCounts((prev) => ({ ...prev }));
        load(status);
      } else {
        toast.error(res.error ?? t('update-failed', { defaultValue: 'Update failed' }));
      }
    } catch {
      toast.error(t('update-failed', { defaultValue: 'Update failed' }));
    } finally {
      setBusyId(null);
    }
  };

  const saveNotes = async (id: string, adminNotes: string) => {
    setBusyId(id);
    try {
      const res = await updateSecurityReport({ data: { id, adminNotes } });
      if (res.ok) toast.success(t('notes-saved', { defaultValue: 'Notes saved' }));
      else toast.error(res.error ?? t('save-failed', { defaultValue: 'Save failed' }));
    } catch {
      toast.error(t('save-failed', { defaultValue: 'Save failed' }));
    } finally {
      setBusyId(null);
    }
  };

  const remove = async (id: string) => {
    if (
      !(await confirm({
        title: t('delete-report-confirm', { defaultValue: 'Delete this report permanently?' }),
        description: t('cannot-be-undone', { defaultValue: 'This cannot be undone.' }),
        danger: true,
      }))
    )
      return;
    setBusyId(id);
    try {
      const res = await updateSecurityReport({ data: { id, delete: true } });
      if (res.ok) {
        toast.success(t('report-deleted', { defaultValue: 'Report deleted' }));
        setItems((prev) => prev.filter((r) => r.id !== id));
        load(status);
      } else {
        toast.error(res.error ?? t('delete-failed', { defaultValue: 'Delete failed' }));
      }
    } catch {
      toast.error(t('delete-failed', { defaultValue: 'Delete failed' }));
    } finally {
      setBusyId(null);
    }
  };

  return (
    <PageLayout
      title={t('security-reports-title', { defaultValue: 'Security Reports' })}
      description={t('security-reports-description', {
        defaultValue: 'Triage and resolve bug-bounty submissions from the /security page.',
      })}
      backTo="/admin"
      backLabel={t('back-to-admin', { defaultValue: 'Back to admin' })}
      wide
    >
        {/* The byte-identical twin of the switcher in admin/reports.tsx — same
            hand-rolled accent pill, same missing `aria-pressed`. Both are
            `Tabs` now, which is what stops them drifting apart again. */}
      <PageTabs
          tabs={SECURITY_REPORT_STATUSES.map((s) => ({
            id: s,
            label: SECURITY_STATUS_LABELS[s],
            count: counts[s] || undefined,
          }))}
          value={status}
          onChange={(id) => setStatus(id as SecurityReportStatus)}
          aria-label={t('security-reports', { defaultValue: 'Security reports' })}
        />

      <AdminBody>
        {loading ? (
          <AdminRowsSkeleton
            label={t('security-reports-loading', { defaultValue: 'Loading security reports' })}
            rows={4}
            lines={['t-meta', 't-heading', 't-body']}
            widths={['30%', '50%', '85%']}
            actions={2}
            listClassName="divide-y divide-site-border"
            rowClassName="space-y-3 py-4 first:pt-0 last:pb-0"
          />
        ) : items.length === 0 ? (
          <EmptyState
            className={arrival}
            icon={ShieldAlert}
            title={t('security-queue-empty', { defaultValue: 'Nothing here. This queue is clear.' })}
          />
        ) : (
          <ul className={cn('divide-y divide-site-border', arrival)}>
            {items.map((r) => (
              <ReportCard
                key={r.id}
                report={r}
                busy={busyId === r.id}
                onStatus={changeStatus}
                onNotes={saveNotes}
                onDelete={remove}
              />
            ))}
          </ul>
        )}
      </AdminBody>
    </PageLayout>
  );
}

function ReportCard({
  report,
  busy,
  onStatus,
  onNotes,
  onDelete,
}: {
  report: SecurityReportDTO;
  busy: boolean;
  onStatus: (id: string, next: SecurityReportStatus) => void;
  onNotes: (id: string, notes: string) => void;
  onDelete: (id: string) => void;
}) { const fmt = useLocaleFormat(); 
  const { t } = useTranslation('admin');
  const [notes, setNotes] = useState(report.adminNotes ?? '');

  return (
    <li className="space-y-3 py-4 first:pt-0 last:pb-0">
      <div className="flex flex-wrap items-start justify-between gap-2">
        <div className="min-w-0">
          <div className="mb-2 flex flex-wrap items-center gap-2">
            <Badge variant="danger" className="capitalize">
              {report.severity}
            </Badge>
            <Badge variant="default">{securityCategoryLabel(report.category)}</Badge>
          </div>
          <h3 className="t-heading text-site-text break-words">{report.title}</h3>
        </div>
        <span className="t-meta whitespace-nowrap">
          {fmt.relative(new Date(report.createdAt))}
        </span>
      </div>

      {report.affectedArea ? (
        <p className="t-body break-words text-site-text">
          <span className="text-site-text-muted">{t('affected-label', { defaultValue: 'Affected:' })}</span> {report.affectedArea}
        </p>
      ) : null}

      <p className="whitespace-pre-wrap break-words t-body text-site-text">{report.description}</p>

      {report.reporterName || report.reporterEmail || report.userId ? (
        <p className="t-body break-words text-site-text">
          <span className="text-site-text-muted">{t('reporter-label', { defaultValue: 'Reporter:' })}</span>{' '}
          {report.reporterName || t('anonymous', { defaultValue: 'Anonymous' })}
          {report.reporterEmail ? (
            <>
              {' · '}
              <a className="underline" href={`mailto:${report.reporterEmail}`}>
                {report.reporterEmail}
              </a>
            </>
          ) : null}
          {report.userId ? <span className="text-site-text-muted"> · {t('signed-in-user', { defaultValue: 'signed-in user' })}</span> : null}
        </p>
      ) : null}

      <Textarea aria-label={t('field-triage-notes', { defaultValue: 'Triage notes' })}
        rows={2}
        placeholder={t('triage-notes-placeholder', { defaultValue: 'Internal triage notes…' })}
        value={notes}
        onChange={(e) => setNotes(e.target.value)}
      />

      <div className="flex flex-wrap items-center gap-2">
        <label className="sr-only" htmlFor={`status-${report.id}`}>
          {t('status-label', { defaultValue: 'Status' })}
        </label>
        <Select
          controlSize="sm"
          id={`status-${report.id}`}
          value={report.status}
          disabled={busy}
          onChange={(e) => onStatus(report.id, e.target.value as SecurityReportStatus)}
        >
          {SECURITY_REPORT_STATUSES.map((s) => (
            <option key={s} value={s}>
              {SECURITY_STATUS_LABELS[s]}
            </option>
          ))}
        </Select>
        <Button variant="default" size="sm" onClick={() => onNotes(report.id, notes)} loading={busy}>
          {t('save-notes', { defaultValue: 'Save notes' })}
        </Button>
        <Button
          variant="ghost"
          size="icon-sm"
          onClick={() => onDelete(report.id)}
          disabled={busy}
          className="ms-auto text-site-danger"
          aria-label={t('delete-report', { defaultValue: 'Delete report' })}
        >
          <Trash2 aria-hidden />
        </Button>
      </div>
    </li>
  );
}
