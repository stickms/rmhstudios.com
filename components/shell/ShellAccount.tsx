import { Suspense, lazy, useRef, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useResolvedUser, useSession } from '@/components/Providers';
import { UserAvatar } from '@/components/ui/UserAvatar';
import { viewerPathFor } from './sections';

/** The account menu is a lazy chunk: nothing in it is needed until it is opened. */
const AccountMenu = lazy(() =>
  import('./AccountMenu').then((m) => ({
    default: m.AccountMenu,
  })),
);

/**
 * The account, as the phone bar and the margin draw it (Meniscus): signed in, the viewer's avatar in a round pearl
 * rim, a button that opens the account menu (profile, wallet, settings, sign out); signed out, a quiet "Sign in" pill.
 * While the session is unknown it keeps its 44px place, hidden, so nothing moves when it lands.
 */
export function ShellAccount({ size = 36 }: { size?: number }) {
  const { t } = useTranslation('feed');
  const { data: session, isPending } = useSession();
  const { resolved } = useResolvedUser();
  const anchor = useRef<HTMLButtonElement | null>(null);
  const [open, setOpen] = useState(false);
  const [mounted, setMounted] = useState(false);

  if (isPending) return <span className="lq-me" data-pending="" aria-hidden />;
  if (!session) {
    return (
      <Link to="/login" search={{ callbackURL: undefined }} className="lq-quiet lq-sm">
        {t('shell-sign-in', { defaultValue: 'Sign in' })}
      </Link>
    );
  }
  const user = session.user as { id: string; handle?: string | null; name?: string | null; image?: string | null };
  const name = resolved?.name || user.name || t('shell-you-fallback', { defaultValue: 'You' });
  const label = t('shell-account-menu-label', { defaultValue: 'Account' });
  return (
    <>
      {/* ui-handrolled-ok: the avatar itself is the control, a 44px round pearl; Button would square and pad it. */}
      <button
        ref={anchor}
        type="button"
        className="lq-me lq-pearl"
        aria-label={label}
        title={label}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => {
          setMounted(true);
          setOpen((v) => !v);
        }}
      >
        <UserAvatar src={resolved?.image || user.image} alt="" size={size} fallbackName={name} />
      </button>
      {mounted && (
        <Suspense fallback={null}>
          <AccountMenu
            open={open}
            onClose={() => setOpen(false)}
            anchorRef={anchor}
            profileHref={viewerPathFor(user) ?? '/login'}
          />
        </Suspense>
      )}
    </>
  );
}
