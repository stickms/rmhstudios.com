/* eslint-disable local/no-adhoc-spinner -- in-button busy icon: <Spinner> renders role="status" and would join the button accessible name */
import { useRefusalText } from '@/components/errors/useRefusalText';
import { createFileRoute, useNavigate } from '@tanstack/react-router';
import { noindexHead } from '@/lib/seo';
import { Link } from '@tanstack/react-router';
import { useState, useEffect } from 'react';
import { m as motion } from 'framer-motion';
import { Terminal, Check, X, Loader2, Shield } from 'lucide-react';
import { useSession } from '@/components/Providers';
import { isPlaceholderEmail } from '@/lib/auth/providers';
import { Notice } from '@/components/ui/rules';
import { Button } from '@/components/ui/button';
import { Spinner } from '@/components/ui/spinner';
import { useTranslation } from 'react-i18next';
import { api } from '@/lib/contract/client';
import { initiateRmhCodeAuthApi } from '@/lib/rmhcode/tokens.contract';
import { cliCallbackProblem, parseCliCallback } from '@/lib/rmhcode/callback';
import { ArrivalSuspense } from '@/components/ui/arrive';

function AuthContent() {
  const { t } = useTranslation("r-rmhcode");
  const refusalText = useRefusalText();
  const navigate = useNavigate();
  const { callback, session: sessionId } = Route.useSearch();
  const { data: session, isPending } = useSession();

  const [authorizing, setAuthorizing] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [success, setSuccess] = useState(false);

  const callbackOk = parseCliCallback(callback) !== null;

  // The callback is attacker-controllable (it is a query parameter) and ends up in
  // `window.location.href`, so every use goes through parseCliCallback: loopback
  // `http:` with an explicit port only. A `javascript://localhost/...` URL has
  // hostname `localhost` too, so a hostname check alone would run it here.
  useEffect(() => {
    const problem = callback ? cliCallbackProblem(callback) : null;
    if (problem === 'not-loopback') {
      setError(t("invalid-callback-url", { defaultValue: "Invalid callback URL. Only localhost is allowed." }));
    } else if (problem === 'unparseable') {
      setError(t("invalid-callback-url-format", { defaultValue: "Invalid callback URL format." }));
    }
  }, [callback]);

  async function handleAuthorize() {
    if (!callback || !sessionId) { setError(t("missing-params", { defaultValue: "Missing callback or session parameters." })); return; }
    // Re-checked here, before a token is minted, not only in the effect above.
    const callbackUrl = parseCliCallback(callback);
    if (!callbackUrl) { setError(t("invalid-callback-url", { defaultValue: "Invalid callback URL. Only localhost is allowed." })); return; }
    setAuthorizing(true); setError(null);
    try {
      let result;
      try {
        result = await api(initiateRmhCodeAuthApi, { body: { sessionId, callback } });
      } catch (err) {
        throw new Error(refusalText.maybe(err) || t("failed-to-generate-token", { defaultValue: "Failed to generate token" }), { cause: err });
      }
      const { token, user } = result;
      callbackUrl.searchParams.set('token', token);
      callbackUrl.searchParams.set('session', sessionId);
      callbackUrl.searchParams.set('user', JSON.stringify({ id: user.id, name: user.name, username: user.username }));
      setSuccess(true);
      setTimeout(() => { window.location.href = callbackUrl.toString(); }, 1000);
    } catch (e) { setError(e instanceof Error ? e.message : t("authorization-failed", { defaultValue: "Authorization failed" })); setAuthorizing(false); }
  }

  function handleDeny() {
    // Only redirect back to a validated localhost callback (same allowlist as
    // authorize). Otherwise an attacker-supplied callback host would turn Deny
    // into an open redirect, so fall back to the in-app page.
    const callbackUrl = sessionId ? parseCliCallback(callback) : null;
    if (callbackUrl) {
      callbackUrl.searchParams.set('error', 'access_denied');
      callbackUrl.searchParams.set('session', sessionId);
      window.location.href = callbackUrl.toString();
    } else {
      navigate({ to: '/rmhcode' });
    }
  }

  if (isPending) return <AuthPending />;

  if (!session) {
    const loginUrl = `/login?redirect=${encodeURIComponent(`/rmhcode/auth?callback=${encodeURIComponent(callback || '')}&session=${sessionId || ''}`)}`;
    return (
      <div className="app-ground bg-site-bg flex items-center justify-center p-4">
        <motion.div initial={{ opacity: 0, y: 20 }} animate={{ opacity: 1, y: 0 }} className="max-w-md w-full">
          <div className="text-center">
            <div className="flex justify-center mb-4"><div className="p-4 rounded-site bg-site-bg-subtle border border-site-border"><Terminal className="w-8 h-8 text-site-accent" /></div></div>
            <h1 className="text-xl font-semibold text-site-text mb-2">{t("sign-in-to-authorize-v2", { defaultValue: "Sign in to authorize RMH Code" })}</h1>
            <p className="text-sm text-site-text-muted mb-6">{t("sign-in-description", { defaultValue: "You need to sign in to your RMH account to authorize the CLI." })}</p>
            <Link to={loginUrl}><Button variant="default" className="w-full">{t("sign-in-to-continue", { defaultValue: "Sign In to Continue" })}</Button></Link>
          </div>
        </motion.div>
      </div>
    );
  }

  if (!callback || !sessionId) {
    return (
      <div className="app-ground bg-site-bg flex items-center justify-center p-4">
        <motion.div initial={{ opacity: 0, y: 20 }} animate={{ opacity: 1, y: 0 }} className="max-w-md w-full">
          <div className="text-center">
            <X className="w-12 h-12 text-site-danger mx-auto mb-4" />
            <h1 className="text-xl font-semibold text-site-text mb-2">{t("invalid-auth-request", { defaultValue: "Invalid Authorization Request" })}</h1>
            <p className="text-sm text-site-text-muted mb-6">{t("invalid-auth-request-description-v2", { defaultValue: "This page should be opened from the RMH Code CLI. Missing required parameters." })}</p>
            <Link to="/rmhcode"><Button variant="default">{t("go-to-rmhcode-v2", { defaultValue: "Go to RMH Code" })}</Button></Link>
          </div>
        </motion.div>
      </div>
    );
  }

  if (success) {
    return (
      <div className="app-ground bg-site-bg flex items-center justify-center p-4">
        <motion.div initial={{ opacity: 0, scale: 0.95 }} animate={{ opacity: 1, scale: 1 }} className="max-w-md w-full">
          <div className="text-center">
            <div className="flex justify-center mb-4"><Check className="w-8 h-8 text-site-success" /></div>
            <h1 className="text-xl font-semibold text-site-text mb-2">{t("authorization-successful", { defaultValue: "Authorization Successful!" })}</h1>
            <p className="text-sm text-site-text-muted">{t("redirecting-v2", { defaultValue: "Redirecting back to RMH Code CLI..." })}</p>
          </div>
        </motion.div>
      </div>
    );
  }

  return (
    <div className="app-ground bg-site-bg flex items-center justify-center p-4">
      <motion.div initial={{ opacity: 0, y: 20 }} animate={{ opacity: 1, y: 0 }} className="max-w-md w-full">
        <div>
          <div className="flex items-center gap-4 mb-6">
            <div className="p-4 rounded-site bg-site-bg-subtle border border-site-border"><Terminal className="w-8 h-8 text-site-accent" /></div>
            <div><h1 className="text-xl font-semibold text-site-text">{t("authorize-rmhcode-v2", { defaultValue: "Authorize RMH Code" })}</h1><p className="text-sm text-site-text-muted">{t("cli-requesting-access", { defaultValue: "CLI is requesting access to your account" })}</p></div>
          </div>
          <div className="p-4 surface-field rounded-site-sm mb-6">
            <div className="flex items-center gap-3">
              {session.user.image ? <img src={session.user.image} alt={session.user.name || t("user", { defaultValue: "User" })} className="w-10 h-10 rounded-full" /> : <div className="w-10 h-10 rounded-full bg-site-bg-subtle flex items-center justify-center text-site-accent font-bold">{(session.user.name?.[0] || 'U').toUpperCase()}</div>}
              <div><p className="font-medium text-site-text">{session.user.name}</p>{!isPlaceholderEmail(session.user.email) && <p className="text-sm text-site-text-muted">{session.user.email}</p>}</div>
            </div>
          </div>
          <div className="mb-6">
            <h2 className="text-sm font-medium text-site-text mb-3 flex items-center gap-2"><Shield className="w-4 h-4 text-site-accent" />{t("permissions-heading-v2", { defaultValue: "This will allow RMH Code to:" })}</h2>
            <ul className="space-y-2 text-sm text-site-text-muted">
              <li className="flex items-center gap-2"><Check className="w-4 h-4 text-site-success" />{t("perm-account-info", { defaultValue: "Access your account information" })}</li>
              <li className="flex items-center gap-2"><Check className="w-4 h-4 text-site-success" />{t("perm-user-builds", { defaultValue: "Create and manage your User Builds" })}</li>
              <li className="flex items-center gap-2"><Check className="w-4 h-4 text-site-success" />{t("perm-publish", { defaultValue: "Publish projects on your behalf" })}</li>
            </ul>
          </div>
          {error && <Notice tone="danger" className="mb-6">{error}</Notice>}
          <div className="flex gap-3">
            <Button onClick={handleDeny} variant="default" className="flex-1" disabled={authorizing}>{t("deny", { defaultValue: "Deny" })}</Button>
            <Button onClick={handleAuthorize} variant="default" className="flex-1" disabled={authorizing || !!error || !callbackOk}>
              {authorizing ? <Loader2 className="w-4 h-4 animate-spin" /> : t("authorize", { defaultValue: "Authorize" })}
            </Button>
          </div>
          <p className="text-xs text-site-text-muted text-center mt-4">{t("token-expiry-notice", { defaultValue: "Token expires in 30 days. You can revoke access anytime from your account settings." })}</p>
        </div>
      </motion.div>
    </div>
  );
}

/**
 * While the session (or this page's chunk) loads. A spinner, not a card skeleton: what comes next is one of three
 * different cards (sign in, a bad request, or the approval), so no one shape would be true. Its name is translated (the
 * Spinner's own default is a fixed English "Loading").
 */
function AuthPending() {
  const { t } = useTranslation('r-rmhcode');
  return (
    <div className="app-ground bg-site-bg flex items-center justify-center">
      <Spinner size={32} label={t('auth-loading', { defaultValue: 'Checking your sign-in…' })} />
    </div>
  );
}

function RmhCodeAuthPage() {
  return (
    <ArrivalSuspense fallback={<AuthPending />}>
      <AuthContent />
    </ArrivalSuspense>
  );
}

export const Route = createFileRoute('/rmhcode/auth')({
  head: () => noindexHead('RMH Code sign-in'),
  validateSearch: (search: Record<string, unknown>) => ({
    callback: (search.callback as string) || '',
    session: (search.session as string) || '',
  }),
  component: RmhCodeAuthPage,
});
