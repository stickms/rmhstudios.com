import { useId, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { Check, CloudOff, Copy, LoaderCircle, MonitorSmartphone, UserPlus } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { PageLayout } from '@/components/feed/PageLayout';
import { ReportDialog } from '@/components/moderation/ReportDialog';
import { useSession } from '@/components/Providers';
import { ToolboxSidebarTabs } from '@/components/toolbox/ToolboxSidebarTabs';
import { FieldError } from '@/components/toolbox/ToolFrame';
import { useArrival } from '@/components/ui/arrive';
import { Button } from '@/components/ui/button';
import { CopyButton } from '@/components/ui/copy-button';
import { EmptyState } from '@/components/ui/empty-state';
import { Skeleton } from '@/components/ui/skeleton';
import { Tabs } from '@/components/ui/tabs';
import { bingoPath } from '@/lib/toolbox/bingo';
import { cn } from '@/lib/utils';
import { setName, visibilityLabels } from './bingo-labels';
import { BingoEdit } from './BingoEdit';
import { BingoPaper } from './BingoPaper';
import { BingoPlay } from './BingoPlay';
import { BingoSetMenu } from './BingoSetMenu';
import { BingoShareDialog } from './BingoShareDialog';
import { useBingo, type Bingo } from './use-bingo';
import { useSetActions } from './use-set-actions';
import './bingo-sets.css';

export type BingoTab = 'edit' | 'print' | 'play';

/** Where the set stands: who can open it, and whether what is on the page is kept. */
function Standing({ bingo }: { bingo: Bingo }) {
  const { t } = useTranslation('toolbox');
  const { view, saving, onDevice, canEdit } = bingo;
  if (!view) return null;
  const { icon: Icon, label } = visibilityLabels(t)[view.visibility];
  return (
    <div className="t-meta flex flex-wrap items-center gap-x-4 gap-y-1">
      <span className="inline-flex items-center gap-1.5">
        {onDevice ? <MonitorSmartphone aria-hidden className="size-4" /> : <Icon aria-hidden className="size-4" />}
        {onDevice ? t('bingo-on-device', { defaultValue: 'On this device' }) : label}
      </span>
      {view.owner && view.role !== 'owner' && (
        <span>
          {t('bingo-by', { defaultValue: 'By' })} <bdi>{view.owner.name}</bdi>
        </span>
      )}
      {!canEdit && <span>{t('bingo-view-only', { defaultValue: 'View only' })}</span>}
      {canEdit && saving !== 'closed' && (
        <span role="status" className="inline-flex items-center gap-1.5">
          {saving === 'saved' ? (
            <>
              <Check aria-hidden className="size-4" />
              {t('bingo-saved', { defaultValue: 'Saved' })}
            </>
          ) : saving === 'saving' ? (
            <>
              <LoaderCircle aria-hidden className="size-4" />
              {t('bingo-saving', { defaultValue: 'Saving' })}
            </>
          ) : (
            <>
              <CloudOff aria-hidden className="size-4" />
              {t('bingo-trying', { defaultValue: 'Not saved yet, trying again' })}
            </>
          )}
        </span>
      )}
    </div>
  );
}

function SetSkeleton() {
  return (
    <div aria-busy="true" className="flex flex-col gap-6">
      <Skeleton className="h-10 w-64" />
      <div className="bingo-desk">
        <Skeleton className="h-96" />
        <Skeleton className="aspect-square w-full" />
      </div>
    </div>
  );
}

/** /tools/bingo/$id: one set. Its owner and editors change it, everyone it is open to prints it and plays it. */
export function BingoSetPage({
  id,
  card,
  tab,
  onTab,
}: {
  id: string;
  /** The card a player's link points at, counted from 0. */
  card: number | null;
  tab: BingoTab | null;
  onTab: (tab: BingoTab) => void;
}) {
  const { t } = useTranslation('toolbox');
  const { data: session } = useSession();
  const bingo = useBingo(id, card);
  const actions = useSetActions();
  const idBase = useId();
  const [sharing, setSharing] = useState(false);
  const [reporting, setReporting] = useState(false);
  const [keeping, setKeeping] = useState(false);
  const { status, view, setup, canEdit, onDevice, saving } = bingo;

  const arrival = useArrival(status !== 'loading');

  const page = (title: string, children: React.ReactNode, header?: React.ReactNode) => (
    <PageLayout
      title={title}
      userText
      backTo="/tools/bingo"
      backLabel={t('bingo-all-sets', { defaultValue: 'All sets' })}
      headerRight={header}
    >
      <ToolboxSidebarTabs current="bingo" />
      <div key={status} className={cn('bingo-room flex max-w-5xl flex-col gap-6 pt-2 pb-12', arrival)}>
        {children}
      </div>
    </PageLayout>
  );

  if (status === 'loading' || !view) {
    const name = t('bingo-set', { defaultValue: 'Bingo set' });
    if (status === 'missing')
      return page(
        name,
        <EmptyState
          title={t('bingo-missing', { defaultValue: 'You cannot open this set' })}
          description={
            onDevice
              ? t('bingo-missing-device', { defaultValue: 'It was made on another device, or deleted from this one.' })
              : session
                ? t('bingo-missing-body', {
                    defaultValue: 'It is private, or it no longer exists. Ask its owner to invite you.',
                  })
                : t('bingo-missing-signed-out', {
                    defaultValue: 'It is private, or it no longer exists. If you were invited, sign in to open it.',
                  })
          }
          action={
            !session && !onDevice ? (
              <Button asChild variant="primary">
                <Link to="/login" search={{ callbackURL: bingoPath(id) }}>
                  {t('bingo-ai-sign-in', { defaultValue: 'Sign in' })}
                </Link>
              </Button>
            ) : (
              <Button asChild variant="default">
                <Link to="/tools/bingo">{t('bingo-all-sets', { defaultValue: 'All sets' })}</Link>
              </Button>
            )
          }
        />,
      );
    if (status === 'failed')
      return page(
        name,
        <FieldError>
          {t('bingo-link-failed', {
            defaultValue: 'That set could not be opened. Check your connection and reload the page.',
          })}
        </FieldError>,
      );
    return page(name, <SetSkeleton />);
  }

  const title = setName(t, setup.title);
  const role = view.role;
  const current: BingoTab = tab && (tab !== 'edit' || canEdit) ? tab : canEdit && card === null ? 'edit' : 'play';
  const linkable = view.visibility === 'UNLISTED' || view.visibility === 'PUBLIC';
  const away = async (going: Promise<boolean>) => {
    if (await going) await actions.goHome();
  };
  /** Off this device and onto the account, where it can be shared. */
  const keep = async () => {
    setKeeping(true);
    await bingo.flush();
    const next = await actions.keep([id]);
    setKeeping(false);
    if (next) await actions.goTo(next, true);
  };

  const header = (
    <div className="flex items-center gap-2">
      {role !== 'viewer' && !onDevice && (
        <Button variant="primary" onClick={() => setSharing(true)}>
          <UserPlus aria-hidden />
          {t('bingo-share', { defaultValue: 'Share' })}
        </Button>
      )}
      {onDevice && session && (
        <Button variant="primary" loading={keeping} onClick={() => void keep()}>
          {t('bingo-keep-share', { defaultValue: 'Save and share' })}
        </Button>
      )}
      {role === 'viewer' && (
        <Button variant="default" onClick={() => void actions.copyOf(setup)}>
          <Copy aria-hidden />
          {t('bingo-make-copy', { defaultValue: 'Make a copy' })}
        </Button>
      )}
      <BingoSetMenu
        title={setup.title}
        onCopy={role === 'viewer' ? undefined : () => void actions.copyOf(setup)}
        onReport={role !== 'owner' && linkable && session ? () => setReporting(true) : undefined}
        onLeave={view.member ? () => void away(actions.leave(id, setup.title)) : undefined}
        onDelete={role === 'owner' ? () => void away(actions.remove(id, setup.title)) : undefined}
      />
    </div>
  );

  return page(
    title,
    <>
      <Standing bingo={bingo} />
      {view.hidden && (
        <FieldError>
          {t('bingo-hidden', {
            defaultValue: 'Moderators removed this set after a report. You can still open it, and nobody else can.',
          })}
        </FieldError>
      )}
      {saving === 'closed' && (
        <div className="flex flex-col items-start gap-3">
          <FieldError>
            {t('bingo-closed', {
              defaultValue: 'You can no longer change this set. What you changed since is only on this page.',
            })}
          </FieldError>
          <Button variant="default" onClick={() => void actions.copyOf(setup)}>
            <Copy aria-hidden />
            {t('bingo-make-copy', { defaultValue: 'Make a copy' })}
          </Button>
        </div>
      )}
      {onDevice && !session && (
        <p className="t-body text-site-text-muted">
          <Link to="/login" search={{ callbackURL: bingoPath(id) }} className="underline">
            {t('bingo-ai-sign-in', { defaultValue: 'Sign in' })}
          </Link>{' '}
          {t('bingo-device-note-one', { defaultValue: 'to keep this set on your account and share it.' })}
        </p>
      )}
      <Tabs
        idBase={idBase}
        value={current}
        onChange={(next) => onTab(next as BingoTab)}
        aria-label={t('bingo-view', { defaultValue: 'Bingo' })}
        tabs={[
          ...(canEdit ? [{ id: 'edit', label: t('bingo-tab-edit', { defaultValue: 'Edit' }) }] : []),
          { id: 'print', label: t('bingo-tab-print', { defaultValue: 'Print' }) },
          { id: 'play', label: t('bingo-tab-play', { defaultValue: 'Play' }) },
        ]}
      />
      <div role="tabpanel" id={`${idBase}-panel-${current}`} aria-labelledby={`${idBase}-tab-${current}`}>
        {current === 'edit' ? (
          <BingoEdit bingo={bingo} />
        ) : bingo.cards.length === 0 ? (
          <EmptyState
            title={t('bingo-no-cards', { defaultValue: 'No cards yet' })}
            description={t('bingo-no-cards-body', { defaultValue: 'The list of squares is too short for a card.' })}
            action={
              canEdit && (
                <Button variant="primary" onClick={() => onTab('edit')}>
                  {t('bingo-no-cards-go', { defaultValue: 'Add squares' })}
                </Button>
              )
            }
          />
        ) : current === 'print' ? (
          <BingoPaper bingo={bingo} />
        ) : (
          <BingoPlay bingo={bingo} player={card !== null} />
        )}
      </div>
      {role === 'viewer' && linkable && (
        <div>
          <CopyButton variant="default" size="default" value={`${window.location.origin}${bingoPath(id)}`}>
            {t('bingo-copy-link', { defaultValue: 'Copy link' })}
          </CopyButton>
        </div>
      )}
      {sharing && role !== 'viewer' && (
        <BingoShareDialog
          id={id}
          title={setup.title}
          visibility={view.visibility}
          isOwner={role === 'owner'}
          cards={bingo.cards.length}
          index={bingo.index}
          onChanged={() => {
            void bingo.check();
            void actions.refresh();
          }}
          onClose={() => setSharing(false)}
        />
      )}
      {reporting && <ReportDialog open onOpenChange={setReporting} entityType="bingo-set" entityId={id} />}
    </>,
    header,
  );
}
