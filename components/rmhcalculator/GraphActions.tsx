/**
 * Save graph, Copy link and the "plot again" notice for the Graphing tab (s15-08; spec docs/superpowers/specs/
 * 2026-12-09-rmhcalculator-redesign.md section 5.4).
 *
 * Save graph sits in the plot sheet's footer and exists only once there is a plot: it asks for a name through
 * `usePrompt` and stores the plotted functions, domain and result, so the graph can be reopened later with no model
 * call. Copy link sits with the controls, because it works from the form before any plot: it puts a link on the
 * clipboard that opens the same functions (and domain) in anyone's calculator. The link carries no points and no saved
 * list, and opening it never plots by itself. After a copy its glyph is a check and its word "Copied" for 2s, beside
 * the toast.
 */
import { useTranslation } from 'react-i18next';
import { Check, Link2, RotateCcw, Save } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { usePrompt } from '@/components/ui/prompt-dialog';
import { useRefusalText } from '@/components/errors/useRefusalText';
import { useCalcGraphActions } from '@/components/rmhcalculator/useCalcGraphs';
import { useClipboard } from '@/hooks/useClipboard';
import { compactGraphResult } from '@/lib/rmhcalculator/graph-compact';
import { buildGraphLink, type GraphLinkContent } from '@/lib/rmhcalculator/graph-link';
import type { GraphResult } from '@/lib/rmhcalculator/types';
import { toast } from '@/lib/toast';

/** What a graph on screen was plotted from. */
export interface PlottedGraph extends GraphLinkContent {
  result: GraphResult;
}

const NAME_MAX = 80;

export function SaveGraphButton({
  plotted,
  saved,
  busy,
  onSaved,
}: {
  /** The graph on screen, with the request it was plotted from. */
  plotted: PlottedGraph;
  /** True when that graph is already a saved one. */
  saved: boolean;
  busy: boolean;
  onSaved: (id: string) => void;
}) {
  const { t } = useTranslation('calc-graphs');
  const prompt = usePrompt();
  const refusalText = useRefusalText();
  const { create } = useCalcGraphActions();

  const save = async () => {
    const name = await prompt({
      title: t('save-title', { defaultValue: 'Save this graph' }),
      label: t('name-label', { defaultValue: 'Graph name' }),
      initialValue: plotted.functions.join(', ').slice(0, NAME_MAX),
      confirmLabel: t('save-confirm', { defaultValue: 'Save' }),
      validate: (value) =>
        value.trim() === ''
          ? t('name-required', { defaultValue: 'Enter a name for the graph' })
          : value.trim().length > NAME_MAX
            ? t('name-too-long', { defaultValue: 'Use {{max}} characters or fewer', max: NAME_MAX })
            : null,
    });
    const title = name?.trim();
    if (!title) return;
    try {
      const { id } = await create.mutateAsync({
        title,
        functions: plotted.functions,
        domainMin: plotted.domain?.min ?? null,
        domainMax: plotted.domain?.max ?? null,
        result: compactGraphResult(plotted.result),
      });
      onSaved(id);
      toast.success(t('saved-ok', { defaultValue: 'Graph saved' }));
    } catch (err) {
      toast.error(refusalText.maybe(err) ?? t('save-failed', { defaultValue: 'Could not save the graph' }));
    }
  };

  return (
    // Saved is the only word that says the save worked: it stays at reading contrast with a success check, the button
    // drawn as unavailable by its dashed edge, not by dimming (styles/base.css, "A disabled button").
    <Button
      variant="default"
      disabled={saved || busy}
      data-saved={saved ? '' : undefined}
      loading={create.isPending}
      onClick={() => void save()}
    >
      {saved ? <Check aria-hidden="true" /> : <Save aria-hidden="true" />}
      {saved ? t('saved', { defaultValue: 'Saved' }) : t('save-graph', { defaultValue: 'Save graph' })}
    </Button>
  );
}

export function CopyLinkButton({
  linkContent,
  className,
}: {
  /** The functions and domain in the form right now, or null when they cannot make a link (no function, bad domain). */
  linkContent: GraphLinkContent | null;
  className?: string;
}) {
  const { t } = useTranslation('calc-graphs');
  const { copied, copy } = useClipboard();

  const copyLink = async () => {
    const link = linkContent ? buildGraphLink(window.location.origin, linkContent) : null;
    if (!link) return;
    const ok = await copy(link);
    if (ok) toast.success(t('link-copied', { defaultValue: 'Link copied' }));
    else toast.error(t('link-copy-failed', { defaultValue: 'Could not copy the link' }));
  };

  return (
    <Button
      variant="ghost"
      className={className}
      disabled={!linkContent}
      data-copied={copied ? '' : undefined}
      onClick={() => void copyLink()}
    >
      {copied ? <Check aria-hidden="true" /> : <Link2 aria-hidden="true" />}
      {copied ? t('link-copied-label', { defaultValue: 'Copied' }) : t('copy-link', { defaultValue: 'Copy link' })}
    </Button>
  );
}

/** Shown on the sheet in place of a saved graph whose stored points no longer read: the functions are back, not the graph. */
export function GraphReplotNotice({ onReplot, busy }: { onReplot: () => void; busy: boolean }) {
  const { t } = useTranslation('calc-graphs');
  return (
    <div className="rmhcalc-graph__notice">
      <p className="rmhcalc-t-prose">
        {t('replot-needed', { defaultValue: 'This saved graph has to be plotted again.' })}
      </p>
      <Button size="sm" variant="default" disabled={busy} onClick={onReplot}>
        <RotateCcw aria-hidden="true" />
        {t('replot', { defaultValue: 'Plot again' })}
      </Button>
    </div>
  );
}
