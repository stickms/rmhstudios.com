/**
 * The ball that rides the company arc. It is a marker of place, not an animation: its place on the line is a pure
 * function of the tape's position (tape/store.ts), so it climbs a pixel for every pixel the reader scrolls (wheel,
 * keys, the bar, touch), sits on the first station at the chapter's first rest and on the last at its last rest, and
 * glides through the stations between at an even pace. No React render per scroll: the store's subscription writes
 * one transform and a few custom properties.
 *
 * It lives in the first business panel's band, at that panel's station by CSS alone (so the server's HTML is right
 * with no script). Measuring, on mount and whenever the tape re-measures or the chapter changes size: where each
 * station is along the chapter, the band's height, and the tape's first and last rest in the chapter (the stops
 * nearest the first panel's start and the last screen's start; a desktop screen holds three businesses, so those two
 * are all it has, a phone has one per business and they agree). Then, per update: `stationPlace` turns the position
 * into a place `t` on the line (0 to `count`), and the ball goes to that place along the stations and on the drawn
 * curve (`arcCurveY`). The travelled part of the line (`--f` on each segment's ink) ends at the ball.
 */
import { useEffect, useRef } from 'react';
import { arcColor, arcCurveY, arcY, evenStops, stationPlace } from '../../ui/arc-math';
import { tapeStore } from '../../tape/store';
import type { TapeState } from '../../tape/store';

interface Geometry {
  /** Each station's centre, logical px from the chapter's start. */
  stations: number[];
  /** The tape position at which the ball sits on each station. */
  stops: number[];
  bandHeight: number;
  rtl: boolean;
}

/** The distance along an axis from the chapter's logical start to a screen x. */
const along = (rtl: boolean, chapter: DOMRect, x: number) => (rtl ? chapter.right - x : x - chapter.left);

const nearest = (list: readonly number[], at: number) =>
  list.length ? list.reduce((best, p) => (Math.abs(p - at) < Math.abs(best - at) ? p : best), list[0]!) : at;

/** `count` is the number of segments: the line has `count + 1` stations, one per business. */
export function ArcBall({ count }: { count: number }) {
  const ref = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    const ball = ref.current;
    const chapter = ball?.closest<HTMLElement>('[data-rc-chapter]');
    const track = chapter?.parentElement;
    if (!ball || !chapter || !track) return;
    let geo: Geometry | null = null;
    let map: TapeState['map'];
    let drawn = '';
    let reached = -1;
    let lit = new WeakMap<Element, number>();

    const dots = () => [...chapter.querySelectorAll<HTMLElement>('[data-arc-dot]')];
    const inks = () => [...chapter.querySelectorAll<HTMLElement>('[data-arc-ink]')];

    const measure = () => {
      const s = tapeStore.get();
      const dotEls = dots();
      const band = ball.parentElement;
      const first = dotEls[0]?.closest<HTMLElement>('[data-rc-panel]');
      if (dotEls.length !== count + 1 || !band || !first) return;
      const rtl = getComputedStyle(chapter).direction === 'rtl';
      const c = chapter.getBoundingClientRect();
      const t = track.getBoundingClientRect();
      const view = chapter.closest<HTMLElement>('[data-rc-scroller]')?.clientWidth ?? window.innerWidth;
      const stations = dotEls.map((d) => {
        const r = d.getBoundingClientRect();
        return along(rtl, c, (r.left + r.right) / 2);
      });
      const chapterStart = rtl ? t.right - c.right : c.left - t.left;
      // The first rest is the first panel at the screen's edge; the last is the chapter's last whole screen (the
      // screen that ends where the chapter ends), whether the tape rests on one panel or on three.
      const fr = first.getBoundingClientRect();
      const firstAt = chapterStart + along(rtl, c, rtl ? fr.right : fr.left);
      const lastAt = chapterStart + c.width - view;
      const stops = s.map?.stops ?? [];
      const from = nearest(stops, firstAt);
      let to = nearest(stops, lastAt);
      if (!(to > from)) to = Math.max(from + 1, lastAt);
      geo = {
        stations,
        stops: evenStops(from, to, count + 1),
        bandHeight: band.getBoundingClientRect().height,
        rtl,
      };
      map = s.map;
    };

    const apply = (s: TapeState) => {
      if (!geo) return;
      const place = stationPlace(s.pos, geo.stops);
      const i = Math.min(count - 1, Math.floor(place));
      const f = place - i;
      const x = geo.stations[i]! + f * (geo.stations[i + 1]! - geo.stations[i]!) - geo.stations[0]!;
      const y = ((arcCurveY(place, count) - arcY(0, count)) / 100) * geo.bandHeight;
      const move = `translate3d(${(geo.rtl ? -x : x).toFixed(2)}px,${y.toFixed(2)}px,0)`;
      if (move !== drawn) {
        drawn = move;
        ball.style.transform = move;
        ball.style.setProperty('--rc-arc-c', arcColor(place, count));
      }
      // The travelled part: segment j is lit to the ball.
      for (const ink of inks()) {
        const j = Number(ink.dataset.arcInk);
        const v = Math.min(1, Math.max(0, place - j));
        if (lit.get(ink) !== v) {
          lit.set(ink, v);
          ink.style.setProperty('--f', v.toFixed(4));
        }
      }
      const here = Math.floor(place + 1e-3);
      if (here !== reached) {
        reached = here;
        for (const d of dots()) d.toggleAttribute('data-on', Number(d.dataset.arcDot) <= here);
      }
    };

    const update = (s: TapeState) => {
      if (!geo || s.map !== map) measure();
      apply(s);
    };
    measure();
    apply(tapeStore.get());
    const off = tapeStore.subscribe(update);
    const ro = new ResizeObserver(() => {
      lit = new WeakMap();
      measure();
      apply(tapeStore.get());
    });
    ro.observe(chapter);
    return () => {
      off();
      ro.disconnect();
    };
  }, [count]);
  return <span ref={ref} className="rc-arc-ball" />;
}
