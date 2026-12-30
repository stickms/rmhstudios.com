import { useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Check, Download, Lock, Users } from 'lucide-react';
import { useSession } from '@/components/Providers';
import { OrbitStand } from '@/components/shell/OrbitStand';
import { Button } from '@/components/ui/button';
import { CopyButton } from '@/components/ui/copy-button';
import { Input } from '@/components/ui/input';
import { api, errorField } from '@/lib/contract/client';
import { HttpError } from '@/lib/http';
import { readJoinCode, showJoinCode } from '@/lib/worlds/rules';
import { enterWorldApi, type World } from '@/lib/worlds/worlds.contract';

const GAME = 'Industrial Messiah';
const GET_GAME = 'https://github.com/rmhstudios/industrial-messiah/releases/latest';

interface Props {
  code: string;
  preview: { world: World | null; why?: 'not_found' | 'too_many' };
}

export function WorldInvitePage({ code: typed, preview }: Props) {
  const { t } = useTranslation('pages');
  const { world } = preview;

  return (
    <OrbitStand className="flex min-h-dvh flex-col items-center justify-center px-5 py-8">
      <div className="w-full max-w-sm space-y-6">
        {world ? (
          <Invite world={world} code={showJoinCode(readJoinCode(typed) ?? typed)} />
        ) : (
          <div className="space-y-3 text-center">
            <h1 className="t-title">
              {preview.why === 'too_many'
                ? t('world-invite-busy-title', { defaultValue: 'Too many tries' })
                : t('world-invite-gone-title', { defaultValue: 'No world has this code' })}
            </h1>
            <p className="text-sm text-site-text-muted">
              {preview.why === 'too_many'
                ? t('world-invite-busy', { defaultValue: 'Wait a minute, then open the invite again.' })
                : t('world-invite-gone', {
                    defaultValue: 'Its owner may have made a new code or deleted the world. Ask them for a new invite.',
                  })}
            </p>
            <Button asChild variant="primary" size="lg" className="w-full">
              <Link to="/join">{t('world-invite-other', { defaultValue: 'Type another code' })}</Link>
            </Button>
          </div>
        )}
      </div>
    </OrbitStand>
  );
}

function Invite({ world, code }: { world: World; code: string }) {
  const { t } = useTranslation('pages');
  const { data: session, isPending } = useSession();
  const [password, setPassword] = useState('');
  const [error, setError] = useState<string | null>(null);
  const [pending, setPending] = useState(false);
  const [inside, setInside] = useState(world.mine || world.member);

  const enter = async (event: React.FormEvent) => {
    event.preventDefault();
    setPending(true);
    setError(null);
    try {
      await api(enterWorldApi, { body: { code, ...(password ? { password } : {}) } });
      setInside(true);
    } catch (cause) {
      const why = cause instanceof HttpError && cause.status === 429 ? 'too_many' : errorField<string>(cause, 'code');
      setError(
        why === 'password_needed'
          ? t('world-invite-need-password', { defaultValue: 'This world has a password. Ask its owner for it.' })
          : why === 'wrong_password'
            ? t('world-invite-wrong-password', { defaultValue: 'That is not the password.' })
            : why === 'banned'
              ? t('world-invite-banned', { defaultValue: 'The owner has shut you out of this world.' })
              : why === 'too_many'
                ? t('world-invite-too-many', { defaultValue: 'Too many tries. Wait a few minutes.' })
                : t('generic-error', { defaultValue: 'Something went wrong. Please try again.' }),
      );
    } finally {
      setPending(false);
    }
  };

  return (
    <>
      <div className="space-y-2 text-center">
        <h1 className="t-title break-words">{world.name}</h1>
        <p className="text-sm text-site-text-muted">
          {t('world-invite-owner', {
            defaultValue: "{{owner}}'s world in {{game}}",
            owner: world.owner.name,
            game: GAME,
          })}
        </p>
        <p className="inline-flex items-center gap-1.5 text-sm">
          <Users className="size-4" aria-hidden />
          {world.running
            ? t('world-invite-playing', {
                defaultValue: '{{players}} of {{places}} playing',
                players: world.players,
                places: world.maxPlayers,
              })
            : t('world-invite-empty', { defaultValue: 'Nobody is playing right now' })}
        </p>
      </div>

      {inside ? (
        <p role="status" className="flex items-start gap-2 text-sm">
          <Check className="mt-0.5 size-4 shrink-0" aria-hidden />
          {t('world-invite-inside', {
            defaultValue: 'It is among your worlds. Open {{game}}, choose Online and join it there.',
            game: GAME,
          })}
        </p>
      ) : session?.user ? (
        <form onSubmit={(e) => void enter(e)} noValidate className="space-y-3">
          {world.locked ? (
            <div className="relative">
              <Lock
                className="pointer-events-none absolute start-3.5 top-1/2 z-10 size-4 -translate-y-1/2 text-site-text-muted"
                aria-hidden
              />
              <Input
                type="password"
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                placeholder={t('world-invite-password', { defaultValue: 'Password of this world' })}
                aria-label={t('world-invite-password', { defaultValue: 'Password of this world' })}
                autoComplete="off"
                maxLength={64}
                aria-invalid={error ? true : undefined}
                aria-describedby={error ? 'invite-error' : undefined}
                className="h-12 ps-11 pe-4"
              />
            </div>
          ) : null}
          {error ? (
            <p id="invite-error" role="alert" className="text-center text-sm text-site-danger">
              {error}
            </p>
          ) : null}
          <Button type="submit" variant="primary" size="lg" loading={pending} className="w-full">
            {t('world-invite-add', { defaultValue: 'Add to my worlds' })}
          </Button>
        </form>
      ) : (
        <Button asChild variant="primary" size="lg" className="w-full" disabled={isPending}>
          <Link to="/login" search={{ callbackURL: `/join/${code}` }}>
            {t('world-invite-sign-in', { defaultValue: 'Sign in to join' })}
          </Link>
        </Button>
      )}

      <div className="space-y-2 border-t border-site-border pt-4 text-center">
        <p className="text-sm text-site-text-muted">
          {t('world-invite-code', { defaultValue: 'Or type this code in the game' })}
        </p>
        <p className="flex items-center justify-center gap-1">
          <span dir="ltr" className="font-mono text-xl font-semibold tracking-widest select-all">
            {code}
          </span>
          <CopyButton
            value={code}
            size="icon"
            label={t('world-invite-copy', { defaultValue: 'Copy the code' })}
          />
        </p>
        <p className="text-sm">
          <a
            href={GET_GAME}
            className="inline-flex min-h-11 items-center gap-1.5 text-site-text-muted underline underline-offset-4 hover:text-site-text"
          >
            <Download className="size-4" aria-hidden />
            {t('world-invite-get', { defaultValue: 'Get {{game}}', game: GAME })}
          </a>
        </p>
      </div>
    </>
  );
}
