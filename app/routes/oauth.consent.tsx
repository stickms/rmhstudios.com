/**
 * /oauth/consent: a game or another app asks to sign somebody in with their RMH Studios account. Says who asks and what
 * they get, and sends the answer to the provider, which knows where to go on. Full-screen like /login, after which it
 * comes.
 */
import { useState } from 'react';
import { createFileRoute, Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Check } from 'lucide-react';
import { useSession } from '@/components/Providers';
import { Button } from '@/components/ui/button';
import { OrbitStand } from '@/components/shell/OrbitStand';
import { oauthApp } from '@/lib/auth/oauth-clients';
import { unpackOAuthQuery } from '@/lib/auth/oauth-query';
import { noindexHead } from '@/lib/seo';

export const Route = createFileRoute('/oauth/consent')({
  validateSearch: (search: Record<string, unknown>): { q?: string } => ({
    q: typeof search.q === 'string' ? search.q : undefined,
  }),
  head: () =>
    noindexHead(
      'Sign in with RMH Studios',
      'A game or app asks to sign you in with your RMH Studios account. See what it gets, then allow it or not.',
    ),
  component: ConsentPage,
});

function ConsentPage() {
  const { t } = useTranslation('pages');
  const { q } = Route.useSearch();
  const { data: session } = useSession();
  const [pending, setPending] = useState<'yes' | 'no' | null>(null);
  const [done, setDone] = useState(false);
  const [failed, setFailed] = useState(false);

  const query = unpackOAuthQuery(q);
  const params = new URLSearchParams(query ?? '');
  const app = oauthApp(params.get('client_id') ?? '');
  const scopes = new Set((params.get('scope') ?? '').split(' '));

  const answer = async (accept: boolean) => {
    setPending(accept ? 'yes' : 'no');
    setFailed(false);
    try {
      const res = await fetch('/api/auth/oauth2/consent', {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({ accept, oauth_query: query }),
      });
      const next: unknown = res.ok ? ((await res.json()) as { url?: unknown }).url : null;
      if (typeof next !== 'string') throw new Error('no address to go on to');
      setDone(true);
      window.location.assign(next);
    } catch {
      setFailed(true);
      setPending(null);
    }
  };

  const gets = [
    t('oauth-gets-profile', { defaultValue: 'Your name, handle and picture' }),
    ...(scopes.has('worlds')
      ? [t('oauth-gets-worlds', { defaultValue: 'Your worlds: make them, join them and host them' })]
      : []),
  ];

  return (
    <OrbitStand className="flex min-h-dvh flex-col items-center justify-center px-5 py-8">
      <div className="w-full max-w-sm space-y-6">
        {app && query ? (
          <>
            <div className="space-y-2 text-center">
              <h1 className="t-title">
                {t('oauth-title', { defaultValue: 'Sign in to {{app}}', app: app.name })}
              </h1>
              {session?.user ? (
                <p className="text-sm text-site-text-muted">
                  {t('oauth-as', { defaultValue: 'as {{name}}', name: session.user.name })}
                </p>
              ) : null}
            </div>
            <div className="space-y-2">
              <h2 className="text-sm font-semibold">{t('oauth-gets', { defaultValue: 'It gets' })}</h2>
              <ul className="space-y-2 text-sm">
                {gets.map((line) => (
                  <li key={line} className="flex items-start gap-2">
                    <Check className="mt-0.5 size-4 shrink-0" aria-hidden />
                    <span>{line}</span>
                  </li>
                ))}
              </ul>
              <p className="text-sm text-site-text-muted">
                {t('oauth-gets-not', {
                  defaultValue: 'It does not get your email address or password. You can end this in Settings, Security.',
                })}
              </p>
            </div>
            {failed ? (
              <p role="alert" className="text-sm text-site-danger">
                {t('oauth-failed', {
                  defaultValue: 'That did not work. Go back to the app and start signing in again.',
                })}
              </p>
            ) : null}
            {done ? (
              <p role="status" className="text-center text-sm text-site-text-muted">
                {t('oauth-done', { defaultValue: 'You can go back to {{app}} now.', app: app.name })}
              </p>
            ) : (
              <div className="grid grid-cols-2 gap-3">
                <Button size="lg" disabled={pending !== null} onClick={() => void answer(false)}>
                  {t('oauth-deny', { defaultValue: 'Not now' })}
                </Button>
                <Button size="lg" variant="primary" disabled={pending !== null} onClick={() => void answer(true)}>
                  {t('oauth-allow', { defaultValue: 'Allow' })}
                </Button>
              </div>
            )}
          </>
        ) : (
          <div className="space-y-3 text-center">
            <h1 className="t-title">{t('oauth-broken-title', { defaultValue: 'Nobody is asking' })}</h1>
            <p className="text-sm text-site-text-muted">
              {t('oauth-broken', {
                defaultValue: 'This page opens from a game or app when you sign in there. Start again from the app.',
              })}
            </p>
            <Button asChild variant="primary" size="lg" className="w-full">
              <Link to="/">{t('oauth-home', { defaultValue: 'Go to RMH Studios' })}</Link>
            </Button>
          </div>
        )}
      </div>
    </OrbitStand>
  );
}
