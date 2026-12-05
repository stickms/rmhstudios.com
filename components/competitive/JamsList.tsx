import { useRefusalText } from '@/components/errors/useRefusalText';
import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { jamsQuery } from '@/lib/competitive/jams.queries';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { toast } from '@/lib/toast';
import { Button } from '@/components/ui/button';
import { Section } from '@/components/ui/rules';
import { Badge } from '@/components/ui/badge';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { EmptyState } from '@/components/ui/empty-state';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { useSession } from '@/components/Providers';
import { Hammer } from 'lucide-react';
import { api } from '@/lib/contract/client';
import { createJamApi } from '@/lib/competitive/jams.contract';
import { ARRIVE, useArrival, useArrivingKeys } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { ThemeVoteOpenLabel } from './JamThemeVote';
import { EMPTY_THEME_VOTING, JamThemeFormFields, type ThemeVotingDraft } from './JamThemeFormFields';

interface JamSummary {
  slug: string;
  title: string;
  description: string;
  theme: string | null;
  startsAt: string;
  submitEndsAt: string;
  ratingEndsAt: string;
  phase: 'upcoming' | 'open' | 'rating' | 'done';
  /** s07-07: a jam whose theme members vote on, and whether marks are being taken now. */
  themeVoting: boolean;
  themeVoteOpen: boolean;
}

export function PhaseBadge({ phase }: { phase: JamSummary['phase'] }) {
  const { t } = useTranslation('f-competitive');
  const label = {
    upcoming: t('jam-upcoming', { defaultValue: 'Upcoming' }),
    open: t('jam-open', { defaultValue: 'Submissions open' }),
    rating: t('jam-rating', { defaultValue: 'Rating' }),
    done: t('jam-done', { defaultValue: 'Results' }),
  }[phase];
  return (
    <Badge variant={phase === 'open' ? 'default' : phase === 'done' ? 'success' : 'default'}>
      {label}
    </Badge>
  );
}

function AdminForm({ onCreated }: { onCreated: () => void }) {
  const { t } = useTranslation('f-competitive');
  const refusalText = useRefusalText();
  const [busy, setBusy] = useState(false);
  const [voting, setVoting] = useState<ThemeVotingDraft>(EMPTY_THEME_VOTING);
  const submit = async (e: React.FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    const f = new FormData(e.currentTarget);
    const text = (k: string) => String(f.get(k) ?? '');
    // An unparseable date throws here, into the catch below (as `.toISOString()` did).
    const when = (k: string) => {
      const d = new Date(text(k));
      if (Number.isNaN(d.getTime())) throw new RangeError('Invalid time value');
      return d;
    };
    setBusy(true);
    try {
      await api(createJamApi, {
        body: {
          title: text('title'),
          description: text('description'),
          // A voting jam's `theme` stands in as its first candidate until the vote resolves at the start.
          theme: voting.enabled ? (voting.candidates[0] ?? '').trim() : text('theme'),
          startsAt: when('startsAt'),
          submitEndsAt: when('submitEndsAt'),
          ratingEndsAt: when('ratingEndsAt'),
          ...(voting.enabled
            ? {
                themeVoting: true,
                themeCandidates: voting.candidates,
                ...(voting.opensAt ? { themeVoteOpensAt: when('themeOpensAt') } : {}),
              }
            : {}),
        },
      });
      toast.success(t('jam-created', { defaultValue: 'Jam created' }));
      onCreated();
    } catch (e) {
      toast.error(
        refusalText.maybe(e) ?? t('jam-create-failed', { defaultValue: 'Could not create the jam' }),
      );
    } finally {
      setBusy(false);
    }
  };
  const field = (name: string, label: string, type = 'text', required = true) => (
    <div className="space-y-1.5">
      <Label htmlFor={`jam-${name}`}>{label}</Label>
      <Input id={`jam-${name}`} name={name} type={type} required={required} />
    </div>
  );
  return (
    <Section className="p-4">
      <form onSubmit={submit} className="grid gap-3 sm:grid-cols-2">
        {field('title', t('jam-f-title', { defaultValue: 'Title' }))}
        {voting.enabled ? (
          <div />
        ) : (
          field('theme', t('jam-f-theme', { defaultValue: 'Secret theme (revealed at start)' }))
        )}
        <div className="sm:col-span-2">
          {field('description', t('jam-f-desc', { defaultValue: 'Description' }))}
        </div>
        {field('startsAt', t('jam-f-start', { defaultValue: 'Starts' }), 'datetime-local')}
        {field(
          'submitEndsAt',
          t('jam-f-submit', { defaultValue: 'Submissions close' }),
          'datetime-local',
        )}
        {field(
          'ratingEndsAt',
          t('jam-f-rating', { defaultValue: 'Rating closes' }),
          'datetime-local',
        )}
        <JamThemeFormFields value={voting} onChange={setVoting} />
        <div className="sm:col-span-2">
          <Button type="submit" loading={busy}>
            {t('jam-create', { defaultValue: 'Create jam' })}
          </Button>
        </div>
      </form>
    </Section>
  );
}

export function JamsList() { const fmt = useLocaleFormat(); 
  const { t } = useTranslation('f-competitive');
  const { data: session } = useSession();
  const isAdmin = (session?.user as { isAdmin?: boolean } | undefined)?.isAdmin ?? false;
  const [showForm, setShowForm] = useState(false);

  // Seeded by the /jams loader. A failed load shows the empty list, as before.
  const list = useQuery({ ...jamsQuery(), retry: false });
  const jams: JamSummary[] | null = list.isPending ? null : (list.data?.jams ?? []);
  const arrival = useArrival(jams !== null);
  const isNew = useArrivingKeys(jams?.map((j) => j.slug) ?? []);
  const load = async () => {
    await list.refetch();
  };

  return (
    <div className="space-y-4 max-w-3xl">
      {isAdmin && (
        <div className="space-y-3">
          <Button variant="default" onClick={() => setShowForm((v) => !v)}>
            {t('jam-new', { defaultValue: 'New jam' })}
          </Button>
          {showForm && (
            <AdminForm
              onCreated={() => {
                setShowForm(false);
                void load();
              }}
            />
          )}
        </div>
      )}
      {jams === null ? (
        // The jam rows: on rules, `py-3`, a title and its phase, two lines of description, the dates.
        <div role="status" aria-label={t('jam-loading', { defaultValue: 'Loading jams…' })}>
          {[0, 1, 2].map((i) => (
            <div key={i} className="border-b border-site-border py-3" aria-hidden>
              <div className="flex flex-col gap-2">
                <div className="flex h-6 items-center justify-between gap-2">
                  <Skeleton className="h-4" style={{ inlineSize: i % 2 ? '36%' : '48%' }} />
                  <Skeleton className="h-5 w-16" />
                </div>
                <SkeletonText lineClassName="text-sm" lines={2} widths={['94%', '62%']} />
                <div className="flex h-4 items-center">
                  <Skeleton className="h-3 w-56" />
                </div>
              </div>
            </div>
          ))}
        </div>
      ) : jams.length === 0 ? (
        <EmptyState
          icon={Hammer}
          className={arrival}
          title={t('jam-none', { defaultValue: 'No game jams yet. Check back soon.' })}
        />
      ) : (
        jams.map((j) => (
          <Link
            key={j.slug}
            to="/jams/$slug"
            params={{ slug: j.slug }}
            className={cn('block border-b border-site-border py-3 row-hover', arrival, isNew(j.slug) && ARRIVE)}
          >
            <div className="flex flex-col gap-2">
              <div className="flex items-center justify-between gap-2">
                <h2 className="font-semibold truncate">{j.title}</h2>
                <PhaseBadge phase={j.phase} />
              </div>
              <p dir="auto" className="text-sm text-site-text-muted line-clamp-2">{j.description}</p>
              <p className="text-xs text-site-text-muted">
                {fmt.dateTime(new Date(j.startsAt))} →{' '}
                {fmt.dateTime(new Date(j.submitEndsAt))}
              </p>
              {j.themeVoteOpen && (
                <ThemeVoteOpenLabel />
              )}
            </div>
          </Link>
        ))
      )}
    </div>
  );
}
