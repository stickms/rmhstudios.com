import { Link } from '@tanstack/react-router';
import { HelpCircle, LogIn, LogOut, Search, Settings } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { useResolvedUser, useSession } from '@/components/Providers';
import { openCommandPalette } from '@/components/site/command-palette-bus';
import { UserAvatar } from '@/components/ui/UserAvatar';
import { useDeviceSignOut } from '@/components/settings/useDeviceSignOut';
import { viewerPathFor } from './sections';

/**
 * The account's row at the foot of the open globe (docs/design/navigation.md): the profile, or Sign in; Search; Settings;
 * Sign out, or a visitor's Help: two on either side of the way back. It comes after the places in the tab order; Escape closes from it as from
 * anywhere, and lib/planet takes `inert` off it while the globe is open. Every item closes the globe, and then does its
 * own thing.
 */
export function GlobeBar() {
  const { t } = useTranslation('feed');
  const { data: session, isPending: sessionUnknown } = useSession();
  const { resolved } = useResolvedUser();
  const user = session?.user as
    | {
        id: string;
        handle?: string | null;
        name?: string | null;
        image?: string | null;
      }
    | undefined;
  const viewerPath = viewerPathFor(user);

  const deviceSignOut = useDeviceSignOut();

  const signOut = () => {
    // Loaded on the press: the auth client stays off every page that only reads who is signed in (audit RT1).
    // Clears this device first when the member asked for that (sprint 07, feature 03).
    void import('@/lib/auth-client').then(({ authClient }) =>
      deviceSignOut.run(() =>
        authClient.signOut({
          fetchOptions: {
            onSuccess: () => window.location.assign('/'),
          },
        }),
      ),
    );
  };

  const name =
    resolved?.name ||
    user?.name ||
    t('shell-you-fallback', {
      defaultValue: 'You',
    });
  const item = {
    className: 'globe-nav__bar-item',
    'data-globe-stop': '',
  } as const;

  return (
    <>
      {deviceSignOut.dialog}
      <div
        className="globe-nav__bar"
        role="group"
        aria-label={t('shell-account-menu-label', {
          defaultValue: 'Account',
        })}
        inert
      >
        {user && viewerPath ? (
          <Link
            to={viewerPath}
            {...item}
            aria-label={t('shell-your-profile', {
              defaultValue: 'Your profile, {{name}}',
              name,
            })}
            title={t('profile', {
              defaultValue: 'Profile',
            })}
          >
            <UserAvatar src={resolved?.image || user.image} alt="" size={22} fallbackName={name} />
            <span className="globe-nav__bar-label">
              {t('profile', {
                defaultValue: 'Profile',
              })}
            </span>
          </Link>
        ) : sessionUnknown ? null : (
          <Link
            to="/login"
            search={{
              callbackURL: undefined,
            }}
            {...item}
            title={t('shell-sign-in', {
              defaultValue: 'Sign in',
            })}
          >
            <LogIn aria-hidden />
            <span className="globe-nav__bar-label">
              {t('shell-sign-in', {
                defaultValue: 'Sign in',
              })}
            </span>
          </Link>
        )}
        {/* The command palette, or with no script the page that searches. */}
        <Link
          to="/explore"
          search={{ q: '', tab: 'top' }}
          {...item}
          data-palette=""
          title={t('search', {
            defaultValue: 'Search',
          })}
          onClick={(event) => {
            if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
            event.preventDefault();
            openCommandPalette();
          }}
        >
          <Search aria-hidden />
          <span className="globe-nav__bar-label">
            {t('search', {
              defaultValue: 'Search',
            })}
          </span>
        </Link>
        <Link
          to="/settings"
          {...item}
          title={t('settings', {
            defaultValue: 'Settings',
          })}
        >
          <Settings aria-hidden />
          <span className="globe-nav__bar-label">
            {t('settings', {
              defaultValue: 'Settings',
            })}
          </span>
        </Link>
        {user ? (
          <button
            type="button"
            {...item}
            title={t('sign-out', {
              defaultValue: 'Sign out',
            })}
            onClick={signOut}
          >
            <LogOut aria-hidden />
            <span className="globe-nav__bar-label">
              {t('sign-out', {
                defaultValue: 'Sign out',
              })}
            </span>
          </button>
        ) : sessionUnknown ? null : (
          <Link to="/help" {...item} title={t('shell-foot-help', { defaultValue: 'Help and feedback' })}>
            <HelpCircle aria-hidden />
            <span className="globe-nav__bar-label">{t('shell-foot-help', { defaultValue: 'Help and feedback' })}</span>
          </Link>
        )}
      </div>
    </>
  );
}
