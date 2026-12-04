import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { toast } from '@/lib/toast';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select } from '@/components/ui/select';
import { AdminRowsSkeleton } from '@/components/admin/AdminRowsSkeleton';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { Textarea } from '@/components/ui/textarea';
import { games } from '@/lib/catalog';
import { LOCALES } from '@/lib/i18n/config';
import type { NoticeSegment } from '@/lib/ops/schema';
import { send, useInsight } from './api';

interface Notice {
  id: string;
  title: string;
  body: string;
  segment: NoticeSegment;
  segmentValue: string | null;
  archived: boolean;
  createdAt: string;
  dismissed: number;
}

export function NoticesTab() {
  const { t } = useTranslation('f-ops');
  const { data, loading, reload } = useInsight<{ notices: Notice[] }>(
    '/api/admin/insights/notices',
  );
  const arrival = useArrival(!loading);
  const [title, setTitle] = useState('');
  const [body, setBody] = useState('');
  const [linkUrl, setLinkUrl] = useState('');
  const [segment, setSegment] = useState<NoticeSegment>('all');
  const [segmentValue, setSegmentValue] = useState('');
  const [busy, setBusy] = useState(false);

  const publish = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true);
    const r = await send('/api/admin/insights/notices', 'POST', {
      title,
      body,
      segment,
      ...(linkUrl.trim() ? { linkUrl: linkUrl.trim() } : {}),
      ...(segment === 'game' || segment === 'locale' ? { segmentValue } : {}),
    });
    setBusy(false);
    if (!r.ok)
      return void toast.error(
        t('notices-publish-failed', { defaultValue: 'Check the fields and try again.' }),
      );
    setTitle('');
    setBody('');
    setLinkUrl('');
    toast.success(t('notices-published', { defaultValue: 'Notice published.' }));
    await reload();
  };

  const archive = async (id: string) => {
    const r = await send('/api/admin/insights/notices', 'DELETE', { id });
    if (r.ok) await reload();
  };

  const segLabel = (n: Pick<Notice, 'segment' | 'segmentValue'>) =>
    n.segment === 'all'
      ? t('notices-seg-all', { defaultValue: 'Everyone' })
      : n.segment === 'new'
        ? t('notices-seg-new', { defaultValue: 'New members (under 7 days)' })
        : n.segment === 'game'
          ? t('notices-seg-game', { defaultValue: 'Players of {{value}}', value: n.segmentValue })
          : t('notices-seg-locale', { defaultValue: 'Locale {{value}}', value: n.segmentValue });

  return (
    <section className="space-y-[var(--site-section-gap)]">
      <form
        onSubmit={publish}
        className="space-y-3 border-t border-site-border pt-4 first:border-t-0 first:pt-0"
      >
        <div className="space-y-1">
          <Label htmlFor="notice-title">{t('notices-title', { defaultValue: 'Title' })}</Label>
          <Input
            id="notice-title"
            value={title}
            maxLength={120}
            required
            onChange={(e) => setTitle(e.target.value)}
          />
        </div>
        <div className="space-y-1">
          <Label htmlFor="notice-body">{t('notices-body', { defaultValue: 'Message' })}</Label>
          <Textarea
            id="notice-body"
            value={body}
            maxLength={500}
            required
            onChange={(e) => setBody(e.target.value)}
          />
        </div>
        <div className="space-y-1">
          <Label htmlFor="notice-link">
            {t('notices-link', { defaultValue: 'Link (optional)' })}
          </Label>
          <Input
            id="notice-link"
            value={linkUrl}
            maxLength={300}
            placeholder="/games"
            onChange={(e) => setLinkUrl(e.target.value)}
          />
        </div>
        <div className="grid gap-3 sm:grid-cols-2">
          <div className="space-y-1">
            <Label htmlFor="notice-seg">{t('notices-segment', { defaultValue: 'Audience' })}</Label>
            <Select
              id="notice-seg"
              value={segment}
              onChange={(e) => {
                setSegment(e.target.value as NoticeSegment);
                setSegmentValue('');
              }}
            >
              <option value="all">{t('notices-seg-all', { defaultValue: 'Everyone' })}</option>
              <option value="new">
                {t('notices-seg-new', { defaultValue: 'New members (under 7 days)' })}
              </option>
              <option value="game">
                {t('notices-seg-game-opt', { defaultValue: 'Players of a game' })}
              </option>
              <option value="locale">
                {t('notices-seg-locale-opt', { defaultValue: 'A language' })}
              </option>
            </Select>
          </div>
          {segment === 'game' && (
            <div className="space-y-1">
              <Label htmlFor="notice-game">{t('notices-game', { defaultValue: 'Game' })}</Label>
              <Select
                id="notice-game"
                value={segmentValue}
                required
                onChange={(e) => setSegmentValue(e.target.value)}
              >
                <option value="">{t('notices-pick', { defaultValue: 'Choose...' })}</option>
                {games.map((g) => (
                  <option key={g.id} value={g.id}>
                    {g.title}
                  </option>
                ))}
              </Select>
            </div>
          )}
          {segment === 'locale' && (
            <div className="space-y-1">
              <Label htmlFor="notice-locale">
                {t('notices-locale', { defaultValue: 'Language' })}
              </Label>
              <Select
                id="notice-locale"
                value={segmentValue}
                required
                onChange={(e) => setSegmentValue(e.target.value)}
              >
                <option value="">{t('notices-pick', { defaultValue: 'Choose...' })}</option>
                {LOCALES.map((l) => (
                  <option key={l} value={l}>
                    {l}
                  </option>
                ))}
              </Select>
            </div>
          )}
        </div>
        <Button type="submit" disabled={busy || !title.trim() || !body.trim()}>
          {t('notices-publish', { defaultValue: 'Publish notice' })}
        </Button>
      </form>

      {loading ? (
        <AdminRowsSkeleton
          label={t('notices-loading', { defaultValue: 'Loading notices' })}
          rows={3}
          lines={['t-body', 't-meta']}
          widths={['55%', '35%']}
          lineClassName="mt-1"
          trailing
        />
      ) : (
        <ul className={cn('divide-y divide-site-border border-t border-site-border', arrival)}>
          {(data?.notices ?? []).map((n) => (
            <li key={n.id} className="flex flex-wrap items-start justify-between gap-3 py-3">
              <div className="min-w-0 space-y-1">
                <p className="t-body font-semibold text-site-text">{n.title}</p>
                <p className="break-words t-body text-site-text-muted">{n.body}</p>
                <p className="t-body text-site-text-muted">
                  {segLabel(n)} {' - '}
                  {t('notices-dismissed', {
                    defaultValue: '{{count}} dismissed',
                    count: n.dismissed,
                  })}
                  {n.archived && ` - ${t('notices-archived', { defaultValue: 'archived' })}`}
                </p>
              </div>
              {!n.archived && (
                <Button size="xs" variant="default" onClick={() => archive(n.id)}>
                  {t('notices-archive', { defaultValue: 'Archive' })}
                </Button>
              )}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
