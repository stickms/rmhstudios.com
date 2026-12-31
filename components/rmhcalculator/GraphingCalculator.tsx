/**
 * GraphingCalculator: plot one to four functions of x on the plot sheet (spec docs/superpowers/specs/2026-12-09-
 * rmhcalculator-redesign.md section 5.4).
 *
 * The functions and an optional x-domain are streamed to DeepSeek, which computes every sample point (and the view
 * window, the ticks and the breaks). The app never evaluates the functions: it only draws the returned points through
 * <GraphPlot>. The reasoning is written on the tape under the sheet while the model works.
 *
 * Layout. From 1024px the controls (function rows, Add function, the examples, the domain, the model choice, Plot)
 * stand in a column beside the plot sheet, with Copy link and the saved graphs under them; the notes and the tape lie
 * under the sheet. Below 1024px it is one column in reading order: the controls, then the sheet directly under Plot
 * (pressing Plot scrolls it into view when it is off screen), the tape, the notes, Copy link and the saved graphs. The
 * domain folds into a "Domain" disclosure there, and the examples scroll sideways in one row.
 *
 * States of the sheet: empty (a pen parked on the paper), a shared graph waiting for Plot, plotting (pulses travel
 * along the parked pen's guides, or along the previous curves, which stay at full ink under "Previous plot"), the
 * result (the pen draws it), a request error (Not computed, the sentence, Try again with the same request), and a saved
 * graph that has to be plotted again. A bad domain is not a sheet state: nothing is sent, both fields are marked and
 * the sentence sits under them.
 *
 * s15-08: a plotted graph can be saved (with its validated result) and reopened from "Saved graphs" with no model call,
 * and the functions and domain can be copied as a link. A link opens here with the form filled in and waits for Plot
 * (`initial`); nothing is plotted until the member presses it.
 */

import { useCallback, useEffect, useId, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { ChevronDown, CircleAlert, LineChart, Plus, X } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { IconButton } from '@/components/ui/icon-button';
import { Input } from '@/components/ui/input';
import { Checkbox } from '@/components/ui/checkbox';
import { HorizontalScroller } from '@/components/ui/horizontal-scroller';
import { graphStream, CalcStreamError } from '@/lib/rmhcalculator/client';
import type { GraphResult } from '@/lib/rmhcalculator/types';
import { formatTick } from '@/lib/rmhcalculator/plot-geometry';
import { isolateText } from '@/lib/i18n/user-text';
import { ReasoningStream } from '@/components/rmhcalculator/ReasoningStream';
import { ModelToggle } from '@/components/rmhcalculator/ModelToggle';
import { Paper } from '@/components/rmhcalculator/Paper';
import { MathEcho } from '@/components/rmhcalculator/MathEcho';
import { Caps } from '@/components/rmhcalculator/Caps';
import { LiveMark, RunStatus, type RunState } from '@/components/rmhcalculator/LiveMark';
import { useCalcModel } from '@/components/rmhcalculator/model-context';
import { calcStill } from '@/components/rmhcalculator/motion';
import { GraphPlot, ParkedPen, PenSample, windowParts } from '@/components/rmhcalculator/GraphPlot';
import { PointsTable } from '@/components/rmhcalculator/PointsTable';
import {
  CopyLinkButton,
  GraphReplotNotice,
  SaveGraphButton,
  type PlottedGraph,
} from '@/components/rmhcalculator/GraphActions';
import { SavedGraphs } from '@/components/rmhcalculator/SavedGraphs';
import { useCalcGraphActions } from '@/components/rmhcalculator/useCalcGraphs';
import { compactGraphResult } from '@/lib/rmhcalculator/graph-compact';
import type { GraphLinkContent, GraphLinkDomain } from '@/lib/rmhcalculator/graph-link';
import type { CalcGraphFull } from '@/lib/rmhcalculator/graphs-schema';
import { toast } from '@/lib/toast';

export const EXAMPLES = ['sin(x)', 'x^2 - 3', '1/x', 'e^x', 'x^3 - 2x', 'tan(x)', 'ln(x)', 'cos(x)/x'];
const MAX_FUNCTIONS = 4;
/** Below this the page is one column and the sheet sits under Plot (styles/graphing.css). */
const ONE_COLUMN = '(max-width: 1023.98px)';

/** A saved graph on screen: the row, and the functions and domain it holds. */
interface SavedRef extends GraphLinkContent {
  id: string;
}

const sameDomain = (a: GraphLinkDomain | null, b: GraphLinkDomain | null) =>
  a === null || b === null ? a === b : a.min === b.min && a.max === b.max;
const sameRequest = (a: GraphLinkContent, b: GraphLinkContent) =>
  a.functions.length === b.functions.length &&
  a.functions.every((f, i) => f === b.functions[i]) &&
  sameDomain(a.domain, b.domain);

/** A domain field's value as the Domain disclosure shows it: the true minus sign, or the text as typed. */
const domainText = (v: string) => {
  const n = Number(v);
  return v.trim() !== '' && Number.isFinite(n) ? formatTick(n) : v.trim();
};

export function GraphingCalculator({ initial, visible = true }: { initial?: GraphLinkContent; visible?: boolean }) {
  const { t } = useTranslation(['c-rmhcalculator', 'calc-graphs']);
  const { model, setModel } = useCalcModel();
  const abortRef = useRef<AbortController | null>(null);
  const lastRequest = useRef<GraphLinkContent | null>(null);
  const stageRef = useRef<HTMLDivElement>(null);
  const xMinRef = useRef<HTMLInputElement>(null);
  const { update } = useCalcGraphActions();
  const domainBodyId = useId();
  const domainErrorId = useId();
  const notesId = useId();

  const [functions, setFunctions] = useState<string[]>(initial?.functions ?? ['sin(x)']);
  const [autoDomain, setAutoDomain] = useState(!initial?.domain);
  const [xMin, setXMin] = useState(initial?.domain ? String(initial.domain.min) : '-10');
  const [xMax, setXMax] = useState(initial?.domain ? String(initial.domain.max) : '10');
  // The phone's Domain disclosure (from 1024px the domain is always open).
  const [domainOpen, setDomainOpen] = useState(false);
  // A bad domain, counted so each refused Plot moves focus to x min again; 0 when the fields are fine.
  const [domainInvalid, setDomainInvalid] = useState(0);
  const [computing, setComputing] = useState(false);
  const [reasoning, setReasoning] = useState('');
  const [graph, setGraph] = useState<GraphResult | null>(null);
  const [error, setError] = useState<string | null>(null);
  // What the graph on screen was plotted from, and the saved graph (if any) it belongs to.
  const [plotted, setPlotted] = useState<GraphLinkContent | null>(null);
  const [saved, setSaved] = useState<SavedRef | null>(null);
  // A saved graph whose stored points no longer read: its functions are back, the graph is not drawn.
  const [needsReplot, setNeedsReplot] = useState(false);
  // The run on the tape: when it was sent (for the chip's seconds) and how it ended.
  const [startedAt, setStartedAt] = useState<number | null>(null);
  const [ended, setEnded] = useState<'done' | 'stopped' | null>(null);
  // A shared graph waits for Plot, and says so, until the first plot.
  const [fromLink, setFromLink] = useState(initial !== undefined);

  // A plot in flight when the panel goes (the app unmounting, or a graph link remounting it) is aborted.
  useEffect(() => () => abortRef.current?.abort(), []);

  // A refused domain puts the reader in the field that needs the fix.
  useEffect(() => {
    if (domainInvalid > 0) xMinRef.current?.focus();
  }, [domainInvalid]);

  const setFunctionAt = (i: number, value: string) =>
    setFunctions((prev) => prev.map((f, idx) => (idx === i ? value : f)));
  const addFunction = () => setFunctions((prev) => (prev.length >= MAX_FUNCTIONS ? prev : [...prev, '']));
  const removeFunction = (i: number) =>
    setFunctions((prev) => (prev.length <= 1 ? prev : prev.filter((_, idx) => idx !== i)));

  /** On one column the sheet is under the controls: bring it into view so a phone sees what Plot asked for. */
  const revealSheet = () => {
    const sheet = stageRef.current?.firstElementChild;
    if (!sheet || typeof window.matchMedia !== 'function' || !window.matchMedia(ONE_COLUMN).matches) return;
    sheet.scrollIntoView({ block: 'nearest', behavior: calcStill() ? 'auto' : 'smooth' });
  };

  const run = useCallback(
    (request: GraphLinkContent) => {
      abortRef.current?.abort();
      lastRequest.current = request;
      setComputing(true);
      setReasoning('');
      setError(null);
      setNeedsReplot(false);
      setFromLink(false);
      setStartedAt(performance.now());
      setEnded(null);

      const { promise, controller } = graphStream(
        {
          functions: request.functions,
          model,
          angleMode: 'rad',
          domain: request.domain ?? undefined,
        },
        {
          onThinking: (d) => setReasoning((r) => r + d),
          onGraph: (g) => {
            setGraph(g);
            setPlotted(request);
            // Plotting a saved graph again stores the new result in its row; plotting anything else leaves it alone.
            if (saved && sameRequest(saved, request)) {
              update.mutate(
                {
                  id: saved.id,
                  body: {
                    functions: request.functions,
                    domainMin: request.domain?.min ?? null,
                    domainMax: request.domain?.max ?? null,
                    result: compactGraphResult(g),
                  },
                },
                {
                  onError: () =>
                    toast.error(
                      t('update-failed', {
                        ns: 'calc-graphs',
                        defaultValue: 'Could not update the saved graph',
                      }),
                    ),
                },
              );
            } else {
              setSaved(null);
            }
          },
        },
      );
      abortRef.current = controller;
      promise
        .then(() => {
          if (!controller.signal.aborted) setEnded('done');
        })
        .catch((err) => {
          if (controller.signal.aborted) return;
          setEnded('stopped');
          const message =
            err instanceof CalcStreamError
              ? err.message
              : t('error-generic', {
                  defaultValue: 'Something went wrong.',
                });
          setError(message);
        })
        .finally(() => {
          if (abortRef.current === controller) {
            setComputing(false);
            abortRef.current = null;
          }
        });
    },
    [model, t, saved, update],
  );

  const plot = useCallback(() => {
    const fns = functions.map((f) => f.trim()).filter(Boolean);
    if (fns.length === 0 || computing) return;

    let domain: GraphLinkDomain | null = null;
    if (!autoDomain) {
      const min = Number(xMin);
      const max = Number(xMax);
      if (xMin.trim() === '' || xMax.trim() === '' || !Number.isFinite(min) || !Number.isFinite(max) || max <= min) {
        // Nothing is sent: the fix is in the fields.
        setDomainOpen(true);
        setDomainInvalid((n) => n + 1);
        return;
      }
      domain = { min, max };
    }
    run({ functions: fns, domain });
    revealSheet();
  }, [functions, computing, autoDomain, xMin, xMax, run]);

  const retry = () => {
    if (!lastRequest.current || computing) return;
    run(lastRequest.current);
    revealSheet();
  };

  // A saved graph opened from the list: its stored result is drawn at once and no model call is made.
  const openSaved = (g: CalcGraphFull) => {
    abortRef.current?.abort();
    abortRef.current = null;
    const domain = g.domainMin !== null && g.domainMax !== null ? { min: g.domainMin, max: g.domainMax } : null;
    setComputing(false);
    setReasoning('');
    setError(null);
    setStartedAt(null);
    setEnded(null);
    setFromLink(false);
    setDomainInvalid(0);
    setFunctions(g.functions);
    setAutoDomain(domain === null);
    setXMin(domain ? String(domain.min) : '-10');
    setXMax(domain ? String(domain.max) : '10');
    setGraph(g.result);
    setNeedsReplot(g.result === null);
    setPlotted(g.result ? { functions: g.functions, domain } : null);
    setSaved({ id: g.id, functions: g.functions, domain });
    lastRequest.current = { functions: g.functions, domain };
    revealSheet();
  };

  // The form's own functions and domain, for the link: null when they could not make one.
  const linkContent = useMemo((): GraphLinkContent | null => {
    const fns = functions.map((f) => f.trim()).filter(Boolean);
    if (fns.length === 0) return null;
    if (autoDomain) return { functions: fns, domain: null };
    const min = Number(xMin);
    const max = Number(xMax);
    if (xMin.trim() === '' || xMax.trim() === '' || !Number.isFinite(min) || !Number.isFinite(max) || max <= min) {
      return null;
    }
    return { functions: fns, domain: { min, max } };
  }, [functions, autoDomain, xMin, xMax]);

  const plottedGraph: PlottedGraph | null = plotted && graph ? { ...plotted, result: graph } : null;

  // The run on the tape (spec 5.5): working until something is written, live while it is, then done or stopped.
  const runState: RunState = computing
    ? reasoning
      ? 'live'
      : 'working'
    : (ended ?? (startedAt !== null ? 'done' : 'idle'));

  const badDomain = domainInvalid > 0 && !autoDomain;
  const fieldsChanged = () => setDomainInvalid(0);
  const shownGraph = error || needsReplot ? null : graph;
  const linkWaiting = fromLink && !graph && !computing && !error && !needsReplot;
  const win = shownGraph ? windowParts(shownGraph.view) : null;
  const formFunctions = functions.map((f) => f.trim()).filter(Boolean);

  return (
    <div className="rmhcalc-graph">
      <RunStatus state={runState} />

      <div className="rmhcalc-graph__controls">
        <div className="rmhcalc-graph__fns">
          {functions.map((fn, i) => (
            <div key={i} className="rmhcalc-fnrow">
              <PenSample index={i} />
              {/* `y =` set as mathematics (a single-letter mi is STIX Two Math's own italic y); the field's name says it. */}
              <math className="rmhcalc-fnrow__prefix" dir="ltr" aria-hidden="true">
                <mi>y</mi>
                <mo>=</mo>
              </math>
              <Input
                type="text"
                className="rmhcalc-fnrow__input"
                autoComplete="off"
                spellCheck={false}
                // An expression reads left to right in every language (`-x` must not read `x-`).
                dir="ltr"
                placeholder={t('fn-placeholder', {
                  defaultValue: 'function of x',
                })}
                aria-label={t('function-n', {
                  ns: 'calc-graphs',
                  defaultValue: 'Function {{n}}',
                  n: i + 1,
                })}
                value={fn}
                onChange={(e) => setFunctionAt(i, e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === 'Enter') {
                    e.preventDefault();
                    plot();
                  }
                }}
              />
              {functions.length > 1 && (
                <IconButton
                  icon={X}
                  label={t('remove-fn-n', {
                    ns: 'calc-graphs',
                    defaultValue: 'Remove function {{n}}',
                    n: i + 1,
                  })}
                  onClick={() => removeFunction(i)}
                />
              )}
            </div>
          ))}

          {functions.length < MAX_FUNCTIONS && (
            <Button variant="ghost" className="rmhcalc-graph__add" onClick={addFunction}>
              <Plus aria-hidden="true" />
              {t('add-fn', {
                defaultValue: 'Add function',
              })}
            </Button>
          )}
        </div>

        <div className="rmhcalc-graph__examples">
          <span className="rmhcalc-graph__try rmhcalc-t-label" aria-hidden="true">
            {t('examples', { ns: 'calc-graphs', defaultValue: 'Try' })}
          </span>
          <HorizontalScroller
            aria-label={t('examples', { ns: 'calc-graphs', defaultValue: 'Try' })}
            surface="none"
            contentClassName="rmhcalc-graph__chips"
          >
            {EXAMPLES.map((ex) => (
              <Button
                key={ex}
                variant="default"
                size="sm"
                className="rmhcalc-graph__chip"
                onClick={() =>
                  setFunctions((prev) => {
                    // Fill the first empty slot, else replace the first function.
                    const idx = prev.findIndex((f) => !f.trim());
                    if (idx !== -1) return prev.map((f, i) => (i === idx ? ex : f));
                    return prev.map((f, i) => (i === 0 ? ex : f));
                  })
                }
              >
                <bdi dir="ltr">{ex}</bdi>
              </Button>
            ))}
          </HorizontalScroller>
        </div>

        <div className="rmhcalc-domain" data-open={domainOpen ? '' : undefined}>
          <Button
            variant="ghost"
            className="rmhcalc-domain__toggle"
            aria-expanded={domainOpen}
            aria-controls={domainBodyId}
            onClick={() => setDomainOpen((o) => !o)}
          >
            <span>{t('domain', { ns: 'calc-graphs', defaultValue: 'Domain' })}</span>
            <span className="rmhcalc-domain__value">
              {autoDomain
                ? t('domain-auto', { ns: 'calc-graphs', defaultValue: 'Auto' })
                : t('domain-range', {
                    ns: 'calc-graphs',
                    defaultValue: '{{min}} to {{max}}',
                    min: isolateText(domainText(xMin)),
                    max: isolateText(domainText(xMax)),
                  })}
            </span>
            <ChevronDown aria-hidden="true" className="rmhcalc-domain__chevron" />
          </Button>
          <div id={domainBodyId} className="rmhcalc-domain__body">
            <label className="rmhcalc-check">
              <Checkbox
                checked={autoDomain}
                onChange={(e) => {
                  setAutoDomain(e.target.checked);
                  fieldsChanged();
                }}
              />
              <span>
                {t('auto-domain', {
                  defaultValue: 'Auto domain',
                })}
              </span>
            </label>
            {!autoDomain && (
              <div className="rmhcalc-graph__range">
                <label className="rmhcalc-field">
                  <span className="rmhcalc-field__label">
                    {t('x-min', {
                      defaultValue: 'x min',
                    })}
                  </span>
                  <Input
                    ref={xMinRef}
                    type="number"
                    inputMode="decimal"
                    dir="ltr"
                    value={xMin}
                    aria-invalid={badDomain || undefined}
                    aria-describedby={badDomain ? domainErrorId : undefined}
                    onChange={(e) => {
                      setXMin(e.target.value);
                      fieldsChanged();
                    }}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter') {
                        e.preventDefault();
                        plot();
                      }
                    }}
                  />
                </label>
                <label className="rmhcalc-field">
                  <span className="rmhcalc-field__label">
                    {t('x-max', {
                      defaultValue: 'x max',
                    })}
                  </span>
                  <Input
                    type="number"
                    inputMode="decimal"
                    dir="ltr"
                    value={xMax}
                    aria-invalid={badDomain || undefined}
                    aria-describedby={badDomain ? domainErrorId : undefined}
                    onChange={(e) => {
                      setXMax(e.target.value);
                      fieldsChanged();
                    }}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter') {
                        e.preventDefault();
                        plot();
                      }
                    }}
                  />
                </label>
              </div>
            )}
            {badDomain ? (
              <p id={domainErrorId} className="rmhcalc-domain__error rmhcalc-t-prose">
                <CircleAlert aria-hidden="true" />
                <span>
                  {t('bad-domain', {
                    defaultValue: 'Enter a valid domain (min < max).',
                  })}
                </span>
              </p>
            ) : null}
          </div>
        </div>

        {/* The model is chosen where the run starts, directly above Plot (one state with Scientific's copy). Its hint is
            read with it and painted by the tape's sentence, as in Scientific, so the control looks the same in both. */}
        <ModelToggle value={model} onChange={setModel} descriptionClassName="sr-only" />

        <Button
          variant="primary"
          className="rmhcalc-graph__plot w-full"
          onClick={plot}
          loading={computing}
          loadingText={t('plotting', {
            defaultValue: 'Plotting…',
          })}
        >
          <LineChart aria-hidden="true" />
          {t('plot', {
            defaultValue: 'Plot',
          })}
        </Button>
      </div>

      <div ref={stageRef} className="rmhcalc-graph__stage">
        <Paper marks arrive className="rmhcalc-graph__sheet">
          <div className="rmhcalc-graph__strip">
            {win ? (
              <p className="rmhcalc-graph__window">
                <span className="rmhcalc-t-label">
                  <Caps>{t('window', { ns: 'calc-graphs', defaultValue: 'Window' })}</Caps>
                </span>
                {computing ? (
                  <span className="rmhcalc-graph__previous rmhcalc-t-label">
                    <Caps>{t('previous-plot', { ns: 'calc-graphs', defaultValue: 'Previous plot' })}</Caps>
                  </span>
                ) : null}
                {/* The English fallback is a sentence of x and y: it keeps its own order inside an Arabic page. */}
                <span className="rmhcalc-graph__view rmhcalc-t-data" dir="auto">
                  {t('window-value', {
                    ns: 'calc-graphs',
                    defaultValue: 'x {{xMin}} to {{xMax}}, y {{yMin}} to {{yMax}}',
                    xMin: isolateText(win.xMin),
                    xMax: isolateText(win.xMax),
                    yMin: isolateText(win.yMin),
                    yMax: isolateText(win.yMax),
                  })}
                </span>
              </p>
            ) : null}
            <LiveMark state={runState} startedAt={startedAt} paused={!visible} className="rmhcalc-graph__chip-run" />
          </div>

          {error ? (
            <div className="rmhcalc-graph__field">
              <div className="rmhcalc-graph__error" role="alert">
                {/* The same flag as Scientific's answer line: the glyph and the words, then the sentence, then Try again. */}
                <p className="rmhcalc-graph__error-head">
                  <CircleAlert aria-hidden="true" />
                  <span>{t('not-computed', { ns: 'calc-graphs', defaultValue: 'Not computed' })}</span>
                </p>
                <p className="rmhcalc-graph__error-text rmhcalc-t-prose" dir="auto">
                  {error}
                </p>
                <Button size="sm" variant="default" onClick={retry} disabled={computing}>
                  {t('retry', { ns: 'calc-graphs', defaultValue: 'Try again' })}
                </Button>
              </div>
            </div>
          ) : needsReplot ? (
            <div className="rmhcalc-graph__field">
              <GraphReplotNotice onReplot={plot} busy={computing} />
            </div>
          ) : shownGraph ? (
            <GraphPlot graph={shownGraph} visible={visible} pulsing={computing} />
          ) : (
            <div className="rmhcalc-graph__field" data-busy={computing ? '' : undefined}>
              <ParkedPen pulsing={computing} />
              <div className="rmhcalc-graph__hint">
                {linkWaiting && formFunctions.length > 0 ? (
                  <ol className="rmhcalc-graph__shared" dir="ltr">
                    {formFunctions.map((f, i) => (
                      <li key={i}>
                        <PenSample index={i} />
                        <MathEcho source={f} fallback />
                      </li>
                    ))}
                  </ol>
                ) : null}
                <p className="rmhcalc-t-prose">
                  {linkWaiting
                    ? t('link-waiting', {
                        ns: 'calc-graphs',
                        defaultValue: 'This graph was shared with you. Press Plot to draw it.',
                      })
                    : computing
                      ? t('graph-computing-2', {
                          defaultValue: 'Plotting your graph…',
                        })
                      : t('graph-empty', {
                          defaultValue: 'Enter a function and press Plot.',
                        })}
                </p>
              </div>
            </div>
          )}

          {shownGraph ? (
            <div className="rmhcalc-graph__foot">
              <PointsTable graph={shownGraph} />
              {plottedGraph ? (
                <div className="rmhcalc-graph__save">
                  <SaveGraphButton
                    plotted={plottedGraph}
                    saved={saved !== null && plotted !== null && sameRequest(saved, plotted)}
                    busy={computing}
                    onSaved={(id) => plotted && setSaved({ id, ...plotted })}
                  />
                </div>
              ) : null}
            </div>
          ) : null}
        </Paper>

        {shownGraph?.notes ? (
          <section className="rmhcalc-graph__notes" aria-labelledby={notesId}>
            <h2 id={notesId} className="rmhcalc-t-label">
              <Caps>{t('notes', { ns: 'calc-graphs', defaultValue: 'Notes' })}</Caps>
            </h2>
            <p className="rmhcalc-t-prose" dir="auto">
              {shownGraph.notes}
            </p>
          </section>
        ) : null}

        <ReasoningStream
          text={reasoning}
          active={computing}
          runState={runState}
          startedAt={startedAt}
          paused={!visible}
        />
      </div>

      <div className="rmhcalc-graph__aside">
        <CopyLinkButton linkContent={linkContent} className="rmhcalc-graph__link" />
        <SavedGraphs
          activeId={saved?.id ?? null}
          onOpen={openSaved}
          onDeleted={(id) => {
            if (saved?.id === id) setSaved(null);
          }}
        />
      </div>
    </div>
  );
}
