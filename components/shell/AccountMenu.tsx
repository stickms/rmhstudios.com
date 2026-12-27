import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type RefObject } from 'react';
import { useNavigate } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { LogOut, Settings, User, Wallet } from 'lucide-react';
import { AnchoredMenu } from '@/components/ui/anchored-menu';
import { useDeviceSignOut } from '@/components/settings/useDeviceSignOut';
import { growCloseMs, growPanel } from '@/components/ui/grow-panel';
import { MenuItem, MenuSeparator } from '@/components/ui/menu';
import { UserAvatar } from '@/components/ui/UserAvatar';
import { useRiskSurfacesHidden } from '@/hooks/useRiskSurfacesHidden';
import './account-menu.css';

const useIsoLayoutEffect = typeof window !== 'undefined' ? useLayoutEffect : useEffect;

/** The menu's width (account-menu.css), and the room it keeps from the window's edges. */
const WIDTH = 248;
const EDGE = 12;
/** How far the panel's corner opens out past the avatar, px. */
const PAD = 8;

interface AccountMenuProps {
  open: boolean;
  onClose: () => void;
  anchorRef: RefObject<HTMLElement | null>;
  profileHref: string;
  /** Who it is: their picture stays in the circle the menu grows from, their name comes out beside it. */
  name: string;
  handle?: string | null;
  image?: string | null;
  /** The picture's size in the trigger, px. */
  size: number;
}

/**
 * The account's menu: Profile, Wallet, Settings and Sign out under the member's name. It grows out of the avatar's
 * circle and goes back into it as one shape (components/ui/grow-panel.ts): the panel stands over the trigger with the
 * same picture in the same ring and place, so the circle itself opens. It grows toward whichever side has the room: inward from
 * the margin and the phone's bar, outward from the stem.
 */
export function AccountMenu({ open, onClose, anchorRef, profileHref, name, handle, image, size }: AccountMenuProps) {
  const { t } = useTranslation('feed');
  const navigate = useNavigate();
  const signingOut = useRef(false);
  const deviceSignOut = useDeviceSignOut();
  const runDeviceSignOut = deviceSignOut.run;
  // The wallet entry opens the coin hub; a self-excluded member's goes to the wallet page instead (W8).
  const walletHref = useRiskSurfacesHidden() ? '/wallet' : '/predictions';

  const signOut = useCallback(async () => {
    if (signingOut.current) return;
    signingOut.current = true;
    // Loaded on the click: the auth client (and its passkey and Stripe plugins) stays off every page that only reads
    // who is signed in (third-pass audit RT1).
    try {
      const { authClient } = await import('@/lib/auth-client');
      // Clears this device first when the member asked for that (sprint 07, feature 03).
      await runDeviceSignOut(() =>
        authClient.signOut({
          fetchOptions: {
            onSuccess: () => {
              onClose();
              void navigate({
                to: '/',
              });
              window.location.reload();
            },
          },
        }),
      );
    } finally {
      // Also when the chunk could not be fetched: the next click tries again.
      signingOut.current = false;
    }
  }, [navigate, onClose, runDeviceSignOut]);

  const [panel, setPanel] = useState<HTMLDivElement | null>(null);
  const [corner, setCorner] = useState<'left' | 'right'>('right');
  const over = useMemo(() => ({ closeMs: growCloseMs(), panelRef: setPanel, pad: PAD }), []);
  const grown = useRef<ReturnType<typeof growPanel> | null>(null);

  useIsoLayoutEffect(() => {
    const at = anchorRef.current?.getBoundingClientRect();
    if (open && at?.width) setCorner(at.right - WIDTH >= EDGE ? 'right' : 'left');
  }, [open, anchorRef]);

  useIsoLayoutEffect(() => {
    grown.current?.stop();
    grown.current = null;
  }, [panel, corner]);

  // Before the first frame, so the panel is never seen whole and then small.
  useIsoLayoutEffect(() => {
    if (!panel) return;
    const d = anchorRef.current?.offsetWidth || 44;
    const style = getComputedStyle(panel);
    const radius = Number.parseFloat(style.borderRadius) || 20;
    const pad = Number.parseFloat(style.getPropertyValue('--over-pad')) || 0;
    grown.current ??= growPanel(panel, { d, radius, corner, pad });
    if (open) grown.current.open();
    else grown.current.close();
  }, [open, panel, corner, anchorRef]);

  return (
    <>
      {deviceSignOut.dialog}
      <AnchoredMenu
        open={open}
        onClose={onClose}
        anchorRef={anchorRef}
        label={t('shell-account-menu-label', {
          defaultValue: 'Account',
        })}
        side="bottom"
        align={corner === 'right' ? 'end' : 'start'}
        over={over}
        className="account-menu"
      >
        <span data-grow="shape" className="account-menu__shape" aria-hidden />
        <div data-grow="body" className="account-menu__body">
          <div className="account-menu__head">
            {/* The trigger's own picture, over it: a press on it closes the menu, as a press on the trigger does. Not a
                stop for the keyboard or a reader, who have Escape and the trigger's own state. */}
            <span className="account-menu__face lq-pearl" onPointerDown={onClose} aria-hidden>
              <UserAvatar src={image ?? undefined} alt="" size={size} fallbackName={name} />
            </span>
            <span data-grow="row" className="account-menu__who">
              <bdi>{name}</bdi>
              {handle && <bdi>@{handle}</bdi>}
            </span>
          </div>
          <div data-grow="row">
            <MenuSeparator />
            <MenuItem icon={User} href={profileHref} onClick={onClose}>
              {t('profile', {
                defaultValue: 'Profile',
              })}
            </MenuItem>
          </div>
          <div data-grow="row">
            <MenuItem icon={Wallet} href={walletHref} onClick={onClose}>
              {t('nav-wallet', {
                defaultValue: 'Wallet',
              })}
            </MenuItem>
          </div>
          <div data-grow="row">
            <MenuItem icon={Settings} href="/settings" onClick={onClose}>
              {t('settings', {
                defaultValue: 'Settings',
              })}
            </MenuItem>
          </div>
          <div data-grow="row">
            <MenuSeparator />
            <MenuItem icon={LogOut} onClick={signOut}>
              {t('sign-out', {
                defaultValue: 'Sign out',
              })}
            </MenuItem>
          </div>
        </div>
      </AnchoredMenu>
    </>
  );
}
