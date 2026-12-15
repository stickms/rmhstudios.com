/**
 * The campus's hall as an object on the desk. With WebGL it is the lazy three.js model (hall-effect.ts); without it, or
 * under reduced motion, the same hall is an isometric SVG drawn from `hallWireframe` with the same lit cabinets and the
 * same fibre lines, re-projected as it turns. Both turn by dragging, by the arrow keys (15 degrees a step) and by the
 * three buttons; double-click or Home resets. The idle turn belongs to WebGL only and stops at the first touch.
 */
import { useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useWebglEffect } from '@/components/venture-fx/useWebglEffect';
import type { MountHandle } from '@/components/venture-fx/webgl/mount';
import type { Campus } from '@/lib/datacenter/campuses';
import { hallWireframe } from '@/lib/datacenter/hall-hull';
import { ROW_FILL, ROW_PITCH_M, rackLayout } from '@/lib/datacenter/campus-model';
import type { HallParams } from './hall-effect';
import { motionStill } from '@/lib/appearance/prefs';

const HOME = { yaw: -0.62, pitch: 0.34 };
const STEP = (15 * Math.PI) / 180;
const clampPitch = (p: number) => Math.max(0.08, Math.min(1.2, p));

export function HallModel({ c, accent, label }: { c: Campus; accent: string; label: string }) {
  const { t } = useTranslation('c-rmh-datacenter');
  const host = useRef<HTMLDivElement>(null);
  const handle = useRef<MountHandle | null>(null);
  const layout = useMemo(() => rackLayout(c), [c]);
  const params = useMemo<HallParams>(
    () => ({ spec: c.hall, layout, accent, carriers: c.carriers, yaw: HOME.yaw, pitch: HOME.pitch, auto: false }),
    [c, layout, accent],
  );
  const [view, setView] = useState(HOME);
  const [enabled, setEnabled] = useState(false);

  useEffect(() => {
    const reduced = motionStill();
    params.auto = !reduced;
    setEnabled(!reduced);
  }, [params]);

  const status = useWebglEffect<HallParams>({
    host,
    load: () => import('./hall-effect'),
    params,
    enabled,
    rootMargin: '120px',
    className: 'cm-canvas',
    handle,
  });
  const live = status === 'live';

  const apply = (yaw: number, pitch: number) => {
    params.auto = false;
    params.yaw = yaw;
    params.pitch = clampPitch(pitch);
    setView({ yaw: params.yaw, pitch: params.pitch });
    handle.current?.wake();
  };
  const current = () => ({ yaw: params.auto ? params.yaw : view.yaw, pitch: view.pitch });

  const drag = useRef<{ x: number; y: number; yaw: number; pitch: number } | null>(null);
  const onDown = (e: React.PointerEvent) => {
    const cur = current();
    drag.current = { x: e.clientX, y: e.clientY, yaw: cur.yaw, pitch: cur.pitch };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  };
  const onMove = (e: React.PointerEvent) => {
    const d = drag.current;
    if (!d) return;
    apply(d.yaw + (e.clientX - d.x) * 0.008, d.pitch + (e.clientY - d.y) * 0.005);
  };
  const onUp = () => {
    drag.current = null;
  };
  const onKey = (e: React.KeyboardEvent) => {
    const cur = current();
    if (e.key === 'ArrowLeft') apply(cur.yaw - STEP, cur.pitch);
    else if (e.key === 'ArrowRight') apply(cur.yaw + STEP, cur.pitch);
    else if (e.key === 'ArrowUp') apply(cur.yaw, cur.pitch + STEP / 2);
    else if (e.key === 'ArrowDown') apply(cur.yaw, cur.pitch - STEP / 2);
    else if (e.key === 'Home') apply(HOME.yaw, HOME.pitch);
    else return;
    e.preventDefault();
  };

  const wf = useMemo(
    () => (live ? null : hallWireframe(c.hall, { yaw: view.yaw, pitch: view.pitch, bayEvery: 4, runEvery: 4 })),
    [live, c.hall, view],
  );

  // The hull's own viewBox ends at the hull; the fibre entries run 40 m beyond it, so the box grows to hold them.
  const box = useMemo(() => {
    if (!wf) return null;
    const [, , vw, vh] = wf.viewBox.split(' ').map(Number) as [number, number, number, number];
    let x0 = 0;
    let y0 = 0;
    let x1 = vw;
    let y1 = vh;
    const y = -c.hall.height / 2;
    for (let i = 0; i < c.carriers; i++) {
      const u = c.carriers === 1 ? 0 : i / (c.carriers - 1) - 0.5;
      const [px, py] = wf.project(-c.hall.length / 2 - 40, y, u * (c.hall.width + 46));
      x0 = Math.min(x0, px);
      x1 = Math.max(x1, px);
      y0 = Math.min(y0, py);
      y1 = Math.max(y1, py);
    }
    const m = 14;
    return `${(x0 - m).toFixed(1)} ${(y0 - m).toFixed(1)} ${(x1 - x0 + 2 * m).toFixed(1)} ${(y1 - y0 + 2 * m).toFixed(1)}`;
  }, [wf, c]);

  return (
    <figure className="cm-model" data-live={live ? 'true' : 'false'}>
      <div
        ref={host}
        className="cm-stage"
        tabIndex={0}
        role="group"
        aria-roledescription={t('campus-model-role', { defaultValue: 'orbitable model' })}
        aria-label={label}
        onPointerDown={onDown}
        onPointerMove={onMove}
        onPointerUp={onUp}
        onPointerCancel={onUp}
        onDoubleClick={() => apply(HOME.yaw, HOME.pitch)}
        onKeyDown={onKey}
      >
        {wf && (
          <svg className="cm-svg" viewBox={box ?? wf.viewBox} aria-hidden="true">
            {wf.wires.map((w, i) => (
              <polyline
                key={i}
                points={w.points}
                fill="none"
                className="cm-wire"
                strokeOpacity={(0.35 + 0.5 * w.depth).toFixed(2)}
              />
            ))}
            {Array.from({ length: layout.rows }, (_, row) => {
              const z = (row - (layout.rows - 1) / 2) * ROW_PITCH_M;
              const half = (c.hall.length * ROW_FILL) / 2;
              const y = -c.hall.height / 2 + 1.1;
              const [ax, ay] = wf.project(-half, y, z);
              const [bx, by] = wf.project(-half + 2 * half * c.committed, y, z);
              const [ex, ey] = wf.project(half, y, z);
              return (
                <g key={row}>
                  <line x1={bx} y1={by} x2={ex} y2={ey} className="cm-rack-dim" />
                  <line x1={ax} y1={ay} x2={bx} y2={by} className="cm-rack-lit" />
                </g>
              );
            })}
            {Array.from({ length: c.carriers }, (_, i) => {
              const u = c.carriers === 1 ? 0 : i / (c.carriers - 1) - 0.5;
              const y = -c.hall.height / 2;
              const [sx, sy] = wf.project(-c.hall.length / 2 - 40, y, u * (c.hall.width + 46));
              const [mx, my] = wf.project(-c.hall.length / 2 - 14, y, u * (c.hall.width + 46));
              const [tx, ty] = wf.project(-c.hall.length / 2, y, u * c.hall.width * 0.7);
              return (
                <polyline
                  key={i}
                  points={`${sx.toFixed(1)},${sy.toFixed(1)} ${mx.toFixed(1)},${my.toFixed(1)} ${tx.toFixed(1)},${ty.toFixed(1)}`}
                  fill="none"
                  className="cm-fibre"
                />
              );
            })}
          </svg>
        )}
      </div>
      <div className="cm-controls">
        <button
          type="button"
          className="cm-btn"
          onClick={() => apply(current().yaw - STEP, current().pitch)}
          aria-label={t('campus-turn-left', { defaultValue: 'Turn the model left' })}
        >
          ◂
        </button>
        <button type="button" className="cm-btn" onClick={() => apply(HOME.yaw, HOME.pitch)}>
          {t('campus-reset', { defaultValue: 'Reset view' })}
        </button>
        <button
          type="button"
          className="cm-btn"
          onClick={() => apply(current().yaw + STEP, current().pitch)}
          aria-label={t('campus-turn-right', { defaultValue: 'Turn the model right' })}
        >
          ▸
        </button>
      </div>
    </figure>
  );
}
