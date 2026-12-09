import { useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useQuery } from '@tanstack/react-query';
import { toast } from '@/lib/toast';
import { Camera, ThumbsUp, Trash2 } from 'lucide-react';
import { useSession } from '@/components/Providers';
import { PageLayout } from '@/components/feed/PageLayout';
import { Button } from '@/components/ui/button';
import { EmptyState } from '@/components/ui/empty-state';
import { IconButton } from '@/components/ui/icon-button';
import { Input } from '@/components/ui/input';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { useArrival } from '@/components/ui/arrive';
import { fetchJson } from '@/lib/http';
import { Cells } from '@/components/ui/rules';
import { addDays } from '@/lib/delight/shared';
import { cn } from '@/lib/utils';

interface Entry {
  id: string;
  dayKey: string;
  imageUrl: string;
  caption: string;
  votes: number;
  mine: boolean;
  by: { name: string | null };
}
interface PageData {
  today: string;
  votedFor: string | null;
  nominations: Entry[];
  winners: Entry[];
}

/** Z6 — /photo-of-the-day: nominate by upload, one vote a day, yesterday's winner on top. */
export function PhotoPage() {
  const { t } = useTranslation('f-delight');
  const { data: session } = useSession();
  const isAdmin = !!(session?.user as { isAdmin?: boolean } | undefined)?.isAdmin;
  const q = useQuery({
    queryKey: ['delight', 'potd'],
    queryFn: () => fetchJson<PageData>('/api/photo-of-the-day'),
  });
  const arrival = useArrival(!q.isPending);
  const fileRef = useRef<HTMLInputElement>(null);
  const [caption, setCaption] = useState('');
  const [busy, setBusy] = useState(false);

  const act = async (fn: () => Promise<unknown>, ok?: string) => {
    setBusy(true);
    try {
      await fn();
      if (ok) toast.success(ok);
      await q.refetch();
    } catch (e) {
      toast.error(
        e instanceof Error ? e.message : t('potd-error', { defaultValue: 'Something went wrong' }),
      );
    } finally {
      setBusy(false);
    }
  };

  const upload = () => {
    const file = fileRef.current?.files?.[0];
    if (!file) return;
    const form = new FormData();
    form.append('image', file);
    form.append('caption', caption);
    void act(
      () => fetchJson('/api/photo-of-the-day', { method: 'POST', body: form }),
      t('potd-nominated', { defaultValue: 'Nominated! Voting runs until midnight UTC.' }),
    ).then(() => {
      setCaption('');
      if (fileRef.current) fileRef.current.value = '';
    });
  };

  const d = q.data;
  const yesterday = d?.winners.find((w) => w.dayKey === addDays(d.today, -1));
  const older = d?.winners.filter((w) => w !== yesterday) ?? [];

  return (
    <PageLayout
      title={t('potd-title', { defaultValue: 'Photo of the day' })}
      description={t('potd-desc', {
        defaultValue:
          'Nominate one image a day, such as a photo-mode capture. Everyone gets one vote; the winner is featured tomorrow.',
      })}
    >
      <div className="max-w-3xl space-y-[var(--site-section-gap)] pt-4 pb-12">
        {/* Yesterday's winner and the nomination form sit above the nominations, so they are held while the day loads:
            the winner as its photo's frame and caption line, the form drawn disabled. They used to mount after the
            data, above the list's skeleton, and push it down. */}
        {q.isPending && (
          <section className="space-y-3 py-3" aria-busy="true">
            <h2 className="site-section-label">{t('potd-winner', { defaultValue: 'Yesterday’s winner' })}</h2>
            <Skeleton className="aspect-video w-full rounded-site-sm" />
            <SkeletonText variant="t-body" widths={['14rem']} />
          </section>
        )}

        {yesterday && (
          <section
            className={cn('space-y-3 py-3', arrival)}
            aria-labelledby="potd-winner"
          >
            <h2 id="potd-winner" className="site-section-label">
              {t('potd-winner', { defaultValue: 'Yesterday’s winner' })}
            </h2>
            <img src={yesterday.imageUrl} alt={yesterday.caption} className="w-full rounded-site-sm" />
            <p className="text-sm text-site-text-muted">
              {t('potd-by', { defaultValue: 'By {{name}}', name: yesterday.by.name ?? '' })}
              {yesterday.caption && ` - ${yesterday.caption}`}
            </p>
          </section>
        )}

        {session && (q.isPending || (d && !d.nominations.some((n) => n.mine))) && (
          <form
            className="space-y-3 py-3"
            onSubmit={(e) => {
              e.preventDefault();
              upload();
            }}
          >
            <fieldset disabled={q.isPending} className="m-0 min-w-0 space-y-3 border-0 p-0">
            <label className="block text-sm text-site-text-muted">
              <span className="mb-2 block">
                {t('potd-image', { defaultValue: 'Your image (up to 5 MB)' })}
              </span>
              <input
                ref={fileRef}
                type="file"
                accept="image/*"
                required
                className="w-full text-sm text-site-text-muted file:me-3 file:min-h-11 file:cursor-pointer file:rounded-full file:border-0 file:bg-site-bg-subtle file:px-4 file:text-sm file:font-medium file:text-site-text"
              />
            </label>
            <Input
              value={caption}
              maxLength={140}
              onChange={(e) => setCaption(e.target.value)}
              aria-label={t('potd-caption', { defaultValue: 'Caption (optional)' })}
              placeholder={t('potd-caption', { defaultValue: 'Caption (optional)' })}
            />
            <Button type="submit" variant="default" loading={busy}>
              <Camera className="size-4" aria-hidden />
              {t('potd-nominate', { defaultValue: 'Nominate' })}
            </Button>
            </fieldset>
          </form>
        )}

        <section aria-labelledby="potd-today">
          <h2 id="potd-today" className="site-section-label mb-3">
            {t('potd-today', { defaultValue: 'Today’s nominations' })}
          </h2>
          {q.isPending ? (
            <Cells columns={2}>
              {[0, 1].map((i) => (
                <li key={i} aria-hidden className="space-y-3 py-3">
                  <Skeleton className="aspect-video w-full rounded-site-sm" />
                  <SkeletonText variant="t-body" widths={[i ? '60%' : '75%']} />
                  <Skeleton className="h-9 w-20 pointer-coarse:h-11" />
                </li>
              ))}
            </Cells>
          ) : !d?.nominations.length ? (
            <EmptyState
              className={arrival}
              icon={Camera}
              title={t('potd-none', { defaultValue: 'No nominations yet. Be the first!' })}
            />
          ) : (
            <Cells columns={2} className={arrival}>
              {d.nominations.map((n) => (
                <li key={n.id} className="space-y-3 py-3">
                  <img
                    src={n.imageUrl}
                    alt={n.caption}
                    loading="lazy"
                    className="aspect-video w-full rounded-site-sm object-cover"
                  />
                  <p className="truncate text-sm text-site-text">
                    {n.caption || t('potd-untitled', { defaultValue: 'Untitled' })}
                    <span className="text-site-text-muted"> - {n.by.name}</span>
                  </p>
                  <div className="flex items-center gap-2">
                    {session && !n.mine && (
                      <Button
                        size="sm"
                        variant="default"
                        aria-pressed={d.votedFor === n.id}
                        className={d.votedFor === n.id ? 'border-site-text font-semibold' : undefined}
                        disabled={busy || d.votedFor !== null}
                        onClick={() =>
                          void act(() =>
                            fetchJson('/api/photo-of-the-day/vote', {
                              method: 'POST',
                              headers: { 'Content-Type': 'application/json' },
                              body: JSON.stringify({ nominationId: n.id }),
                            }),
                          )
                        }
                      >
                        <ThumbsUp className="size-4" aria-hidden />
                        {t('potd-vote', { defaultValue: 'Vote' })}
                      </Button>
                    )}
                    <span className="text-sm tabular-nums text-site-text-muted">
                      {t('potd-votes', { defaultValue_one: '{{count}} vote', defaultValue: '{{count}} votes', count: n.votes })}
                    </span>
                    {(n.mine || isAdmin) && (
                      <IconButton
                        icon={Trash2}
                        variant="ghost"
                        size="icon-sm"
                        className="ms-auto"
                        label={t('potd-remove', { defaultValue: 'Remove photo' })}
                        onClick={() =>
                          void act(() =>
                            fetchJson(`/api/photo-of-the-day/${n.id}`, { method: 'DELETE' }),
                          )
                        }
                      />
                    )}
                  </div>
                </li>
              ))}
            </Cells>
          )}
        </section>

        {older.length > 0 && (
          <section aria-labelledby="potd-past" className={arrival}>
            <h2 id="potd-past" className="site-section-label mb-3">
              {t('potd-past', { defaultValue: 'Recent winners' })}
            </h2>
            <Cells columns={2}>
              {older.map((w) => (
                <li key={w.id} className="space-y-2 py-3">
                  <img
                    src={w.imageUrl}
                    alt={w.caption}
                    loading="lazy"
                    className="aspect-video w-full rounded-site-sm object-cover"
                  />
                  <p className="truncate text-xs text-site-text-muted">{w.dayKey}</p>
                </li>
              ))}
            </Cells>
          </section>
        )}
      </div>
    </PageLayout>
  );
}
