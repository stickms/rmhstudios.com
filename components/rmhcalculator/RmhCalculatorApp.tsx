/**
 * RmhCalculatorApp: the shell of RMHCalculator, the plotting bench (spec docs/superpowers/specs/2026-12-09-
 * rmhcalculator-redesign.md section 5.1).
 *
 * DOM order: the skip link, the rail (the mark and the name, the mode tabs, Builds), then one `<main>` holding the
 * three tab panels. Scientific renders at load; Graphing and the Notebook mount the first time their tab is opened
 * (so a visit that never opens Graphing never fetches the saved graphs), and once mounted a panel stays mounted and is
 * toggled with `hidden`, so an expression, a plot and a run in flight survive a tab change.
 *
 * The shell owns the two things shared across panels: the model choice (one state, persisted to localStorage, read by
 * the choice in Scientific's readout and the one above Plot in Graphing through `CalcModelContext`) and the tab. Every
 * calculation and every graph is produced by the model; this app performs no maths of its own.
 *
 * A graph link (`?tab=graph&f=…`, s15-08) opens the Graphing tab with the link's functions and domain filled in. It
 * never plots: the recipient presses Plot, which is their own model call under their own rate limit. A link remounts
 * Graphing by `key`, so the form is filled afresh and any plot in flight is aborted by its unmount cleanup.
 */

import { lazy, useEffect, useMemo, useRef, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { ArrowLeft, LineChart, Sigma } from 'lucide-react';
import { Tabs } from '@/components/ui/tabs';
import { Button } from '@/components/ui/button';
import { IconButton } from '@/components/ui/icon-button';
import { SkipLink } from '@/components/shell/SkipLink';
import { CALC_MODELS, type CalcModel } from '@/lib/rmhcalculator/types';
import { parseGraphLink, type GraphLinkContent } from '@/lib/rmhcalculator/graph-link';
import { toast } from '@/lib/toast';
import { ScientificCalculator } from '@/components/rmhcalculator/ScientificCalculator';
import { GraphingCalculator } from '@/components/rmhcalculator/GraphingCalculator';
import { NotebookFallback } from '@/components/rmhcalculator/NotebookFallback';
import { CalcModelContext, type CalcModelState } from '@/components/rmhcalculator/model-context';
import { useNotebookTab } from '@/components/rmhcalculator/useNotebookTab';
import { T_ARRIVE, T_WIPE } from '@/components/rmhcalculator/motion';
import { useBackOrFallback } from '@/hooks/useBackOrFallback';
import { ArrivalSuspense } from '@/components/ui/arrive';

const MODEL_STORAGE_KEY = 'rmhcalc:model';
const MODES = ['scientific', 'graphing', 'notebook'] as const;
type Mode = (typeof MODES)[number];
const NotebookTab = lazy(() => import('@/components/rmhcalculator/NotebookTab'));

/** The arrival plays once per load (spec 6.3): the marks, the rule, the keypad rows, the sprocket. Under 900ms. */
const ARRIVAL_MS = 150 + Math.max(T_WIPE, T_ARRIVE) + 150;

function isCalcModel(v: unknown): v is CalcModel {
  return typeof v === 'string' && (CALC_MODELS as readonly string[]).includes(v);
}

/** The mark: a square of graph paper with a parabola on it (the project's own drawing, CREDITS.md). */
function CalcMark() {
  return (
    <svg className="rmhcalc-rail__mark" viewBox="0 0 20 20" aria-hidden="true" focusable="false">
      <rect className="rmhcalc-rail__mark-paper" x="0.5" y="0.5" width="19" height="19" strokeWidth="1" />
      <path className="rmhcalc-rail__mark-grid" d="M5 1v18M10 1v18M15 1v18M1 5h18M1 10h18M1 15h18" strokeWidth="1" />
      <path
        className="rmhcalc-rail__mark-curve"
        d="M3.5 3Q10 27 16.5 3"
        fill="none"
        strokeWidth="1.75"
        strokeLinecap="round"
      />
    </svg>
  );
}

export function RmhCalculatorApp() {
  const { t } = useTranslation(['c-rmhcalculator', 'calc-graphs']);
  const goBack = useBackOrFallback();
  const [mode, setMode] = useState<Mode>('scientific');
  // Panels mount the first time they are opened and then stay (Scientific is open at load).
  const [opened, setOpened] = useState<Record<Mode, boolean>>({ scientific: true, graphing: false, notebook: false });
  // Which way the last tab change went, for the panel's land (6.5). Unset at load, so the first panel does not move.
  const [land, setLand] = useState<'next' | 'prev' | undefined>(undefined);
  const [arrival, setArrival] = useState(true);
  const [model, setModel] = useState<CalcModel>('reasoner');
  const [link, setLink] = useState<{ key: number; init?: GraphLinkContent }>({ key: 0 });

  const open = (next: Mode) => {
    if (next !== mode) setLand(MODES.indexOf(next) > MODES.indexOf(mode) ? 'next' : 'prev');
    setMode(next);
    setOpened((o) => (o[next] ? o : { ...o, [next]: true }));
  };

  // The arrival class comes off once it has played, so nothing replays it.
  useEffect(() => {
    const id = window.setTimeout(() => setArrival(false), ARRIVAL_MS);
    return () => window.clearTimeout(id);
  }, []);

  // Restore the persisted model choice after mount (SSR-safe).
  useEffect(() => {
    try {
      const saved = localStorage.getItem(MODEL_STORAGE_KEY);
      if (isCalcModel(saved)) setModel(saved);
    } catch {
      /* ignore */
    }
  }, []);

  // A graph link fills the Graphing tab after mount (the server never sees the viewer's query string).
  const linkRead = useRef(false);
  useEffect(() => {
    if (linkRead.current) return;
    linkRead.current = true;
    const parsed = parseGraphLink(window.location.search);
    if (parsed.ok) {
      setLink((l) => ({ key: l.key + 1, init: { functions: parsed.functions, domain: parsed.domain } }));
      setMode('graphing');
      setOpened((o) => ({ ...o, graphing: true }));
    } else if (parsed.reason !== 'none') {
      toast.error(
        t('link-invalid', {
          ns: 'calc-graphs',
          defaultValue: 'That graph link could not be read, so nothing was filled in.',
        }),
      );
    }
  }, [t]);

  const modelState = useMemo<CalcModelState>(
    () => ({
      model,
      setModel: (next) => {
        setModel(next);
        try {
          localStorage.setItem(MODEL_STORAGE_KEY, next);
        } catch {
          /* ignore */
        }
      },
    }),
    [model],
  );

  const notebookTab = useNotebookTab();
  const tabs = [
    {
      id: 'scientific',
      label: t('tab-scientific', {
        defaultValue: 'Scientific',
      }),
      icon: Sigma,
    },
    {
      id: 'graphing',
      label: t('tab-graphing', {
        defaultValue: 'Graphing',
      }),
      icon: LineChart,
    },
    notebookTab,
  ];

  const backLabel = t('back-to-builds', {
    defaultValue: 'Builds',
  });

  return (
    <CalcModelContext value={modelState}>
      {/* `data-no-reveal`: the site's swap fade (lib/swap-reveal.ts) does not run in here. The calculator's motion is its
          own (styles/base.css), every piece of it gated on the Still setting; the site's fade is not, and it faded the
          saved graphs in under Still. */}
      <div className="rmhcalc" data-arrival={arrival ? '' : undefined} data-no-reveal="">
        <SkipLink />
        <div className="rmhcalc__frame">
          <header className="rmhcalc-rail">
            <div className="rmhcalc-rail__brand">
              <CalcMark />
              <h1 className="rmhcalc-rail__name">RMH Calculator</h1>
            </div>
            <div className="rmhcalc-rail__tabs">
              <Tabs
                aria-label={t('mode', {
                  defaultValue: 'Calculator mode',
                })}
                value={mode}
                onChange={(id) => open(id as Mode)}
                tabs={tabs}
                idBase="rmhcalc-mode"
              />
            </div>
            <div className="rmhcalc-rail__back">
              <Button asChild variant="ghost" className="rmhcalc-rail__back-text">
                <Link to="/games" search={{ kind: 'app' }} onClick={goBack}>
                  <ArrowLeft aria-hidden="true" />
                  {backLabel}
                </Link>
              </Button>
              <IconButton asChild label={backLabel} variant="ghost" className="rmhcalc-rail__back-icon">
                <Link to="/games" search={{ kind: 'app' }} onClick={goBack}>
                  <ArrowLeft aria-hidden="true" />
                </Link>
              </IconButton>
            </div>
          </header>

          <main id="main-content" tabIndex={-1} className="rmhcalc__main" data-land={land}>
            <div
              className="rmhcalc__panel"
              id="rmhcalc-mode-panel-scientific"
              role="tabpanel"
              aria-labelledby="rmhcalc-mode-tab-scientific"
              hidden={mode !== 'scientific'}
            >
              <ScientificCalculator visible={mode === 'scientific'} />
            </div>
            <div
              className="rmhcalc__panel"
              id="rmhcalc-mode-panel-graphing"
              role="tabpanel"
              aria-labelledby="rmhcalc-mode-tab-graphing"
              hidden={mode !== 'graphing'}
            >
              {opened.graphing ? (
                <GraphingCalculator key={link.key} initial={link.init} visible={mode === 'graphing'} />
              ) : null}
            </div>
            <div
              className="rmhcalc__panel"
              id="rmhcalc-mode-panel-notebook"
              role="tabpanel"
              aria-labelledby="rmhcalc-mode-tab-notebook"
              hidden={mode !== 'notebook'}
            >
              {opened.notebook ? (
                <ArrivalSuspense fallback={<NotebookFallback />}>
                  <NotebookTab />
                </ArrivalSuspense>
              ) : null}
            </div>
          </main>
        </div>
      </div>
    </CalcModelContext>
  );
}
