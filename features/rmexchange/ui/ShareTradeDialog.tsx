/**
 * Share a trade to the feed (R10). Opens on a position (unrealized at the mid) or on the sell fill that closed a round
 * trip. The preview is priced by the server from the member's own fills, exactly as the post will be; the member adds
 * a caption and chooses whether the RMHUSD amount shows (the percentage always does). Posting goes through the
 * ordinary post-creation path, then offers the card's public link.
 */
import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Link as LinkIcon } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { CopyButton } from '@/components/ui/copy-button';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import { Switch } from '@/components/ui/switch';
import { Textarea } from '@/components/ui/textarea';
import { TradeShareCard, shareUrl } from '@/components/feed/TradeShareCard';
import { MAX_RMHARK_LENGTH } from '@/lib/rmhark-limits';
import { fetchPostTrade, fetchSharePreview, postTradeShare, type TradeRef } from '@/lib/exchange/trade-share-client';
import type { TradeCard } from '@/lib/exchange/trade-share';

type Phase =
  | { kind: 'loading' }
  | { kind: 'error'; message: string }
  | { kind: 'ready'; card: TradeCard }
  | { kind: 'posting'; card: TradeCard }
  | { kind: 'posted'; card: TradeCard; postUrl: string };

export function ShareTradeDialog({ target, onClose }: { target: TradeRef | null; onClose: () => void }) {
  const { t } = useTranslation('rmexchange');
  const [phase, setPhase] = useState<Phase>({ kind: 'loading' });
  const [caption, setCaption] = useState('');
  const [showAmount, setShowAmount] = useState(true);

  const failMessage = (err: unknown) => {
    const e = err as { status?: number; code?: string };
    if (e.status === 429)
      return t('share.err-cap', { defaultValue: 'You have shared a lot of trades this hour. Try again later.' });
    if (e.status === 503)
      return t('share.err-offline', { defaultValue: 'The exchange is unavailable. Try again shortly.' });
    if (e.status === 401) return t('share.err-signin', { defaultValue: 'Sign in to share a trade.' });
    return t('share.err-trade', { defaultValue: 'That trade cannot be shared.' });
  };

  useEffect(() => {
    if (!target) return;
    let cancelled = false;
    setPhase({ kind: 'loading' });
    setCaption('');
    setShowAmount(true);
    fetchSharePreview(target).then(
      (card) => !cancelled && setPhase({ kind: 'ready', card }),
      (err: unknown) => !cancelled && setPhase({ kind: 'error', message: failMessage(err) }),
    );
    return () => {
      cancelled = true;
    };
    // failMessage reads only `t`
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [target]);

  const post = async () => {
    if (!target || phase.kind !== 'ready') return;
    const preview = phase.card;
    setPhase({ kind: 'posting', card: preview });
    try {
      const { id } = await postTradeShare(target, caption.trim(), showAmount);
      const card = (await fetchPostTrade(id)) ?? preview;
      const handle = card.author.handle;
      setPhase({ kind: 'posted', card, postUrl: handle ? `/u/${handle}/post/${id}` : '/' });
    } catch (err) {
      setPhase({ kind: 'error', message: failMessage(err) });
    }
  };

  const card = 'card' in phase ? phase.card : null;
  const shown = card && !showAmount && phase.kind !== 'posted' ? { ...card, pnl: null, qty: null } : card;

  return (
    <Dialog open={target !== null} onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="max-w-md">
        <DialogHeader>
          <DialogTitle>{t('share.title', { defaultValue: 'Share to the feed' })}</DialogTitle>
          <DialogDescription>
            {t('share.description', {
              defaultValue: 'The card is a snapshot of this trade now. It does not change after you post it.',
            })}
          </DialogDescription>
        </DialogHeader>
        {phase.kind === 'loading' && (
          <p className="t-body text-site-text-muted">{t('share.loading', { defaultValue: 'Pricing your trade…' })}</p>
        )}
        {phase.kind === 'error' && (
          <p role="alert" className="t-body text-site-danger">
            {phase.message}
          </p>
        )}
        {shown && <TradeShareCard card={shown} />}
        {(phase.kind === 'ready' || phase.kind === 'posting') && (
          <div className="flex flex-col gap-3">
            <Textarea
              value={caption}
              onChange={(e) => setCaption(e.target.value)}
              maxLength={MAX_RMHARK_LENGTH}
              rows={2}
              placeholder={t('share.caption', { defaultValue: 'Add a caption' })}
              aria-label={t('share.caption', { defaultValue: 'Add a caption' })}
            />
            <label className="t-body flex items-center justify-between gap-3">
              {t('share.show-amount', { defaultValue: 'Show the RMHUSD amount' })}
              <Switch checked={showAmount} onCheckedChange={setShowAmount} />
            </label>
          </div>
        )}
        {phase.kind === 'posted' && (
          <p className="t-body text-site-text">
            {t('share.posted', { defaultValue: 'Posted to the feed.' })}{' '}
            <a href={phase.postUrl} className="underline">
              {t('share.view-post', { defaultValue: 'View the post' })}
            </a>
          </p>
        )}
        <DialogFooter>
          {phase.kind === 'posted' ? (
            <>
              <CopyButton value={shareUrl(phase.card.id)} icon={LinkIcon} variant="default" toastOnCopy>
                {t('share.copy-link', { defaultValue: 'Copy link' })}
              </CopyButton>
              <Button variant="primary" onClick={onClose}>
                {t('share.done', { defaultValue: 'Done' })}
              </Button>
            </>
          ) : (
            <>
              <Button onClick={onClose}>{t('share.cancel', { defaultValue: 'Cancel' })}</Button>
              <Button variant="primary" onClick={post} disabled={phase.kind !== 'ready'}>
                {phase.kind === 'posting'
                  ? t('share.posting', { defaultValue: 'Posting…' })
                  : t('share.post', { defaultValue: 'Post' })}
              </Button>
            </>
          )}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
