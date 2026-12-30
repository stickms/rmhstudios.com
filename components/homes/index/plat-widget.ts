/**
 * The plat map (`PlatMap.tsx`) for the pages drawn by Rust (web-rs/crates/homes), built as a widget
 * (vite.islands.config.ts) and named to them by scripts/web-rs/bridge.ts. A `[data-homes-plat]` element says what to
 * draw in its `data-*` attributes, and is read again when they change. It answers with bubbling events: `homes:view`
 * (what the frame holds, also kept in `data-seen`), `homes:select` and `homes:active`. The arithmetic is
 * `lib/homes/plat.ts`, as in React.
 */
import "maplibre-gl/dist/maplibre-gl.css";
import { Map as MapLibre, Marker } from "maplibre-gl";
import { motionStill } from "@/lib/appearance/prefs";
import { propertyTypeLabel } from "@/lib/homes/format";
import { LOT_CODES } from "@/lib/homes/lot";
import {
  binPoints,
  binSize,
  compactPrice,
  median,
  resolvePins,
  type PlatPoint,
} from "@/lib/homes/plat";
import type { PropertyType } from "@/lib/homes/types";
import { ensureMaplibreWorker, registerMapRedraw } from "@/lib/maplibre";
import { PLAT_STYLE } from "./map-style";

/** Below this zoom the sheet shows lot-bins; from it, pins. */
const PIN_ZOOM = 11;

interface Lot {
  id: string;
  lat: number;
  lng: number;
  price: number;
  type: PropertyType;
  beds: number;
  rent: boolean;
  lot: number;
}

type Words = Record<"month" | "sale" | "lot" | "bin", string>;

const read = <T>(text: string | undefined, fallback: T): T => {
  try {
    return text ? (JSON.parse(text) as T) : fallback;
  } catch {
    return fallback;
  }
};

const element = <K extends keyof HTMLElementTagNameMap>(
  tag: K,
  className: string,
  text?: string,
) => {
  const made = document.createElement(tag);
  made.className = className;
  if (text !== undefined) made.textContent = text;
  return made;
};

async function mount(host: HTMLElement): Promise<void> {
  await ensureMaplibreWorker();
  const compact = host.dataset.compact !== undefined;
  const words = read<Words>(host.dataset.words, {
    month: "",
    sale: "",
    lot: "",
    bin: "",
  });
  const number = new Intl.NumberFormat(document.documentElement.lang || "en");
  let lots: Lot[] = [];
  let shown: Marker[] = [];
  const send = (name: string, detail: string) =>
    host.dispatchEvent(new CustomEvent(name, { bubbles: true, detail }));

  const bounds = () => {
    if (lots.length === 0) return null;
    const lngs = lots.map((l) => l.lng);
    const lats = lots.map((l) => l.lat);
    const box = {
      minLng: Math.min(...lngs),
      minLat: Math.min(...lats),
      maxLng: Math.max(...lngs),
      maxLat: Math.max(...lats),
    };
    return {
      ...box,
      point: box.minLng === box.maxLng && box.minLat === box.maxLat,
    };
  };
  const load = () => {
    lots = read<Lot[]>(host.dataset.points, []).filter(
      (l) => Number.isFinite(l.lat) && Number.isFinite(l.lng),
    );
  };
  load();

  const canvas = element("div", "");
  canvas.style.cssText = "width:100%;height:100%";
  host.replaceChildren(canvas);
  const center = read<{ lat: number; lng: number } | null>(
    host.dataset.center,
    null,
  );
  const first = bounds();
  const map = new MapLibre({
    container: canvas,
    style: PLAT_STYLE,
    ...(first && !first.point
      ? {
          bounds: [
            [first.minLng, first.minLat],
            [first.maxLng, first.maxLat],
          ] as [[number, number], [number, number]],
          fitBoundsOptions: { padding: compact ? 40 : 72, maxZoom: 15 },
        }
      : first
        ? {
            center: [first.minLng, first.minLat] as [number, number],
            zoom: compact ? 15 : 13,
          }
        : {
            center: [center?.lng ?? -98.35, center?.lat ?? 39.5] as [
              number,
              number,
            ],
            zoom: center ? 11 : 3.5,
          }),
    attributionControl: { compact: true },
    dragRotate: false,
    touchZoomRotate: true,
  });

  const pinName = (l: Lot) =>
    `Lot ${l.lot}, $${number.format(Math.round(l.price))} ${l.rent ? words.month : words.sale}, ${l.beds === 0 ? "studio" : `${l.beds} bed`}, ${propertyTypeLabel(l.type).toLowerCase()}`;

  const place = (
    child: HTMLElement,
    lngLat: [number, number],
    anchor: "center" | "bottom",
    z: number,
  ) => {
    const wrap = element("div", "");
    wrap.style.zIndex = String(z);
    wrap.append(child);
    shown.push(
      new Marker({ element: wrap, anchor }).setLngLat(lngLat).addTo(map),
    );
  };
  const chooses = (button: HTMLElement, l: Lot, focus: boolean) => {
    button.dataset.lot = l.id;
    button.setAttribute("aria-label", pinName(l));
    button.addEventListener("mouseenter", () => send("homes:active", l.id));
    button.addEventListener("mouseleave", () => send("homes:active", ""));
    if (focus) {
      button.addEventListener("focus", () => send("homes:active", l.id));
      button.addEventListener("blur", () => send("homes:active", ""));
    }
    button.addEventListener("click", (event) => {
      event.stopPropagation();
      send("homes:select", l.id);
    });
  };

  const activate = () => {
    const active = host.dataset.active ?? "";
    for (const pin of host.querySelectorAll<HTMLElement>(".ix-pin")) {
      const on = pin.dataset.lot === active;
      if (on) pin.dataset.active = "true";
      else delete pin.dataset.active;
      (pin.parentElement as HTMLElement).style.zIndex = on ? "5" : "1";
      pin.querySelector(".ix-pin-lot")?.remove();
      const lot = lots.find((l) => l.id === pin.dataset.lot);
      if (on && !compact && lot) {
        const tag = element(
          "span",
          "ix-pin-lot",
          words.lot.replace("{{n}}", String(lot.lot)),
        );
        tag.setAttribute("aria-hidden", "true");
        pin.append(tag);
      }
    }
  };

  const draw = () => {
    for (const marker of shown) marker.remove();
    shown = [];
    const zoom = map.getZoom();
    const points: PlatPoint[] = lots.map((l) => {
      const p = map.project([l.lng, l.lat]);
      return { id: l.id, x: p.x, y: p.y, price: l.price, type: l.type };
    });
    const byId = new globalThis.Map(lots.map((l) => [l.id, l] as const));
    const bins = !compact && zoom < PIN_ZOOM;
    if (bins) {
      const narrow = host.clientWidth > 0 && host.clientWidth < 1024;
      for (const b of binPoints(
        points,
        Math.max(binSize(zoom), narrow ? 44 : 0),
      )) {
        const at = map.unproject([b.x + b.size / 2, b.y + b.size / 2]);
        const button = element("button", `ix-bin hm-lot-${b.code.fill}`);
        button.type = "button";
        button.style.width = button.style.height = `${b.size}px`;
        button.setAttribute(
          "aria-label",
          words.bin
            .replace("{{count}}", String(b.count))
            .replace("{{price}}", compactPrice(b.median)),
        );
        if (b.size >= 28) {
          button.append(element("b", "", String(b.count)));
          if (b.size >= 44)
            button.append(element("span", "", compactPrice(b.median)));
        }
        const lead = byId.get(b.ids[0] as string);
        button.addEventListener("click", () => {
          if (lead)
            map.easeTo({
              center: [lead.lng, lead.lat],
              zoom: Math.min(PIN_ZOOM + 1, zoom + 3),
              duration: motionStill() ? 0 : 500,
            });
        });
        place(button, [at.lng, at.lat], "center", 1);
      }
    } else {
      const pins = resolvePins(points);
      for (const p of pins.dots) {
        const l = byId.get(p.id) as Lot;
        const dot = element("button", "ix-dot");
        dot.type = "button";
        chooses(dot, l, false);
        place(dot, [l.lng, l.lat], "center", 1);
      }
      pins.shown.forEach((p, i) => {
        const l = byId.get(p.id) as Lot;
        const code = LOT_CODES[l.type];
        const pin = element("button", `ix-pin hm-lot-${code.fill}`);
        pin.type = "button";
        pin.style.setProperty("--i", String(Math.min(i, 40)));
        chooses(pin, l, true);
        const edge = element("span", "ix-pin-edge");
        const body = element("span", "ix-pin-body", compactPrice(l.price));
        edge.setAttribute("aria-hidden", "true");
        body.setAttribute("aria-hidden", "true");
        if (l.rent) body.append(element("small", "", "/mo"));
        body.append(element("i", "", code.letter));
        pin.append(edge, body);
        place(pin, [l.lng, l.lat], "bottom", 1);
      });
    }
    activate();
    const frame = map.getBounds();
    const inside = lots.filter((l) => frame.contains([l.lng, l.lat]));
    const middle = median(inside.map((l) => l.price));
    const seen = JSON.stringify({
      count: inside.length,
      median: middle,
      text: compactPrice(middle),
    });
    host.dataset.seen = seen;
    send("homes:view", seen);
  };

  let timer = 0;
  const settle = () => {
    window.clearTimeout(timer);
    timer = window.setTimeout(draw, 120);
  };

  const fit = () => {
    const box = bounds();
    if (!box) return draw();
    const duration = motionStill() ? 0 : 600;
    const inset = Number(host.dataset.inset) || 0;
    if (box.point)
      map.easeTo({
        center: [box.minLng, box.minLat],
        zoom: compact ? 15 : 13,
        duration,
      });
    else
      map.fitBounds(
        [
          [box.minLng, box.minLat],
          [box.maxLng, box.maxLat],
        ],
        {
          padding: compact
            ? 40
            : { top: 72, left: 56, right: 56, bottom: 72 + inset },
          duration,
          maxZoom: 15,
        },
      );
    settle();
  };

  // The margin references of the survey grid follow the frame's size.
  const grid = element("div", "ix-surveygrid");
  grid.setAttribute("aria-hidden", "true");
  if (!compact) host.append(grid);
  const measure = () => {
    map.resize();
    if (compact) return;
    const refs: HTMLElement[] = [];
    for (let i = 0; i < Math.floor(host.clientWidth / 96); i++) {
      const ref = element(
        "span",
        "ix-ref ix-ref-col",
        String.fromCharCode(65 + (i % 26)),
      );
      ref.style.left = `${96 * (i + 1) - 48}px`;
      refs.push(ref);
    }
    for (let i = 0; i < Math.floor(host.clientHeight / 96); i++) {
      const ref = element("span", "ix-ref ix-ref-row", String(i + 1));
      ref.style.top = `${96 * (i + 1) - 48}px`;
      refs.push(ref);
    }
    grid.replaceChildren(...refs);
  };
  new ResizeObserver(measure).observe(host);

  map.on("load", () => {
    // The idle takeover's capture reads the map's canvas, which keeps no picture between frames.
    registerMapRedraw(map);
    fit();
    map.on("moveend", settle);
    new MutationObserver((records) => {
      const changed = new Set(records.map((r) => r.attributeName));
      if (changed.has("data-points")) load();
      if (changed.has("data-points") || changed.has("data-inset")) fit();
      else if (changed.has("data-active")) activate();
    }).observe(host, {
      attributeFilter: ["data-points", "data-inset", "data-active"],
    });
  });
}

for (const host of document.querySelectorAll<HTMLElement>("[data-homes-plat]"))
  void mount(host);
