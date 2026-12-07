/**
 * RMHLadder — the per-application packet.
 *
 * Every answer this user has, ordered to match the form they are about to fill
 * in (`lib/rmhladder/ats-fields`), each with a copy button. That is the whole
 * feature: the retyping is not hard, it is *hunting* — the answer exists, the
 * user just has to find which of fourteen saved values the form wants next.
 *
 * ─────────────────────────────── guardrail ──────────────────────────────────
 * Nothing here submits anything. There is no prefilled POST, no automation, no
 * extension. The packet is text you copy; the final button is on the employer's
 * site and the user presses it. The footer says so, on screen, permanently.
 *
 * The packet is a `Section`; each field is a row on a 1px rule, so a list that can
 * run to twenty rows stays flat.
 */

import { useCallback, useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { ClipboardList, ExternalLink, Eye, EyeOff } from 'lucide-react';
import { toast } from '@/lib/toast';
import { api } from '@/lib/contract/client';
import { getLadderAnswersApi } from '@/lib/rmhladder/answers.contract';
import {
  atsPlatformLabel,
  buildApplicationPacket,
  packetAsText,
  type AtsPlatform,
  type PacketApplicant,
  type PacketApplication,
  type PacketField,
} from '@/lib/rmhladder/ats-fields';
import { EMPTY_ANSWER_BANK, type AnswerBank } from '@/lib/rmhladder/answer-bank';
import { safeHref } from '@/lib/url-safety';
import { Button } from '@/components/rmhladder/ui/button';
import { CopyButton } from '@/components/rmhladder/ui/copy-button';
import { Skeleton } from '@/components/rmhladder/ui/skeleton';
import { useArrival } from '@/components/rmhladder/ui/arrive';
import { Section } from '@/components/rmhladder/ui/rules';

export interface ApplicationPacketProps {
  applicant: PacketApplicant;
  application: PacketApplication;
  platform: AtsPlatform;
  /** Provide it if the page already has it; otherwise the panel fetches its own. */
  bank?: AnswerBank;
  /** The employer's application page, opened in a new tab. */
  applyUrl?: string | null;
}

export function ApplicationPacket({
  applicant,
  application,
  platform,
  bank: providedBank,
  applyUrl,
}: ApplicationPacketProps) {
  const { t } = useTranslation('site');
  const [bank, setBank] = useState<AnswerBank | null>(providedBank ?? null);
  const [loading, setLoading] = useState(!providedBank);
  const arrival = useArrival(!loading);
  const [revealed, setRevealed] = useState<Set<string>>(() => new Set());

  useEffect(() => {
    if (providedBank) {
      setBank(providedBank);
      setLoading(false);
      return;
    }
    let cancelled = false;
    (async () => {
      try {
        const data = await api(getLadderAnswersApi, {
          retries: 0,
        });
        if (!cancelled) setBank(data?.answers ?? EMPTY_ANSWER_BANK);
      } catch {
        if (!cancelled) {
          setBank(EMPTY_ANSWER_BANK);
          toast.error(
            t('ladder.packetLoadFailed', {
              defaultValue: 'Could not load your answer bank.',
            }),
          );
        }
      } finally {
        if (!cancelled) setLoading(false);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [providedBank, t]);

  const fields = useMemo<PacketField[]>(
    () =>
      bank
        ? buildApplicationPacket({
            bank,
            applicant,
            application,
            platform,
          })
        : [],
    [bank, applicant, application, platform],
  );

  const missing = fields.filter((f) => !f.filled).length;

  const toggleReveal = useCallback((id: string) => {
    setRevealed((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }, []);

  const href = safeHref(applyUrl);

  if (loading) {
    // The packet before the answer bank lands: its heading (the platform is known), the intro, and the fields an
    // empty bank yields, labelled, with only their values waiting. A spinner in a 128px box used to stand in for it.
    const pendingFields = buildApplicationPacket({ bank: EMPTY_ANSWER_BANK, applicant, application, platform });
    return (
      <Section labelledBy="ladder-packet-heading">
        <p role="status" className="sr-only">
          {t('ladder.packetLoading', {
            defaultValue: 'Loading…',
          })}
        </p>
        <div className="flex flex-wrap items-center gap-2">
          <ClipboardList className="size-4 text-site-accent" aria-hidden />
          <h2 id="ladder-packet-heading" className="site-section-label">
            {t('ladder.packetTitle', {
              defaultValue: 'Application packet — {{ats}} order',
              ats: atsPlatformLabel(platform),
            })}
          </h2>
          <div className="ms-auto flex flex-wrap items-center gap-2">
            <Button size="sm" className="min-h-11" disabled>
              {t('ladder.packetCopyAll', {
                defaultValue: 'Copy all',
              })}
            </Button>
          </div>
        </div>
        <p className="mt-2 text-xs text-site-text-muted">
          {t('ladder.packetIntro', {
            defaultValue: 'Ordered to match this employer’s form, top to bottom. Copy each field as you reach it.',
          })}
        </p>
        <ol aria-hidden className="mt-4">
          {pendingFields.map((field, index) => (
            <li
              key={field.id}
              className="flex flex-wrap items-start gap-2 border-b border-site-border py-3 last:border-b-0"
            >
              <span className="mt-0.5 w-6 shrink-0 font-mono text-xs text-site-text-muted">{index + 1}</span>
              <div className="min-w-0 flex-1">
                <p className="text-xs font-medium text-site-text-muted">{field.label}</p>
                <div className="mt-1 flex h-5 items-center">
                  <Skeleton className="h-3.5 w-40 max-w-full" />
                </div>
              </div>
            </li>
          ))}
        </ol>
      </Section>
    );
  }

  return (
    <Section className={arrival} labelledBy="ladder-packet-heading">
      <div className="flex flex-wrap items-center gap-2">
        <ClipboardList className="size-4 text-site-accent" aria-hidden />
        <h2 id="ladder-packet-heading" className="site-section-label">
          {t('ladder.packetTitle', {
            defaultValue: 'Application packet — {{ats}} order',
            ats: atsPlatformLabel(platform),
          })}
        </h2>
        <div className="ms-auto flex flex-wrap items-center gap-2">
          <CopyButton value={packetAsText(fields)} variant="default" size="sm" className="min-h-11" toastOnCopy>
            {t('ladder.packetCopyAll', {
              defaultValue: 'Copy all',
            })}
          </CopyButton>
          {href !== '#' && (
            <Button asChild size="sm" className="min-h-11">
              <a href={href} target="_blank" rel="noopener noreferrer">
                {t('ladder.packetOpenForm', {
                  defaultValue: 'Open the form',
                })}
                <ExternalLink className="size-4" aria-hidden />
              </a>
            </Button>
          )}
        </div>
      </div>

      <p className="mt-2 text-xs text-site-text-muted">
        {t('ladder.packetIntro', {
          defaultValue: 'Ordered to match this employer’s form, top to bottom. Copy each field as you reach it.',
        })}
        {missing > 0 &&
          ` ${t('ladder.packetMissing', {
            defaultValue: '{{count}} still empty in your answer bank.',
            count: missing,
          })}`}
      </p>

      <ol className="mt-4">
        {fields.map((field, index) => {
          const isHidden = field.sensitive && field.filled && !revealed.has(field.id);
          return (
            <li
              key={field.id}
              className="flex flex-wrap items-start gap-2 border-b border-site-border py-3 last:border-b-0"
            >
              <span aria-hidden className="mt-0.5 w-6 shrink-0 font-mono text-xs text-site-text-muted">
                {index + 1}
              </span>
              <div className="min-w-0 flex-1">
                <p className="text-xs font-medium text-site-text-muted">{field.label}</p>
                {field.filled ? (
                  <p
                    className={`mt-1 text-sm break-words text-site-text ${
                      field.kind === 'longtext' ? 'whitespace-pre-line' : ''
                    }`}
                  >
                    {isHidden ? '••••••••' : field.value}
                  </p>
                ) : (
                  <p className="mt-1 text-sm text-site-text-muted">
                    {field.kind === 'file'
                      ? t('ladder.packetUpload', {
                          defaultValue: 'Upload your resume file on the employer’s form.',
                        })
                      : t('ladder.packetNotSet', {
                          defaultValue: 'Not set — add it to your answer bank.',
                        })}
                  </p>
                )}
              </div>
              <div className="flex shrink-0 items-center gap-1">
                {field.sensitive && field.filled && (
                  <Button
                    type="button"
                    size="icon"
                    variant="ghost"
                    onClick={() => toggleReveal(field.id)}
                    aria-label={
                      isHidden
                        ? t('ladder.packetReveal', {
                            defaultValue: 'Show value',
                          })
                        : t('ladder.packetHide', {
                            defaultValue: 'Hide value',
                          })
                    }
                  >
                    {isHidden ? <Eye className="size-4" aria-hidden /> : <EyeOff className="size-4" aria-hidden />}
                  </Button>
                )}
                {field.filled && field.kind !== 'file' && (
                  <CopyButton
                    value={field.value}
                    size="icon"
                    label={t('ladder.packetCopyField', {
                      defaultValue: 'Copy {{label}}',
                      label: field.label,
                    })}
                  />
                )}
              </div>
            </li>
          );
        })}
      </ol>

      <p className="mt-4 text-xs text-site-text-muted">
        {t('ladder.packetNeverSubmits', {
          defaultValue:
            'RMHLadder never submits an application for you. Nothing is sent to the employer from here — you paste these answers and press submit yourself.',
        })}
      </p>
    </Section>
  );
}
