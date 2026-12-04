import { useEffect, useState } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Slider } from '@/components/ui/slider';
import { EMPTY_SNAPSHOT, startDebug, type DebugHookLike, type DebugSnapshot } from '@/lib/flyover/debug';
import type { EngineProbe } from '@/lib/flyover/telemetry';
import './debug.css';

/**
 * The `?flyover-debug` panel (Sprint 16, 23; REF-N14): a small Steel overlay in the bottom start corner listing the
 * engine's state, reason, tier, driver, plane count, mounted families, pending channels and frame p50 and p95, a
 * "Seek transition" slider (04's `seek`) and an "Ambient idle" field (01's `setAmbientIdleMs`), and outlining the planes
 * and the margin reservations over the page. `boot.ts` loads this chunk only when the parameter is present, so no page
 * without it ships a byte of it. The words come in as `labels` (components/flyover/labels-telemetry.ts).
 */

export type DebugLabels = Readonly<Record<string, string>>;

const FALLBACK: Record<string, string> = {
  'debug-title': 'Flyover debug',
  'debug-state': 'State',
  'debug-reason': 'Reason',
  'debug-tier': 'Tier',
  'debug-driver': 'Driver',
  'debug-planes': 'Planes',
  'debug-families': 'Families',
  'debug-pending': 'Pending',
  'debug-frame-p50': 'Frame p50',
  'debug-frame-p95': 'Frame p95',
  'debug-none': 'none',
  'debug-unit-ms': 'ms',
  'debug-seek': 'Seek transition',
  'debug-ambient-idle': 'Ambient idle (ms)',
  'debug-outlines': 'Outlines',
};

export interface DebugPanelViewProps {
  snap: DebugSnapshot;
  labels: DebugLabels;
  /** Whether the outlines are drawn. */
  outlines: boolean;
  /** The seek slider's position, 0 to 100. */
  seek: number;
  /** The ambient idle field's text. */
  idle: string;
  format: (n: number) => string;
  /** The slider moved: below 100 holds the transition there, 100 lets it go on (a hold the keyboard can set too). */
  onSeek: (value: number) => void;
  onIdle: (text: string) => void;
  onOutlines: () => void;
}

/** The rows and controls, pure: rendered on the server in the render test and by `DebugPanel` in the page. */
export function DebugPanelView(props: DebugPanelViewProps) {
  const { snap, outlines } = props;
  const L = (key: string): string => props.labels[key] ?? FALLBACK[key] ?? key;
  const none = L('debug-none');
  const ms = (n: number): string => `${props.format(n)} ${L('debug-unit-ms')}`;
  const rows: Array<[string, string]> = [
    [L('debug-state'), snap.state ?? none],
    [L('debug-reason'), snap.reason ?? snap.failCause ?? none],
    [
      L('debug-tier'),
      snap.tier === null ? none : snap.ceiling === null ? `${snap.tier}` : `${snap.tier} / ${snap.ceiling}`,
    ],
    [L('debug-driver'), snap.driver],
    [L('debug-planes'), `${snap.planeCount}`],
    [L('debug-families'), snap.families.length ? snap.families.join(', ') : none],
    [L('debug-pending'), snap.pending.length ? snap.pending.join(', ') : none],
    [L('debug-frame-p50'), ms(snap.p50)],
    [L('debug-frame-p95'), ms(snap.p95)],
  ];
  return (
    <>
      {outlines ? (
        <svg className="fly-debug__outlines" aria-hidden="true" focusable="false" data-debug-outlines="">
          {snap.planes.map((p, i) => (
            <rect key={`p${i}`} className="fly-debug__plane" x={p.x} y={p.y} width={p.w} height={p.h} />
          ))}
          {snap.margins
            .filter((m) => m.w > 0)
            .map((m, i) => (
              <rect
                key={`m${i}`}
                className={m.granted ? 'fly-debug__slot' : 'fly-debug__slot fly-debug__slot--denied'}
                x={m.x}
                y={m.y}
                width={m.w}
                height={m.h}
              />
            ))}
        </svg>
      ) : null}
      <section className="fly-debug surface-overlay" aria-label={L('debug-title')} data-flyover-debug="">
        <h2 className="t-label fly-debug__title">{L('debug-title')}</h2>
        <dl className="fly-debug__rows t-meta">
          {rows.map(([name, value]) => (
            <div key={name} className="fly-debug__row">
              <dt>{name}</dt>
              {/* Values are data (states, ids, "1 / 2", "5.8 ms"): left to right in every locale, or `ar` reads "2 / 1". */}
              <dd dir="ltr">{value}</dd>
            </div>
          ))}
        </dl>
        <div className="fly-debug__control">
          <span className="t-label" id="fly-debug-seek">
            {L('debug-seek')}
          </span>
          <Slider
            aria-labelledby="fly-debug-seek"
            min={0}
            max={100}
            step={1}
            value={[props.seek]}
            disabled={!snap.hooked}
            onValueChange={(v) => props.onSeek(v[0] ?? 0)}
          />
        </div>
        <label className="fly-debug__control">
          <span className="t-label">{L('debug-ambient-idle')}</span>
          <Input
            type="number"
            inputMode="numeric"
            min={0}
            step={1000}
            value={props.idle}
            disabled={!snap.hooked}
            onChange={(e) => props.onIdle(e.target.value)}
          />
        </label>
        <Button className="fly-debug__button" aria-pressed={outlines} onClick={props.onOutlines}>
          {L('debug-outlines')}
        </Button>
      </section>
    </>
  );
}

function numberFormat(): (n: number) => string {
  const lang = typeof document === 'undefined' ? undefined : document.documentElement.lang || undefined;
  try {
    const nf = new Intl.NumberFormat(lang, { maximumFractionDigits: 1 });
    return (n) => nf.format(n);
  } catch {
    return (n) => `${Math.round(n * 10) / 10}`;
  }
}

/** Connects the view to the engine: a snapshot from `startDebug`, the controls to its `seek` and `setAmbientIdleMs`. */
export function DebugPanel({ engine, labels }: { engine: EngineProbe; labels: DebugLabels }) {
  const [snap, setSnap] = useState<DebugSnapshot>(EMPTY_SNAPSHOT);
  const [outlines, setOutlines] = useState(true);
  const [seek, setSeek] = useState(100);
  const [idle, setIdle] = useState('');
  const [controller, setController] = useState<ReturnType<typeof startDebug> | null>(null);
  const [format] = useState(numberFormat);
  useEffect(() => {
    const c = startDebug(
      engine,
      () => (window as unknown as { __flyover?: DebugHookLike }).__flyover,
      () => window.performance.now(),
      setSnap,
    );
    setController(c);
    return () => c.stop();
  }, [engine]);
  return (
    <DebugPanelView
      snap={snap}
      labels={labels}
      outlines={outlines}
      seek={seek}
      idle={idle}
      format={format}
      onSeek={(v) => {
        setSeek(v);
        // Radix commits on every key press, so a release on commit would undo a keyboard hold at once: the slider's
        // own end (100, settled) is the release.
        controller?.seek(v >= 100 ? null : v / 100);
      }}
      onIdle={(text) => {
        setIdle(text);
        if (text !== '') controller?.setAmbientIdleMs(Number(text));
      }}
      onOutlines={() => setOutlines((v) => !v)}
    />
  );
}

let root: Root | null = null;
let host: HTMLElement | null = null;

/** Mounts the panel once (the installer calls `bootFlyover` on every navigation); a second call only refreshes nothing. */
export function mountDebugPanel(engine: EngineProbe, labels: DebugLabels): void {
  if (root || typeof document === 'undefined') return;
  host = document.createElement('div');
  host.setAttribute('data-flyover-debug-host', '');
  document.body.appendChild(host);
  root = createRoot(host);
  root.render(<DebugPanel engine={engine} labels={labels} />);
}
