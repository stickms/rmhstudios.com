/**
 * RMH Ladder — Offers (sprint 03, feature 17).
 *
 * Offers recorded on applications, side by side with first-year and yearly
 * totals. Signed-out visitors are sent to sign in, like the rest of the
 * personal tabs.
 */
import { useState } from 'react';
import { createFileRoute, redirect } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Download, Scale } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { OfferCompare } from '@/components/rmhladder/OfferCompare';
import { OfferForm, type OfferTarget } from '@/components/rmhladder/OfferForm';
import { Button } from '@/components/rmhladder/ui/button';
import { useArrival } from '@/components/rmhladder/ui/arrive';
import { EmptyState } from '@/components/rmhladder/ui/empty-state';
import { SkeletonText } from '@/components/rmhladder/ui/skeleton';
import { getRequestSession } from '@/lib/auth-session.server';
import { api } from '@/lib/contract/client';
import { listOffersApi } from '@/lib/rmhladder/offers.contract';
import type { OfferDto } from '@/lib/rmhladder/offers';
import { noindexHead } from '@/lib/seo';
import { preloadFont } from '@/lib/fonts/self-hosted';
import postersCss from '@/components/rmhladder/offers/posters.css?url';
import postersFonts from '@/app/fonts/rmhladder-offers.css?url';
import schibstedLatin from '@/app/fonts/vendor/@fontsource-variable/schibsted-grotesk/files/schibsted-grotesk-latin-wght-normal.woff2?url';

const requireSignIn = createServerFn({
  method: 'GET',
}).handler(async () => {
  const session = await getRequestSession();
  if (!session?.user)
    throw redirect({
      to: '/login',
      search: {
        callbackURL: '/rmhladder/offers',
      },
    });
  return {
    ok: true as const,
  };
});

export const Route = createFileRoute('/rmhladder/offers')({
  head: () => ({
    ...noindexHead('Offers | RMH Ladder'),
    links: [{ rel: 'stylesheet', href: postersFonts }, preloadFont(schibstedLatin), { rel: 'stylesheet', href: postersCss }],
  }),
  loader: () => requireSignIn(),
  component: OffersPage,
});

const QUERY_KEY = ['ladder-offers'] as const;

function Wall({ children }: { children: React.ReactNode }) {
  const { t } = useTranslation('ladder-offers');
  return (
    <div className="lxp-offers lx-neutral">
      <div className="lxo-wrap">
        <header className="lxo-head">
          <p className="lxo-head__kicker">{t('page.kicker', { defaultValue: 'Your offers' })}</p>
          <h1 className="lxo-head__title">{t('page.title', { defaultValue: 'Pin them up and read across' })}</h1>
        </header>
        {children}
      </div>
    </div>
  );
}

function OffersPage() {
  const { t } = useTranslation('ladder-offers');
  const queryClient = useQueryClient();
  const { data, isLoading, isError, refetch } = useQuery({
    queryKey: QUERY_KEY,
    queryFn: () => api(listOffersApi),
  });
  const [recording, setRecording] = useState<OfferTarget | null>(null);
  const [editing, setEditing] = useState<OfferDto | null>(null);
  const arrival = useArrival(Boolean(data));

  const reload = () =>
    void queryClient.invalidateQueries({
      queryKey: QUERY_KEY,
    });

  if (isLoading) {
    // The intro is a fixed sentence, so it renders for real. Under it, the comparison's shape: a header row of
    // offers (company over title) beside the field column, then ruled rows of a label and one value per offer.
    return (
      <Wall>
      <div className="space-y-6">
        <p className="lxo-intro">
          {t('page.intro', {
            defaultValue: 'Compare what each offer pays in a year. Totals are per currency; nothing is converted.',
          })}
        </p>
        <div
          role="status"
          aria-label={t('page.loading', {
            defaultValue: 'Loading offers',
          })}
        >
          <div aria-hidden>
            <div className="grid grid-cols-[minmax(0,8rem)_1fr_1fr] gap-x-4 border-b border-site-border py-3 md:grid-cols-[10rem_1fr_1fr]">
              <span />
              {[0, 1].map((i) => (
                <div key={i} className="min-w-0">
                  <SkeletonText variant="t-heading" widths={['8rem']} />
                  <SkeletonText variant="t-body" widths={['10rem']} />
                </div>
              ))}
            </div>
            {[0, 1, 2, 3].map((row) => (
              <div
                key={row}
                className="grid grid-cols-[minmax(0,8rem)_1fr_1fr] gap-x-4 border-b border-site-border py-3 md:grid-cols-[10rem_1fr_1fr]"
              >
                <SkeletonText variant="t-label" widths={['5rem']} />
                <SkeletonText variant="t-body" widths={['6rem']} />
                <SkeletonText variant="t-body" widths={['6rem']} />
              </div>
            ))}
          </div>
        </div>
      </div>
      </Wall>
    );
  }

  if (isError || !data) {
    return (
      <Wall>
      <EmptyState
        icon={Scale}
        title={t('page.error', {
          defaultValue: 'Offers did not load',
        })}
        description={t('page.errorHint', {
          defaultValue: 'Check your connection and try again.',
        })}
        action={
          <Button type="button" variant="default" onClick={() => void refetch()}>
            {t('page.retry', {
              defaultValue: 'Try again',
            })}
          </Button>
        }
      />
      </Wall>
    );
  }

  const { offers, pending, openApplications } = data;

  return (
    <Wall>
    <div className={`space-y-6 ${arrival ?? ''}`}>
      <div className="lxo-bar">
        <p className="lxo-intro">
          {t('page.intro', {
            defaultValue: 'Compare what each offer pays in a year. Totals are per currency; nothing is converted.',
          })}
        </p>
        {offers.length > 0 && (
          <Button asChild size="sm" variant="default">
            <a href="/api/rmhladder/export?kind=offers" download>
              <Download aria-hidden />{' '}
              {t('page.export', {
                defaultValue: 'Export CSV',
              })}
            </a>
          </Button>
        )}
      </div>

      {pending.length > 0 && (
        <section aria-labelledby="offers-pending">
          <h2 id="offers-pending" className="lxo-pending__h">
            {t('page.pendingTitle', {
              defaultValue: 'Offers to record',
            })}
          </h2>
          <ul>
            {pending.map((application) => (
              <li
                key={application.applicationId}
                className="lxo-pending__row"
              >
                <span className="t-body">
                  {application.title}
                  <span className="t-meta block">{application.company}</span>
                </span>
                <Button type="button" size="sm" variant="default" onClick={() => setRecording(application)}>
                  {t('page.record', {
                    defaultValue: 'Record the offer',
                  })}
                </Button>
              </li>
            ))}
          </ul>
        </section>
      )}

      {offers.length === 0 ? (
        <EmptyState
          icon={Scale}
          title={t('page.empty', {
            defaultValue: 'No offers recorded',
          })}
          description={t('page.emptyHint', {
            defaultValue: 'Move an application to Offer on the pipeline, then record the pay to compare it here.',
          })}
        />
      ) : (
        <OfferCompare offers={offers} openApplications={openApplications} onEdit={setEditing} onChanged={reload} />
      )}

      {recording && (
        <OfferForm
          key={recording.applicationId}
          open
          onOpenChange={(open) => !open && setRecording(null)}
          target={recording}
          onSaved={reload}
        />
      )}
      {editing && (
        <OfferForm
          key={editing.id}
          open
          onOpenChange={(open) => !open && setEditing(null)}
          offer={editing}
          onSaved={reload}
        />
      )}
    </div>
    </Wall>
  );
}
