/**
 * The profile's "…" (Meniscus, profile pattern): the head keeps two choices, Follow and Message, and every other act
 * is a named row in this one menu, above the moderation rows (ProfileMenu). Nothing is lost: each row keeps the label
 * its old icon carried in a tooltip, and the dialogs it opened open from here.
 *
 * Someone else's profile: call, group call, office hours, compare, tip, gift, notify about builds, add to a list, copy
 * link, then mute, block and report. Your own: analytics, customization, preview, share card and copy link. Signed
 * out: copy link.
 */
import { lazy, Suspense, useState } from 'react';
import { useNavigate } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import {
  CalendarClock,
  ChartColumn,
  Coins,
  Eye,
  Gift,
  Heart,
  Link2,
  ListPlus,
  Palette,
  Phone,
  QrCode,
  Trophy,
  UsersRound,
} from 'lucide-react';
import { useSession } from '@/components/Providers';
import { MenuItem, MenuSeparator } from '@/components/ui/menu';
import { GroupCallInviteDialog } from '@/components/groupcall/GroupCallInviteDialog';
import { AddToListSheet } from '@/components/lists/AddToListSheet';
import { useWishToggle } from '@/components/wishlist/WishButton';
import { useOfficeHoursAvailable } from '@/components/calendar/OfficeHoursProfileButton';
import { useClipboard } from '@/hooks/useClipboard';
import { callSupported } from '@/lib/call/peer';
import { isBusy } from '@/lib/call/state';
import { startCall, useCallStore } from '@/lib/call/store';
import { groupCallSupported } from '@/lib/groupcall/support';
import { holderBusy } from '@/lib/call/held';
import { isGroupCallBusy } from '@/lib/groupcall/state';
import { startGroupCall, useGroupCallStore } from '@/lib/groupcall/store';
import { toast } from '@/lib/toast';
import { ProfileMenu } from './ProfileMenu';
import type { ProfileData, ProfileViewerPatch } from './profile-types';

const ProfileCardDialog = lazy(() => import('./plus/ProfileCardDialog'));

export function ProfileMoreMenu({
  profile,
  name,
  shareUrl,
  signedIn,
  onTip,
  onGift,
  onChange,
}: {
  profile: ProfileData;
  name: string;
  shareUrl: string;
  signedIn: boolean;
  onTip: () => void;
  onGift: () => void;
  onChange?: ((patch: ProfileViewerPatch) => void) | undefined;
}) {
  const { t } = useTranslation('feed');
  const { t: tCall } = useTranslation('c-groupcall');
  const { t: tCompare } = useTranslation('achievement-compare');
  const { t: tPlus } = useTranslation('f-profile-plus');
  const { t: tLists } = useTranslation('c-lists');
  const { t: tCal } = useTranslation('f-calendar');
  const { t: tUi } = useTranslation('c-ui');
  const { t: tPreview } = useTranslation('profile-preview');
  const navigate = useNavigate();
  const { data: session } = useSession();
  const viewer = session?.user?.id ?? null;
  const callBusy = isBusy({ phase: useCallStore((s) => s.phase) } as never) || holderBusy();
  const groupBusy = useGroupCallStore((state) => isGroupCallBusy(state)) || holderBusy();
  const officeHours = useOfficeHoursAvailable(profile.id);
  const wish = useWishToggle('creator_builds', profile.id);
  const { copy } = useClipboard();
  const [groupOpen, setGroupOpen] = useState(false);
  const [listOpen, setListOpen] = useState(false);
  const [cardOpen, setCardOpen] = useState(false);

  const own = !!profile.isOwnProfile;
  const other = signedIn && !own && !!viewer && viewer !== profile.id;
  const client = typeof window !== 'undefined';
  const canCall = other && client && callSupported();
  const canGroupCall = other && client && groupCallSupported();
  const person = {
    id: profile.id,
    name: profile.name ?? null,
    handle: profile.handle ?? null,
    image: profile.image ?? null,
  };

  const copyLink = async () => {
    if (await copy(shareUrl)) toast.success(tUi('copied', { defaultValue: 'Copied' }));
  };

  const rows = (close: () => void) => {
    const run = (fn: () => void) => () => {
      close();
      fn();
    };
    const copyRow = (
      <MenuItem icon={Link2} onSelect={run(() => void copyLink())}>
        {t('copy-profile-link-short', { defaultValue: 'Copy link' })}
      </MenuItem>
    );
    if (own) {
      return (
        <>
          <MenuItem icon={ChartColumn} onSelect={run(() => void navigate({ to: '/analytics' }))}>
            {t('creator-analytics', { defaultValue: 'Creator analytics' })}
          </MenuItem>
          <MenuItem icon={Palette} onSelect={run(() => void navigate({ to: '/settings/profile' }))}>
            {t('profile-cosmetics-title', { defaultValue: 'Profile customization' })}
          </MenuItem>
          <MenuItem icon={Eye} onSelect={run(() => void navigate({ to: '/settings/preview' }))}>
            {tPreview('preview-profile', { defaultValue: 'Preview as others see it' })}
          </MenuItem>
          <MenuSeparator />
          <MenuItem icon={QrCode} onSelect={run(() => setCardOpen(true))}>
            {tPlus('share-card', { defaultValue: 'Share card' })}
          </MenuItem>
          {copyRow}
        </>
      );
    }
    if (!other) return copyRow;
    return (
      <>
        {canCall ? (
          <MenuItem
            icon={Phone}
            disabled={callBusy}
            onSelect={run(() => void startCall({ ...person, name: person.name ?? '' }))}
          >
            {t('call-start', { defaultValue: 'Call' })}
          </MenuItem>
        ) : null}
        {canGroupCall ? (
          <MenuItem icon={UsersRound} disabled={groupBusy} onSelect={run(() => setGroupOpen(true))}>
            {tCall('start', { defaultValue: 'Start a group call' })}
          </MenuItem>
        ) : null}
        {officeHours ? (
          <MenuItem
            icon={CalendarClock}
            onSelect={run(() => void navigate({ to: '/office-hours/$userId', params: { userId: profile.id } }))}
          >
            {tCal('book-office-hours', { defaultValue: 'Book office hours' })}
          </MenuItem>
        ) : null}
        <MenuItem
          icon={Trophy}
          onSelect={run(
            () => void navigate({ to: '/progress/compare', search: { with: profile.handle || profile.id } }),
          )}
        >
          {tCompare('profile-link', { defaultValue: 'Compare achievements' })}
        </MenuItem>
        <MenuSeparator />
        <MenuItem icon={Coins} onSelect={run(onTip)}>
          {t('send-a-tip', { defaultValue: 'Send a tip' })}
        </MenuItem>
        <MenuItem icon={Gift} onSelect={run(onGift)}>
          {t('gift-a-membership', { defaultValue: 'Gift a membership' })}
        </MenuItem>
        <MenuItem
          icon={Heart}
          iconClassName={wish.wished ? 'fill-current text-site-text' : undefined}
          disabled={wish.busy}
          aria-pressed={wish.wished}
          onSelect={run(() => void wish.toggle())}
        >
          {t('notify-builds', { defaultValue: 'Notify me about builds' })}
        </MenuItem>
        <MenuItem icon={ListPlus} onSelect={run(() => setListOpen(true))}>
          {tLists('add-to-list', { defaultValue: 'Add to list' })}
        </MenuItem>
        {copyRow}
      </>
    );
  };

  return (
    <>
      <ProfileMenu profile={profile} name={name} signedIn={signedIn} onChange={onChange} extraRows={rows} />
      {canGroupCall ? (
        <GroupCallInviteDialog
          open={groupOpen}
          onOpenChange={setGroupOpen}
          seed={[person]}
          onConfirm={(inviteeIds) => {
            setGroupOpen(false);
            void startGroupCall({ origin: 'adhoc', inviteeIds });
          }}
        />
      ) : null}
      {other ? <AddToListSheet targetUserId={profile.id} open={listOpen} onOpenChange={setListOpen} /> : null}
      {own && cardOpen ? (
        <Suspense fallback={null}>
          <ProfileCardDialog open={cardOpen} onOpenChange={setCardOpen} handleOrId={profile.handle || profile.id} />
        </Suspense>
      ) : null}
    </>
  );
}
