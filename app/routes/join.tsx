/** /join: the code of somebody's world, typed by hand. */
import { useState } from 'react';
import { createFileRoute, useNavigate } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { OrbitStand } from '@/components/shell/OrbitStand';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { noindexHead } from '@/lib/seo';
import { readJoinCode, showJoinCode } from '@/lib/worlds/rules';

export const Route = createFileRoute('/join')({
  head: () =>
    noindexHead(
      'Join a world',
      'Type the join code a friend gave you to get into their world, and add it to your own.',
    ),
  component: JoinByCodePage,
});

function JoinByCodePage() {
  const { t } = useTranslation('pages');
  const navigate = useNavigate();
  const [typed, setTyped] = useState('');
  const [wrong, setWrong] = useState(false);

  const submit = (event: React.FormEvent) => {
    event.preventDefault();
    const code = readJoinCode(typed);
    if (!code) return setWrong(true);
    void navigate({ to: '/join/$code', params: { code: showJoinCode(code) } });
  };

  return (
    <OrbitStand className="flex min-h-dvh flex-col items-center justify-center px-5 py-8">
      <form onSubmit={submit} noValidate className="w-full max-w-sm space-y-4">
        <h1 className="t-title text-center">{t('world-join-title', { defaultValue: 'Join a world' })}</h1>
        <div className="space-y-2">
          <Label htmlFor="join-code">{t('world-join-code', { defaultValue: 'Join code' })}</Label>
          <Input
            id="join-code"
            value={typed}
            onChange={(e) => {
              setTyped(e.target.value);
              setWrong(false);
            }}
            placeholder="ABCD-EFGH"
            dir="ltr"
            autoComplete="off"
            autoCapitalize="characters"
            spellCheck={false}
            autoFocus
            aria-invalid={wrong ? true : undefined}
            aria-describedby={wrong ? 'join-code-error' : undefined}
            className="h-12 text-center font-mono text-lg tracking-widest sm:text-lg"
          />
        </div>
        {wrong ? (
          <p id="join-code-error" role="alert" className="text-center text-sm text-site-danger">
            {t('world-join-code-wrong', {
              defaultValue: 'A code has eight letters and digits, like ABCD-EFGH.',
            })}
          </p>
        ) : null}
        <Button type="submit" variant="primary" size="lg" className="w-full">
          {t('world-join-go', { defaultValue: 'Find the world' })}
        </Button>
      </form>
    </OrbitStand>
  );
}
