import { useState } from 'react';
import { Link } from '@tanstack/react-router';
import { Check, Link2, Save } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { FieldError, ToolSwitch } from '@/components/toolbox/ToolFrame';
import { Button } from '@/components/ui/button';
import { CopyButton } from '@/components/ui/copy-button';
import { HttpError } from '@/lib/http';
import { bingoHash } from '@/lib/toolbox/bingo';
import { BingoSection } from './BingoSection';
import type { Bingo } from './use-bingo';

/** Keep the set on the account, and open it to anyone with its link. Making and playing cards never needs either. */
export function BingoShare({ bingo }: { bingo: Bingo }) {
  const { t } = useTranslation('toolbox');
  const { data: session } = useSession();
  const { record, saved, index } = bingo;
  const [saving, setSaving] = useState(false);
  const [failed, setFailed] = useState<'full' | 'other' | null>(null);

  const save = async (isPublic: boolean) => {
    setSaving(true);
    setFailed(null);
    try {
      await bingo.save(isPublic);
    } catch (error) {
      setFailed(error instanceof HttpError && error.status === 409 ? 'full' : 'other');
    } finally {
      setSaving(false);
    }
  };
  const isPublic = record?.public ?? false;
  const linkTo = (card?: number) =>
    record ? `${window.location.origin}/tools/bingo${bingoHash(record.id, card)}` : '';

  return (
    <BingoSection title={t('bingo-share-section', { defaultValue: 'Save and share' })}>
      {!session ? (
        <p className="t-body text-site-text-muted">
          <Link to="/login" className="underline">
            {t('bingo-ai-sign-in', { defaultValue: 'Sign in' })}
          </Link>{' '}
          {t('bingo-save-sign-in-rest', {
            defaultValue:
              'to save this set to your account and share it with a link. Until then it stays on this device.',
          })}
        </p>
      ) : (
        <>
          <div>
            <Button variant="primary" loading={saving} disabled={saving || saved} onClick={() => void save(isPublic)}>
              {saved ? <Check aria-hidden /> : <Save aria-hidden />}
              {saved
                ? t('bingo-saved', { defaultValue: 'Saved' })
                : record
                  ? t('bingo-save-changes', { defaultValue: 'Save changes' })
                  : bingo.fromLink
                    ? t('bingo-save-copy', { defaultValue: 'Save a copy' })
                    : t('bingo-save', { defaultValue: 'Save set' })}
            </Button>
          </div>
          <ToolSwitch
            label={t('bingo-public', { defaultValue: 'Public' })}
            hint={
              isPublic
                ? t('bingo-public-on', { defaultValue: 'Anyone with a link can open this set and see every card.' })
                : t('bingo-public-off', {
                    defaultValue: 'Only you can open this set. Turning this on saves it and gives you links to send.',
                  })
            }
            checked={isPublic}
            onCheckedChange={(next) => {
              if (!saving) void save(next);
            }}
          />
          {isPublic && (
            <div className="flex flex-col gap-3 border-t border-site-border pt-5">
              <div className="flex flex-wrap gap-2">
                {bingo.cards.length > 0 && (
                  <CopyButton variant="default" size="default" icon={Link2} value={linkTo(index)}>
                    {t('bingo-link-card', { defaultValue: 'Link to card {{n}}', n: index + 1 })}
                  </CopyButton>
                )}
                <CopyButton variant="default" size="default" icon={Link2} value={linkTo()}>
                  {t('bingo-link-set', { defaultValue: 'Link to the set' })}
                </CopyButton>
              </div>
              <p className="t-meta">
                {saved
                  ? t('bingo-link-note', { defaultValue: 'Send each player a card link to play on their phone.' })
                  : t('bingo-link-stale', {
                      defaultValue: 'Links open the set as last saved. Save your changes to send them.',
                    })}
              </p>
            </div>
          )}
          {failed && (
            <FieldError>
              {failed === 'full'
                ? t('bingo-save-full', {
                    defaultValue: 'Your account is full of bingo sets. Delete one, then save again.',
                  })
                : t('bingo-save-failed', {
                    defaultValue: 'The set could not be saved. It is still on this device, so try again shortly.',
                  })}
            </FieldError>
          )}
        </>
      )}
    </BingoSection>
  );
}
